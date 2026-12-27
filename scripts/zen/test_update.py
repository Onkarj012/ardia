import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import bundle
import update


class UpdateTest(unittest.TestCase):
    def stub(self, obj, key, **kwargs):
        hook = patch.object(obj, key, **kwargs)
        self.addCleanup(hook.stop)
        return hook.start()

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = self.root / "source"
        self.fork = self.root / "fork"
        self.repo = self.root / "zen"
        self.stub(update, "ROOT", new=self.root)
        self.stub(update, "UPSTREAM", new=self.source)
        self.stub(update, "FORK", new=self.fork)
        self.stub(update, "report")
        self.build = self.stub(update, "build_app")
        self.stub(update, "latest", return_value="0.2.54")
        self.stub(bundle, "verify", return_value={"CFBundleShortVersionString": "0.2.53"})
        self.install = self.stub(bundle, "install", return_value=False)
        env = patch.dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1",
                         GIT_COMMITTER_NAME="Test", GIT_AUTHOR_NAME="Test",
                         GIT_COMMITTER_EMAIL="test@example.org", GIT_AUTHOR_EMAIL="test@example.org")
        env.start()
        self.addCleanup(env.stop)
        git = update.git
        git(self.root, "init", "-q", "-b", "main", self.source)
        self.release("0.2.53")
        git(self.root, "clone", "-q", "--bare", self.source, self.fork)
        git(self.root, "clone", "-q", self.fork, self.repo)
        git(self.repo, "switch", "-q", "-c", "feat/zen-layout")
        (self.repo / "layout").write_text("zen")
        git(self.repo, "commit", "-qam", "zen")
        git(self.repo, "push", "-q", "origin", update.BRANCH)
        self.original = self.head()
        (self.repo / "layout").write_text("unfinished work")
        self.release("0.2.54")

    def release(self, version, layout=None):
        (self.source / "version.env").write_text(f"ARDIA_VERSION={version}\nARDIA_BUILD=181\n")
        if layout or not (self.source / "layout").exists():
            (self.source / "layout").write_text(layout or "original")
        update.git(self.source, "add", ".")
        update.git(self.source, "commit", "-qm", version)
        update.git(self.source, "tag", "v" + version)

    def head(self):
        return update.git(self.fork, "rev-parse", update.BRANCH)

    def tearDown(self):
        self.assertEqual((self.repo / "layout").read_text(), "unfinished work")
        self.assertEqual(update.git(self.repo, "worktree", "list").count("\n"), 0)

    def test_conflict_keeps_previous_branch_and_app(self):
        self.release("0.2.55", layout="changed upstream")
        with self.assertRaisesRegex(RuntimeError, "layout"):
            update.stage(self.repo, "0.2.55")
        self.build.assert_not_called()
        self.assertEqual(self.original, self.head())
        self.assertFalse(update.load("pending"))

    def test_rehearsal_and_failed_build_never_publish(self):
        update.check(self.repo, "rehearse")
        self.build.side_effect = RuntimeError("test failed")
        with self.assertRaisesRegex(RuntimeError, "test failed"):
            update.check(self.repo, "check")
        self.assertEqual(self.head(), self.original)
        self.assertFalse(update.load("pending"))
        self.install.assert_not_called()

    def test_concurrent_fork_change_stops_install(self):
        def advance(*args):
            update.git(self.repo, "commit", "-qam", "concurrent change")
            update.git(self.repo, "push", "-q", "origin", update.BRANCH)
            (self.repo / "layout").write_text("unfinished work")
        self.build.side_effect = advance
        with self.assertRaisesRegex(RuntimeError, "changed during"):
            update.check(self.repo, "check")
        self.assertEqual(self.head(), update.git(self.repo, "rev-parse", "HEAD"))
        self.install.assert_not_called()

    def test_merge_keeps_zen_and_defers_once_without_rebuilding(self):
        def metadata(app):
            if app == bundle.INSTALLED:
                return {"CFBundleShortVersionString": "0.2.53"}
            return dict(CFBundleShortVersionString="0.2.54", CFBundleVersion="181",
                        ZenCommit=self.head())
        bundle.verify.side_effect = metadata
        update.check(self.repo, "check")
        head = self.head()
        self.assertEqual(update.git(self.fork, "show", head + ":layout"), "zen")
        self.assertEqual(update.git(self.fork, "rev-parse", head + "^2"),
                         update.git(self.source, "rev-parse", "v0.2.54"))
        self.assertEqual(update.git(self.fork, "rev-parse", head + "^1"), self.original)
        self.assertTrue(update.load("pending")["waiting"])
        running = self.stub(bundle, "running", return_value=True)
        update.check(self.repo, "tick")
        self.assertEqual(self.install.call_count, 1)
        running.return_value = False
        self.install.return_value = True
        update.check(self.repo, "tick")
        self.assertFalse(update.load("pending"))
        self.assertTrue(update.load("rollback"))
        self.build.assert_called_once()
        update.rollback()
        update.check(self.repo, "tick")
        self.assertTrue((self.root / "paused").exists())
        self.assertFalse(update.load("rollback"))

    def test_skip_equal_older_and_invalid_versions(self):
        for v in ["0.2.53", "0.2.9"]:
            update.latest.return_value = v
            update.check(self.repo, "check")
        for v in ["0.2.54-nightly.1", "latest", "../main", "00.2.54"]:
            with self.assertRaises(ValueError):
                update.version(v)
        self.build.assert_not_called()
        self.install.assert_not_called()
