"""Run the Mac integration tests in a logged-in desktop session without taking focus."""

from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parent


def build():
    # Ask Cargo for the path so this also works with a custom target directory.
    result = subprocess.run(
        ["cargo", "build", "--offline", "--locked", "-p", "lil-app", "--bin", "lil",
         "--message-format=json-render-diagnostics"],
        cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True,
    )
    for line in result.stdout.splitlines():
        item = json.loads(line)
        if item.get("executable") and item["target"]["name"] == "lil":
            return item["executable"]
    raise RuntimeError("Cargo did not report a lil executable")


def main():
    if sys.platform != "darwin":
        sys.exit("The AppKit checks need a logged-in Mac. Use cargo test for the portable tests.")
    program = build()
    checks = [
        ["engine/lil-macos/tests/check.sh", "-fsanitize=address,undefined", "-fno-omit-frame-pointer"],
        *([sys.executable, "-E", f"multiplexer/lil-app/tests/{name}.py", program]
          for name in ("mcp", "live", "mail")),
    ]
    # Each test owns its socket, temporary files and windows.
    with ThreadPoolExecutor(max_workers=len(checks)) as pool:
        runs = [pool.submit(subprocess.run, command, cwd=ROOT, check=True) for command in checks]
        for run in runs:
            run.result()


if __name__ == "__main__":
    main()
