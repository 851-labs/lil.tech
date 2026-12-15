"""Run python3 crates/lil-app/tests/live.py target/debug/lil on a logged-in Mac."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def check(program, path):
    commands = ["status", "pane split down", "layout", "tab new", "tab move left",
                "tab select 1", "pane select 1", "tab select 2", "tab close",
                "tab select 2", "pane split bottom", "layout"]
    headless = subprocess.run(
        [program, "--headless"], input="\n".join(commands) + "\n", text=True,
        capture_output=True, check=True, timeout=4,
    )
    replies = [json.loads(line) for line in headless.stdout.splitlines()]
    assert len(replies) == len(commands)
    assert replies[2]["layout"][0]["y"] < replies[2]["layout"][1]["y"]
    assert replies[5]["tabs"] == [2, 1] and replies[5]["active_tab"] == 1
    assert replies[9]["error"] == "tab_gone"
    assert replies[10]["error"] == "invalid_command"

    with subprocess.Popen(
        [program, "--listen", path, "--smoke", "2500"], stderr=subprocess.PIPE,
        text=True, stdin=subprocess.DEVNULL,
    ) as app:
        deadline = time.monotonic() + 4
        while not path.is_socket():
            assert app.poll() is None and time.monotonic() < deadline, "no listener"
            time.sleep(0.005)
        for command, expected in zip(commands, replies):
            result = subprocess.run(
                [program, "--socket", path, *command.split()],
                text=True, capture_output=True, timeout=5,
            )
            assert result.returncode == (0 if expected["ok"] else 1), result
            assert json.loads(result.stdout) == expected, (command, result, expected)
        _, log = app.communicate(timeout=5)
        assert app.returncode == 0, log
        assert "Active tab 1, focused pane 1." in log, log
        assert not path.exists(), "the window left its socket behind"
        print(f"{len(commands)} headless and live replies match. {log.strip()}")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="lil-") as directory:
        check(sys.argv[1], Path(directory) / "workspace.sock")
