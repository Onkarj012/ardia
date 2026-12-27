import plistlib
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import bundle


class BundleTest(unittest.TestCase):
    def stub(self, target, name, **options):
        mock = patch.object(target, name, **options)
        self.addCleanup(mock.stop)
        return mock.start()

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.old = self.root / "Applications" / bundle.NAME
        self.staged = self.root / "out" / bundle.NAME
        installed = patch.object(bundle, "INSTALLED", self.old)
        installed.start()
        self.addCleanup(installed.stop)
        self.bundle(self.old, **bundle.IDENTITY, CFBundleShortVersionString="0.2.53", CFBundleVersion="177")
        self.bundle(self.staged, **bundle.IDENTITY, CFBundleShortVersionString="0.2.54", CFBundleVersion="180",
                    ZenCommit="a" * 40)
        self.codesign = self.stub(subprocess, "run")
        self.commands = self.stub(subprocess, "check_output", return_value="/Applications/Ardia.app/Contents/MacOS/ardia\n")
        self.swaps = self.stub(bundle, "swap", side_effect=self.exchange)

    def bundle(self, path, **info):
        binary = path / bundle.EXECUTABLE
        binary.parent.mkdir(parents=True)
        binary.write_bytes(b"mock")
        binary.chmod(0o700)
        (path / "Contents/Info.plist").write_bytes(plistlib.dumps(info))

    def exchange(self, candidate):
        placeholder = self.root / "swap"
        candidate.rename(placeholder)
        self.old.rename(candidate)
        placeholder.rename(self.old)

    def test_packaged_app_uses_zen_identity_and_source_revision(self):
        out = self.root / "output"
        self.bundle(out / "Ardia.app", CFBundleName="Ardia Dev", CFBundleExecutable="ardia")
        app = bundle.prepare(self.root, out, "0.2.54", "180", "a" * 40)
        self.assertEqual(bundle.verify(app), bundle.verify(self.staged))
        self.assertIn("--entitlements", self.codesign.call_args_list[0].args[0])
        self.assertIn("--strict", self.codesign.call_args.args[0])

    def test_swap_preserves_previous_app_for_explicit_rollback(self):
        original = self.old.stat().st_ino
        self.assertTrue(bundle.install(self.staged))
        self.assertEqual(self.staged.stat().st_ino, original)
        with self.assertRaises(ValueError):
            bundle.install(self.staged)
        self.assertTrue(bundle.install(self.staged, rollback=True))
        self.assertEqual(self.old.stat().st_ino, original)

    def test_running_zen_or_its_helper_defers_swap(self):
        for executable in (bundle.EXECUTABLE, "Contents/Frameworks/Helper.app/Contents/MacOS/Ardia Helper"):
            self.commands.return_value = f"{self.old}/{executable}\n"
            self.assertFalse(bundle.install(self.staged))
        self.commands.return_value = "ardia\n"
        with self.assertRaises(RuntimeError):
            bundle.install(self.staged)
        self.swaps.assert_not_called()

    def test_failure_after_swap_restores_installed_app(self):
        original = self.old.stat().st_ino
        self.codesign.side_effect = [None, None, subprocess.CalledProcessError(1, "codesign")]
        with self.assertRaises(subprocess.CalledProcessError):
            bundle.install(self.staged)
        self.assertEqual(self.old.stat().st_ino, original)
        self.assertEqual(self.swaps.call_count, 2)

    def test_refuses_wrong_identity_profile_or_symlink(self):
        for key, value in (("CFBundleIdentifier", "com.ardia.browser"), ("LSEnvironment", {})):
            self.bundle(self.root / key, **dict(bundle.IDENTITY, **{key: value}))
            with self.assertRaises(ValueError):
                bundle.install(self.root / key, rollback=True)
        link = self.root / "linked"
        link.symlink_to(self.staged)
        with self.assertRaises(ValueError):
            bundle.install(link)
        self.swaps.assert_not_called()

    def test_smoke_isolated_and_stopped_after_missing_setting(self):
        self.stub(Path, "home", return_value=self.root)
        launch = self.stub(subprocess, "Popen")
        child = launch.return_value
        child.poll.return_value = None
        self.stub(bundle, "request", side_effect=[{"version": "0.2.54"}, [], {"fullWidthToolbar": False}])
        with self.assertRaisesRegex(RuntimeError, "settings"):
            bundle.smoke(self.staged, "0.2.54")
        env = launch.call_args.kwargs["env"]
        self.assertEqual(env["ARDIA_BACKGROUND"], "1")
        data = Path(env["ARDIA_DATA_DIR"])
        self.assertEqual(data.parent, self.root)
        self.assertFalse(data.exists())
        child.terminate.assert_called_once()
        child.wait.assert_called_once()


if __name__ == "__main__":
    unittest.main()
