import ctypes
import json
import os
import plistlib
import socket
import subprocess
import tempfile
import time
from pathlib import Path


NAME = "Ardia Zen.app"
INSTALLED = Path("/Applications") / NAME
IDENTITY = {
    "CFBundleName": "Ardia Zen",
    "CFBundleDisplayName": "Ardia Zen",
    "CFBundleIdentifier": "dev.ardia.browser.zen",
    "CFBundleExecutable": "ardia",
    "LSEnvironment": {"ARDIA_DATA_DIR": str(Path.home() / "ardia-scratch/zen-try")},
}
KEYS = ["fullWidthToolbar", "sidebarStyle", "autoHideChrome"]
EXECUTABLE = "Contents/MacOS/ardia"


def metadata(app):
    plist = app / "Contents/Info.plist"
    binary = app / EXECUTABLE
    for path in (plist, binary):
        if path.resolve(strict=True) != app.parent.resolve() / app.name / path.relative_to(app):
            raise ValueError(f"Refusing symlink in {path}")
    if not binary.is_file() or not os.access(binary, os.X_OK) or not plist.is_file():
        raise ValueError(f"Incomplete bundle at {app}")
    return plist


def verify(app):
    info = plistlib.loads(metadata(app).read_bytes())
    if any(info.get(k) != v for k, v in IDENTITY.items()):
        raise ValueError(f"Unexpected Zen identity or data folder at {app}")
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    return info


def prepare(source, out, version, build, sha):
    app = out / NAME
    if os.path.lexists(app):
        raise FileExistsError(app)
    (out / "Ardia.app").rename(app)
    plist = metadata(app)
    info = plistlib.loads(plist.read_bytes())
    info.update(IDENTITY, CFBundleShortVersionString=version, CFBundleVersion=build, ZenCommit=sha)
    plist.write_bytes(plistlib.dumps(info))
    entitlements = source / "crates/ardia-app/resources/Ardia.entitlements"
    subprocess.run(["codesign", "--force", "--sign", "-", "--entitlements", entitlements, app], check=True)
    if verify(app) != info:
        raise ValueError("Signed bundle metadata changed")
    return app


def request(path, method, **params):
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(10)
        s.connect(str(path))
        s.sendall((json.dumps(dict(id=1, method=method, params=params)) + "\n").encode())
        with s.makefile("rb") as reply:
            message = json.loads(reply.readline(2**22))
    if message.get("error") or "result" not in message:
        raise RuntimeError(f"Smoke check failed at {method}")
    return message["result"]


def smoke(app, version):
    with tempfile.TemporaryDirectory(dir=Path.home(), prefix="zen-") as data:
        path = Path(data) / "ArdiaControl.sock"
        env = dict(os.environ, ARDIA_BACKGROUND="1", ARDIA_DATA_DIR=data)
        child = subprocess.Popen([app / EXECUTABLE, "--disable-features=MediaRouter"], env=env)
        try:
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline:
                try:
                    hello = request(path, "hello")
                    break
                except (FileNotFoundError, ConnectionRefusedError):
                    try:
                        child.wait(timeout=0.2)
                    except subprocess.TimeoutExpired:
                        continue
                    raise RuntimeError("Zen closed before opening its control socket")
            else:
                raise TimeoutError("Zen failed to start its control socket")
            if hello.get("version") != version:
                raise RuntimeError("Unexpected Zen runtime version")
            if not isinstance(request(path, "tabs.list"), list):
                raise RuntimeError("Could not list tabs")
            settings = request(path, "settings.get", keys=KEYS)
            if not all(key in settings for key in KEYS) or child.poll() is not None:
                raise RuntimeError("Zen settings unavailable")
        finally:
            if child.poll() is None:
                child.terminate()
            try:
                child.wait(timeout=15)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()
                raise


def running():
    commands = subprocess.check_output(["ps", "-axww", "-o", "comm="], text=True)
    if not any(cmd.strip().startswith("/") for cmd in commands.splitlines()):
        raise RuntimeError("Cannot check running applications")
    return any(cmd.strip().startswith(f"{INSTALLED}/") for cmd in commands.splitlines())


def swap(candidate):
    rename = ctypes.CDLL(None, use_errno=True).renamex_np
    rename.argtypes = (ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint)
    rename_swap = 2
    if rename(os.fsencode(candidate), os.fsencode(INSTALLED), rename_swap) != 0:
        code = ctypes.get_errno()
        raise OSError(code, os.strerror(code))


def install(candidate, *, rollback=False):
    new = verify(candidate)
    old = verify(INSTALLED)
    if (not rollback and not new.get("ZenCommit")) or candidate.samefile(INSTALLED):
        raise ValueError("Expected a distinct, verified Zen build")
    if running():
        return False
    swap(candidate)
    try:
        if verify(INSTALLED) != new or verify(candidate) != old:
            raise RuntimeError("Unexpected app after swap")
    except BaseException:
        swap(candidate)
        raise
    return True
