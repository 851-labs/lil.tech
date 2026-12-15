"""Run `python3 crates/lil-app/tests/mcp.py target/debug/lil` from Rust/ on macOS."""

from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import socket
import subprocess
import sys
import tempfile


def rpc(method, rid=None, **params):
    request = {"jsonrpc": "2.0", "method": method, "params": params}
    if rid is not None:
        request["id"] = rid
    return json.dumps(request).encode()


def initialize(version="2025-11-25"):
    return rpc("initialize", 1, protocolVersion=version, capabilities={},
               clientInfo={"name": "probe", "version": "1"})


def exchange(path, frames):
    result = subprocess.run([sys.argv[1], "--mcp", path], input=b"\n".join(frames) + b"\n",
                            capture_output=True, check=True, timeout=8)
    rows = [json.loads(line) for line in result.stdout.splitlines()]
    assert all(row["jsonrpc"] == "2.0" for row in rows)
    return rows


def protocols(path):
    ready = rpc("notifications/initialized")
    for version, expected in [("2025-11-25", "2025-11-25"), ("2025-06-18", "2025-06-18"),
                              ("2099-01-01", "2025-11-25")]:
        reply, ping = exchange(path, [initialize(version), ready, rpc("ping", 'a"☃')])
        assert reply["result"]["protocolVersion"] == expected
        assert reply["result"]["capabilities"] == {"tools": {}}
        assert ping["id"] == 'a"☃' and ping["result"] == {}

    meta = {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {}}
    unknown = dict(meta, **{"io.modelcontextprotocol/protocolVersion": "2099-01-01"})
    discovery, listing, missing, bad, unreachable = exchange(path, [
        rpc("server/discover", 0, _meta=meta), rpc("tools/list", 1, _meta=meta),
        rpc("tools/list", 2), rpc("server/discover", 3, _meta=unknown),
        rpc("tools/call", 4, name="status", _meta=meta)])
    versions = discovery["result"]["supportedVersions"]
    assert "2026-07-28" in versions and "2025-11-25" in versions
    for result in (discovery["result"], listing["result"]):
        assert result["resultType"] == "complete"
        assert result["cacheScope"] == "private" and result["ttlMs"] >= 0
        assert result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"] == "lil"
    assert missing["error"]["code"] == -32602
    assert bad["error"]["code"] == -32022 and bad["error"]["data"]["supported"] == versions
    assert unreachable["result"]["isError"] is True and unreachable["result"]["resultType"] == "complete"


def calls(path, listener):
    frames = [rpc("tools/list", 0), initialize(), rpc("tools/list", 2),
              rpc("notifications/initialized"), rpc("tools/list", 3),
              rpc("tools/call", name="tab_close"), rpc("unknown", 4),
              rpc("tools/call", 5, name="raw"), rpc("tools/call", 6, name="status", arguments=[]),
              b"{", b"[]", b"\xff", b"x" * 65537 + rpc("tools/call", 7, name="tab_close"),
              rpc("ping", True), rpc("ping", 8)]
    invalid = [("tab_select", {"id": value}) for value in (True, 0, -1, "1", 1.2, 2**32)]
    invalid += [("status", {"extra": True}), ("pane_split", {}),
                ("pane_focus", {"direction": "left\ntab close"}),
                ("tab_move", {"direction": "down"}), ("pane_move", {"direction": "next"})]
    for i, (name, args) in enumerate(invalid):
        frames.append(rpc("tools/call", 10 + i, name=name, arguments=args))

    commands = ["status", "layout", "pane select 42", "tab new", "tab close", "tab next", "tab prev", "tab select 42",
                "tab move left", "tab move right", "pane close", "pane zoom",
                "pane focus next", "pane focus prev"]
    commands += [f"pane {verb} {side}" for verb in ("split", "focus", "resize", "swap", "move")
                 for side in ("left", "right", "up", "down")]
    for i, command in enumerate(commands):
        words = command.split()
        name = "_".join(words[:2])
        args = {"id": 42} if name in ("tab_select", "pane_select") else (
            {"direction": words[2]} if len(words) == 3 else {})
        frames.append(rpc("tools/call", 100 + i, name=name, arguments=args))

    # One connection per validated tool. No notification or invalid request can reach this socket.
    with ThreadPoolExecutor(1) as pool:
        task = pool.submit(exchange, path, frames)
        for command in commands:
            with listener.accept()[0] as peer:
                peer.settimeout(3)
                assert peer.makefile("rb").readline() == command.encode() + b"\n"
                response = json.dumps({"ok": command != "tab close", "command": command})
                if command == "pane close":
                    response = '{"ok":1}'
                peer.sendall(response.encode() + b"\n")
        rows = task.result()
    assert len(rows) == 13 + len(invalid) + len(commands)
    assert [row["error"]["code"] for row in rows[:12] if "error" in row] == [
        -32602, -32602, -32601, -32602, -32602, -32700, -32600, -32700, -32700, -32600]
    assert rows[12]["id"] == 8 and rows[12]["result"] == {}
    tools = rows[3]["result"]["tools"]
    assert all(isinstance(value, bool) for t in tools for value in t["annotations"].values())
    assert {t["name"] for t in tools if t["annotations"]["readOnlyHint"]} == {"status", "layout"}
    assert {t["name"] for t in tools if t["annotations"]["destructiveHint"]} == {"tab_close", "pane_close"}
    assert len(tools) == 16 and all(not t["inputSchema"]["additionalProperties"] for t in tools)
    assert {t["name"] for t in tools} == {"_".join(c.split()[:2]) for c in commands}
    assert all(row["result"]["isError"] is True for row in rows[13:13 + len(invalid)])
    for i, (command, row) in enumerate(zip(commands, rows[-len(commands):])):
        result = row["result"]
        assert row["id"] == 100 + i
        assert result["isError"] is (command in ("tab close", "pane close"))
        if command != "pane close":
            assert result["structuredContent"]["command"] == command
            assert result["structuredContent"] == json.loads(result["content"][0]["text"])


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="lil-") as directory:
        path = str(Path(directory) / "socket")
        protocols(path)
        with socket.socket(socket.AF_UNIX) as listener:
            listener.bind(path)
            listener.listen()
            listener.settimeout(5)
            calls(path, listener)
    print("MCP discovery, negotiation, validation and all 34 workspace commands passed.")
