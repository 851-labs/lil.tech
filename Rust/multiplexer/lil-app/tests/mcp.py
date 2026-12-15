"""Pass the path to lil and the same --no-default-features flag used for the build."""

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


def exchange(path, frames, mail=False):
    command = [sys.argv[1], "--mcp", path]
    if mail:
        command.append("--mail")
    result = subprocess.run(command, input=b"\n".join(frames) + b"\n",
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


def respond(listener, command, response):
    with listener.accept()[0] as peer:
        peer.settimeout(3)
        assert peer.makefile("rb").readline() == command.encode() + b"\n"
        data = response if isinstance(response, bytes) else json.dumps(response).encode()
        peer.sendall(data + b"\n")


def against_host(path, listener, frames, replies, mail=False):
    # Require exactly one connection per expected command, in order.
    with ThreadPoolExecutor(1) as pool:
        task = pool.submit(exchange, path, frames, mail)
        for command, response in replies:
            respond(listener, command, response)
        return task.result()


def socket_replies(path, listener):
    # Both clients must read a top-level JSON boolean, regardless of field order or spacing.
    cases = [(b'{"ok":true}', True), (b'  {"items":[{"ok":false}], "ok" : true } ', True),
             (b'{"ok":false}', False), (b'{"nested":{"ok":true}}', False),
             (b'{"ok":"true"}', False), (b'{"ok":1}', False), (b'{"ok":null}', False),
             (b'[{"ok":true}]', False), (b'{"ok":true,"nested":', False),
             (b'{"ok":true}\x00', False), (b'{"ok":true}{}', False)]
    for data, ok in cases:
        with subprocess.Popen([sys.argv[1], "--socket", path, "status"], stdout=subprocess.PIPE) as cli:
            respond(listener, "status", data)
            stdout, _ = cli.communicate(timeout=5)
            assert stdout == data + b"\n" and cli.returncode == (0 if ok else 1), data

    frames = [initialize(), rpc("notifications/initialized")]
    frames.extend(rpc("tools/call", i + 2, name="status") for i in range(len(cases)))
    rows = against_host(path, listener, frames, [("status", data) for data, _ in cases])[1:]
    assert len(rows) == len(cases)
    for row, (data, ok) in zip(rows, cases):
        assert row["result"]["isError"] is (not ok), data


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

    replies = [(cmd, {"ok": 1} if cmd == "pane close" else
                {"ok": cmd != "tab close", "command": cmd}) for cmd in commands]
    rows = against_host(path, listener, frames, replies)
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


def mail_tools(path, listener):
    start = [initialize(), rpc("notifications/initialized"), rpc("tools/list", 2)]
    query = [*start, rpc("tools/call", 3, name="mail_status")]
    _, baseline, unknown = against_host(path, listener, query, [])
    assert unknown["error"]["code"] == -32602
    for probe in ({"ok": False, "error": "mail_disabled"}, {"ok": True},
                  {"ok": 1, "revision": 1}, {"ok": True, "revision": False}):
        _, listing, unknown = against_host(path, listener, query, [("mail status", probe)], mail=True)
        assert listing == baseline and unknown["error"]["code"] == -32602

    meta = {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {}}
    invalid = [("mail_status", {"path": "fixture"}), ("mail_rollback", {"source": "fixture"}),
               ("mail_select", {"id": 4, "draft": "fixture"}), ("mail_select", {})]
    invalid += [("mail_select", {"id": bad}) for bad in (True, 0, -1, 1.5, "4", 2**32)]
    frames = [*start, rpc("tools/list", 3, _meta=meta), rpc("tools/call", 4, name="mail_reload"),
              rpc("tools/call", name="mail_rollback")]
    frames.extend(rpc("tools/call", 10 + i, name=name, arguments=args)
                  for i, (name, args) in enumerate(invalid))
    frames.extend([rpc("tools/call", 30, name="mail_status"),
                   rpc("tools/call", 31, name="mail_select", arguments={"id": 4}, _meta=meta),
                   rpc("tools/call", 32, name="mail_rollback")])
    status = {"ok": True, "revision": 7, "ids": [1, 4]}
    replies = [("mail status", {"ok": True, "revision": 0, "tools": ["mail_reload"]}),
               ("mail status", status), ("mail select 4", {**status, "selected": 4}),
               ("mail rollback", {"ok": False, "error": "no_previous_revision"})]
    _, listing, modern, unknown, *calls = against_host(path, listener, frames, replies, mail=True)
    tools = listing["result"]["tools"]
    assert tools == modern["result"]["tools"] and tools[:-3] == baseline["result"]["tools"]
    assert [tool["name"] for tool in tools[-3:]] == ["mail_status", "mail_select", "mail_rollback"]
    for tool in tools[-3:]:
        schema = tool["inputSchema"]
        assert tool["annotations"]["readOnlyHint"] is (tool["name"] == "mail_status")
        assert tool["annotations"]["destructiveHint"] is (tool["name"] == "mail_rollback")
        assert schema["additionalProperties"] is False
        assert schema["required"] == (["id"] if tool["name"] == "mail_select" else [])
    assert tools[-2]["inputSchema"]["properties"]["id"]["type"] == "integer"
    assert unknown["error"]["code"] == -32602
    assert len(calls) == len(invalid) + 3
    assert all(row["result"]["isError"] is True for row in calls[:-3])
    for row, (_, expected) in zip(calls[-3:], replies[1:]):
        result = row["result"]
        assert result["isError"] is (not expected["ok"])
        assert result["structuredContent"] == json.loads(result["content"][0]["text"]) == expected


def without_mail(path):
    program = sys.argv[1]
    help_text = subprocess.check_output([program, "--help"], timeout=5)
    assert b"mail" not in help_text.lower()
    for args in (["--mcp", path, "--mail"], ["--mail", "--smoke", "200"], ["--render", "mail"]):
        result = subprocess.run([program, *args], input=b"", capture_output=True, timeout=5)
        assert result.returncode == 1 and b"lil --headless" in result.stderr, args


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[2:] not in ([], ["--no-default-features"]):
        sys.exit("usage: mcp.py PATH_TO_LIL [--no-default-features]")
    with_mail = len(sys.argv) == 2
    with tempfile.TemporaryDirectory(prefix="lil-") as directory:
        path = str(Path(directory) / "socket")
        protocols(path)
        with socket.socket(socket.AF_UNIX) as listener:
            listener.bind(path)
            listener.listen()
            listener.settimeout(5)
            socket_replies(path, listener)
            calls(path, listener)
            if with_mail:
                mail_tools(path, listener)
            else:
                without_mail(path)
    mode = "with opt-in Mail tools" if with_mail else "without Mail"
    print(f"MCP discovery, negotiation and all 34 workspace commands passed {mode}.")
