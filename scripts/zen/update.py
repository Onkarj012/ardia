import argparse
import fcntl
import json
import os
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

import bundle

HOME = Path.home()
ROOT = HOME / "ardia-scratch/zen-updater"
LABEL = "dev.ardia.browser.zen.updater"
AGENT = HOME / "Library/LaunchAgents" / (LABEL + ".plist")
UPSTREAM = "https://github.com/ardia-browser/ardia.git"
FORK = "https://github.com/Onkarj012/ardia.git"
BRANCH = "refs/heads/feat/zen-layout"
INTERVAL = 6 * 3600


def run(*args, cwd=None, capture=False, **kwargs):
    result = subprocess.run(args, cwd=cwd, check=True, text=True,
                            stdout=subprocess.PIPE if capture else None, **kwargs)
    if capture:
        return result.stdout.strip()


def git(repo, *args):
    return run("git", *args, cwd=repo, capture=True, timeout=600)


def version(text):
    if not re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", text, re.ASCII):
        raise ValueError(f"Expected a stable version, got {text!r}")
    return tuple(map(int, text.split(".")))


def latest():
    info = json.loads(run("gh", "api", "repos/ardia-browser/ardia/releases/latest",
                          capture=True, timeout=60))
    if info["draft"] or info["prerelease"] or not info["tag_name"].startswith("v"):
        raise ValueError("Expected a published stable Ardia tag")
    release = info["tag_name"][1:]
    version(release)
    return release


def fetch(repo, url, ref, name):
    dest = "refs/zen-updater/" + name
    git(repo, "fetch", "--no-tags", "--no-write-fetch-head", url, f"{ref}:{dest}")
    return git(repo, "rev-parse", dest + "^{commit}")


@contextmanager
def checkout(repo, start):
    with tempfile.TemporaryDirectory(dir=ROOT, prefix="build-") as temp:
        source = Path(temp) / "source"
        branch = "release/zen-" + source.parent.name
        git(repo, "worktree", "add", "--no-track", "-b", branch, source, start)
        try:
            yield source
        finally:
            head = git(source, "rev-parse", "HEAD")
            git(repo, "worktree", "remove", "--force", source)
            git(repo, "update-ref", "-d", "refs/heads/" + branch, head)


def merge(source, release, tag):
    before = git(source, "rev-parse", "HEAD")
    try:
        git(source, "merge", "--no-ff", "-m", f"Update Zen to stable Ardia {release}", tag)
    except subprocess.CalledProcessError as error:
        paths = git(source, "diff", "--name-only", "--diff-filter=U")
        raise RuntimeError(f"Merge of {release} failed. Conflicts: {paths or error.stdout}") from error
    for ref in (tag, "HEAD"):
        fields = dict(line.split("=", 1) for line in git(source, "show", ref + ":version.env").splitlines()
                      if line.startswith(("ARDIA_VERSION=", "ARDIA_BUILD=")))
        if fields.get("ARDIA_VERSION") != release or not fields.get("ARDIA_BUILD", "").isdigit():
            raise ValueError(f"{ref} does not describe stable {release}")
        if ref == tag:
            build = fields["ARDIA_BUILD"]
        elif fields["ARDIA_BUILD"] != build:
            raise ValueError("Merged build number differs from the stable tag")
    git(source, "merge-base", "--is-ancestor", before, "HEAD")
    git(source, "merge-base", "--is-ancestor", tag, "HEAD")
    return git(source, "rev-parse", "HEAD"), build


