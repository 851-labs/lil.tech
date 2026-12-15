"""Exercise rapid input in temporary, nonactivating builds of the sample apps."""

import json
from pathlib import Path
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parent


def main():
    with tempfile.TemporaryDirectory(prefix="lil-rapid-") as out:
        obj = Path(out) / "rapid.o"
        subprocess.run(["xcrun", "--sdk", "macosx", "clang", "-fobjc-arc", "-Wall", "-Wextra",
                        "-Werror", "-c", HERE / "rapid.m", "-o", obj], check=True)
        for app, *options in (
            ("lil-calculator",),
            ("lil-settings",),
            ("lil-settings", "--size", "400", "500"),
            ("lil-files",),
            ("lil-notes",),
            ("lil-playground",),
            ("lil-ui-playground",),
            ("lil-ui-playground", "--size", "780", "570", "--action", "menus",
             "--action", "case Different menus per trigger"),
        ):
            build = subprocess.run(
                ["cargo", "rustc", "--offline", "--locked", "--target-dir", out,
                 "-p", app, "--bin", app, "--message-format=json-render-diagnostics",
                 "--", "-C", f"link-arg={obj}"], cwd=ROOT, stdout=subprocess.PIPE,
                text=True, check=True,
            )
            program, = (m["executable"] for m in map(json.loads, build.stdout.splitlines())
                        if m.get("executable") and m["target"]["name"] == app)
            result = subprocess.run([program, *options, "--smoke", "2500"], check=True, timeout=6,
                                    stdout=subprocess.PIPE, text=True)
            if "rapid input passed" not in result.stdout.splitlines():
                raise RuntimeError(f"{app} did not exercise rapid input")
            print(f"{app} rapid input passed")


if __name__ == "__main__":
    main()
