"""Run python3 multiplexer/lil-app/tests/live.py target/debug/lil on a logged-in Mac."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
from mcp import exchange, initialize, rpc


def check(program, path):
    commands = ["status", "pane split down", "layout", "tab new", "tab move left",
                "tab select 1", "pane select 1", "tab select 2", "tab close",
                "tab select 2", "pane split bottom", "layout",
                "tab new", "pane split right", "pane split right", "pane close", "layout",
                "tab close"]
    tools = ["layout", "tab select 2", "pane split down", "layout", "pane select 1"]
    headless = subprocess.run(
        [program, "--headless"], input="\n".join(commands + tools) + "\n", text=True,
        capture_output=True, check=True, timeout=4,
    )
    replies = [json.loads(line) for line in headless.stdout.splitlines()]
    assert len(replies) == len(commands) + len(tools)
    assert replies[2]["layout"][0]["y"] < replies[2]["layout"][1]["y"]
    assert replies[5]["tabs"] == [2, 1] and replies[5]["active_tab"] == 1
    assert replies[9]["error"] == "tab_gone"
    assert replies[10]["error"] == "invalid_command"
    left, right = replies[16]["layout"]
    assert left["width"] > right["width"]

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
        frames = [
            initialize(), rpc("notifications/initialized"),
            rpc("tools/call", 2, name="layout"),
            rpc("tools/call", 3, name="tab_select", arguments={"id": 2}),
            rpc("tools/call", 4, name="pane_split", arguments={"direction": "down"}),
            rpc("tools/call", 5, name="layout"),
            rpc("tools/call", 6, name="pane_select", arguments={"id": 1}),
        ]
        responses = exchange(path, frames)[1:]
        assert [row["result"]["structuredContent"] for row in responses] == replies[len(commands):]
        assert responses[1]["result"]["isError"] is True
        _, log = app.communicate(timeout=5)
        assert app.returncode == 0, log
        assert "Active tab 1, focused pane 1." in log, log
        assert not path.exists(), "the window left its socket behind"
        print(f"{len(commands)} CLI and {len(tools)} MCP replies match the headless run. {log.strip()}")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="lil-") as directory:
        check(sys.argv[1], Path(directory) / "workspace.sock")