def build_app(repo, source, out, release, build, sha, tag):
    env = dict(os.environ, CARGO_TARGET_DIR=str(repo / "target/zen"),
               ARDIA_RELEASE_VERSION=release)
    def local(*args):
        if args[0] == "cargo":
            output = run("scripts/agent/run", "--local", "--", *args, cwd=source,
                         env=env, capture=True)
            print(output)
            if not re.search(r"test result: ok\. [1-9][0-9]* passed", output):
                raise RuntimeError("Zen test filter matched no tests")
        else:
            run("scripts/agent/run", "--local", "--", *args, cwd=source, env=env)

    args = ["cargo", "test", "--locked", "--profile", "dev-fast"]
    local(*args, "-p", "ardia-state", "--test", "integration", "settings_choices")
    local(*args, "-p", "ardia-ui", "--lib", "--features",
          "gpui_macos/runtime_shaders,gpui_platform/runtime_shaders", "--",
          "zen", "auto_hide", "full_width", "band_peek", "rail_tab", "rail_sidebar",
          "band_mode", "strip_layout")
    local("scripts/build-gpui-macos.sh", "--dev-fast", "--runtime-shaders", "--strict-engine",
          "--engine-commit", tag, "--out", out)
    if git(source, "status", "--porcelain", "--untracked-files=no"):
        raise RuntimeError("Build modified tracked files")
    app = bundle.prepare(source, out, release, build, sha)
    bundle.smoke(app, release)


def stage(repo, release, rehearsal=False):
    base = fetch(repo, FORK, BRANCH, "fork")
    tag = fetch(repo, UPSTREAM, "refs/tags/v" + release, "stable-" + release)
    with checkout(repo, base) as source:
        sha, build = merge(source, release, tag)
        out = Path(tempfile.mkdtemp(prefix="candidate-", dir=ROOT))
        try:
            build_app(repo, source, out, release, build, sha, tag)
            if rehearsal:
                return
            if fetch(repo, FORK, BRANCH, "fork") != base:
                raise RuntimeError("Zen changed during this build")
            git(source, "push", "--no-follow-tags", FORK, f"{sha}:{BRANCH}")
            save("pending", dict(folder=out.name, sha=sha, version=release, build=build))
        finally:
            if not (ROOT / "pending.json").exists():
                shutil.rmtree(out)


def save(name, value):
    tmp = ROOT / (name + ".tmp")
    tmp.write_text(json.dumps(value) + "\n")
    tmp.replace(ROOT / (name + ".json"))


def load(name):
    path = ROOT / (name + ".json")
    return json.loads(path.read_text()) if path.exists() else {}


def report(message, notify=True):
    print(message, flush=True)
    save("status", {"at": time.time(), "message": message})
    if notify and sys.platform == "darwin":
        subprocess.run(["osascript", "-e", 'display notification ' + json.dumps(message[:220]) +
                        ' with title "Ardia Zen"'], check=False)


def finish(pending):
    if not re.fullmatch(r"candidate-[a-z0-9_]+", pending["folder"]):
        raise ValueError("Invalid staged folder")
    app = ROOT / pending["folder"] / bundle.NAME
    release = pending["version"]
    current = bundle.verify(bundle.INSTALLED)
    if current.get("ZenCommit") != pending["sha"]:
        if version(current["CFBundleShortVersionString"]) >= version(release):
            raise ValueError("Refusing to replace a newer or equal installed version")
        info = bundle.verify(app)
        if (info["ZenCommit"], info["CFBundleShortVersionString"], info["CFBundleVersion"]) != (
                pending["sha"], release, pending["build"]):
            raise ValueError("Unexpected staged app")
        if not bundle.install(app):
            if not pending.get("waiting"):
                save("pending", dict(pending, waiting=True))
                report(f"Zen {release} is ready. It will install after you quit Zen.")
            return
    save("rollback", {"path": str(app)})
    (ROOT / "pending.json").unlink()
    report(f"Installed Zen {release}. Previous app saved in {app.parent.name}.")


