"""Exercise the standalone crates, apps and example without the multiplexer."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parent
APPS = ["lil-" + name for name in (
    "calculator", "settings", "files", "notes", "playground", "ui-playground",
)]


def run(*args, **kwargs):
    return subprocess.run(args, cwd=ROOT, check=True, text=True, **kwargs)


def verify(target=()):
    packages = [arg for app in APPS for arg in ("-p", app)]
    # Resolve the actual binaries even if CARGO_TARGET_DIR points elsewhere.
    build = run("cargo", "build", "--locked", "--offline", *target, *packages,
                "--message-format=json-render-diagnostics", stdout=subprocess.PIPE)
    binaries = {item["target"]["name"]: item["executable"]
                for item in map(json.loads, build.stdout.splitlines()) if item.get("executable")}
    apps = [binaries[app] for app in APPS]
    run(sys.executable, "-E", "tests/actions.py", *apps)
    return apps


def wasi():
    if sys.platform == "darwin":
        # rust-lld looks for the active toolchain's copy of libLLVM.
        sysroot = run("rustc", "--print", "sysroot", stdout=subprocess.PIPE).stdout.strip()
        previous = os.getenv("DYLD_FALLBACK_LIBRARY_PATH")
        os.environ["DYLD_FALLBACK_LIBRARY_PATH"] = sysroot + "/lib" + (":" + previous if previous else "")
    runner = json.dumps(["node", "--disable-warning=ExperimentalWarning", str(ROOT / "tests/wasi.mjs")])
    target = ("--target", "wasm32-wasip1", "--config", "target.wasm32-wasip1.runner=" + runner)
    crates = [f.parent.name for f in sorted(ROOT.glob("engine/*/Cargo.toml"))
              if f.parent.name != "lil-macos"]
    packages = [arg for name in crates + APPS for arg in ("-p", name)]
    run("cargo", "test", "--locked", "--offline", *target, *packages)
    verify(target)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native", action="store_true", help="also verify hidden macOS windows and Metal")
    parser.add_argument("--wasi", action="store_true", help="also test wasm32-wasip1 using Node")
    parser.add_argument("--export", type=Path, metavar="ZIP", help="save a copy of the tested engine sources")
    args = parser.parse_args()
    if args.native and sys.platform != "darwin":
        parser.error("--native needs a logged-in macOS session")
    export = ["--export", args.export.absolute()] if args.export else []
    run(sys.executable, "-E", "tests/standalone.py", *export)
    apps = verify()
    if args.native:
        run("engine/lil-macos/tests/check.sh", "-fsanitize=address,undefined", "-fno-omit-frame-pointer")
        run(sys.executable, "-E", "tests/native_apps.py", *apps)
        run(sys.executable, "-E", "tests/rapid.py")
    if args.wasi:
        wasi()


if __name__ == "__main__":
    main()