def check(repo, mode):
    if mode == "tick" and (ROOT / "paused").exists():
        return
    if mode == "rehearse":
        stage(repo, latest(), rehearsal=True)
        print("Stable merge, tests, signature and smoke passed. No push or installation.")
        return
    pending = load("pending")
    if pending:
        if pending.get("waiting") and bundle.running():
            return
        finish(pending)
        return
    if mode == "tick" and time.time() < load("schedule").get("next", 0):
        return
    save("schedule", {"next": time.time() + INTERVAL})
    release = latest()
    current = bundle.verify(bundle.INSTALLED)["CFBundleShortVersionString"]
    if version(release) <= version(current):
        report(f"Zen {current} is current. Latest stable is {release}.", False)
        return
    if mode == "tick" and "Battery Power" in run("pmset", "-g", "batt", capture=True):
        save("schedule", {"next": time.time() + 1800})
        report(f"Zen {release} will build on AC power.", False)
        return
    report(f"Building Zen {release}", False)
    stage(repo, release)
    finish(load("pending"))


def configure(repo, enable):
    domain = f"gui/{os.getuid()}"
    if AGENT.exists():
        if subprocess.run(["launchctl", "print", f"{domain}/{LABEL}"],
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
            run("launchctl", "bootout", domain, AGENT)
        AGENT.unlink()
    if not enable:
        return
    for name in ("update.py", "bundle.py"):
        src = Path(__file__).with_name(name)
        if src.resolve() != ROOT / name:
            shutil.copyfile(src, ROOT / name)
    job = {
        "Label": LABEL,
        "ProgramArguments": [sys.executable, "-u", str(ROOT / "update.py"), "tick", str(repo)],
        "EnvironmentVariables": {"PATH": os.environ["PATH"]},
        "StartInterval": 600,
        "RunAtLoad": True,
        "ProcessType": "Background",
        "StandardOutPath": str(ROOT / "update.log"),
        "StandardErrorPath": str(ROOT / "update.log"),
    }
    AGENT.parent.mkdir(parents=True, exist_ok=True)
    AGENT.write_bytes(plistlib.dumps(job))
    run("launchctl", "bootstrap", domain, AGENT)


def rollback():
    if load("pending"):
        raise RuntimeError("An update is already staged")
    app = Path(load("rollback")["path"])
    if app.parent.parent != ROOT or app.name != bundle.NAME or app.parent.is_symlink():
        raise ValueError("Unexpected rollback path")
    if not bundle.install(app, rollback=True):
        raise RuntimeError("Quit Zen before rolling back")
    (ROOT / "paused").touch()
    (ROOT / "rollback.json").unlink()
    report("Previous Zen restored. Scheduled updates paused until resume.")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["enable", "disable", "check", "rehearse", "tick",
                                         "status", "rollback", "resume"])
    parser.add_argument("repo", nargs="?", type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args()
    os.umask(0o077)
    os.environ.update(GH_PROMPT_DISABLED="1", GIT_TERMINAL_PROMPT="0", GH_HOST="github.com")
    ROOT.mkdir(parents=True, exist_ok=True)
    if args.mode == "enable":
        git(args.repo, "rev-parse", "--show-toplevel")
        for exe in ("git", "node", "gh", "cargo", "rustup", "pnpm"):
            if not shutil.which(exe):
                raise RuntimeError(f"Missing {exe} on the scheduled PATH")
    with (ROOT / "lock").open("a") as lock:
        if args.mode == "status":
            print(json.dumps(dict(status=load("status"), pending=load("pending"),
                                  rollback=load("rollback"), scheduled=AGENT.exists(),
                                  paused=(ROOT / "paused").exists(), **load("schedule")), indent=2))
            return
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if args.mode in ("enable", "disable"):
            configure(args.repo.resolve(), args.mode == "enable")
        elif args.mode == "rollback":
            rollback()
        else:
            if args.mode == "resume":
                (ROOT / "paused").unlink(missing_ok=True)
            try:
                check(args.repo.resolve(), args.mode)
            except Exception as error:
                if args.mode == "tick":
                    report(f"Zen update stopped: {error}. See {ROOT}/update.log")
                raise


if __name__ == "__main__":
    main()
