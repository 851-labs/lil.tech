#!/usr/bin/env python3
"""Opt-in macOS checks. Render offscreen and run only invisible timed windows."""

import json
import subprocess
import sys


SMOKE = ("--smoke", "450")


def run(app, *args, data=b""):
    return subprocess.run(
        [app, *args], input=data, stdout=subprocess.PIPE, check=True, timeout=20,
    ).stdout


def renders(app):
    # Use the app's own default size in points, independent of the screen scale.
    width, _, height = run(app, "--inspect").split(maxsplit=3)[:3]
    for scale in (1, 2):
        w, h = int(width) * scale, int(height) * scale
        frame = run(app, "--render", str(scale))
        header = (f"P7\nWIDTH {w}\nHEIGHT {h}\nDEPTH 4\nMAXVAL 255\n"
                  "TUPLTYPE RGB_ALPHA\nENDHDR\n").encode()
        assert w > 0 and h > 0 and frame.startswith(header), (app, scale, "PAM dimensions")
        pixels = frame[len(header):]
        assert len(pixels) == w * h * 4, (app, scale, "PAM payload")
        colors = {pixels[i:i+3] for i in range(0, len(pixels), 4 * 97) if pixels[i+3]}
        assert len(colors) >= 3, (app, scale, "empty or flat render")


def live_mcp(app, steps):
    messages = [
        dict(jsonrpc="2.0", id=0, method="initialize", params=dict(
            protocolVersion="2025-11-25", capabilities={},
            clientInfo={"name": "native-tests", "version": "1"})),
        dict(jsonrpc="2.0", method="notifications/initialized"),
    ]
    for number, line in enumerate(steps, 1):
        name, space, text = line.partition(" ")
        params = dict(name=name, arguments={"text": text} if space else {})
        messages.append(dict(jsonrpc="2.0", id=number, method="tools/call", params=params))
    data = "".join(json.dumps(m) + "\n" for m in messages).encode()
    lines = run(app, "--live-mcp", *SMOKE, data=data).splitlines()
    hello, *replies = map(json.loads, lines)
    assert hello["id"] == 0 and "tools" in hello["result"]["capabilities"], app
    for number, reply in enumerate(replies, 1):
        assert reply["id"] == number and reply["result"]["isError"] is False, (app, number)
    return [r["result"]["content"] for r in replies]


def check(app, *commands):
    renders(app)
    steps = [*commands, "status"]
    data = ("\n".join(steps) + "\n").encode()
    initial, *expected = map(json.loads, run(app, "--headless", data=b"status\n" + data).splitlines())
    assert len(expected) == len(steps) and all(r["ok"] for r in expected), app
    assert initial["status"] != expected[-1]["status"], (app, "action did not change status")
    assert not run(app, *SMOKE, data=data), (app, "unexpected ordinary smoke output")
    live = run(app, "--live-cli", *SMOKE, data=data)
    assert list(map(json.loads, live.splitlines())) == expected, (app, "live CLI mismatch")
    content = [[{"type": "text", "text": r["status"]}] for r in expected]
    assert live_mcp(app, steps) == content, (app, "live MCP mismatch")
    print(f"{app} passed both render scales and all three smoke modes", flush=True)
    return [r["status"] for r in expected]


def main(calculator, settings, files, notes, playground):
    check(calculator, "digit-7")
    check(settings, "toggle-compact")
    check(files, "pin")
    draft = '  Private "draft" ☕  '
    saved, read, public = check(notes, "replace-note 1 0 " + draft, "read-note")
    assert saved == public and "Private" not in public and read == "1 1 " + draft
    # Avoid comparing a running spring across different clocks.
    check(playground, "reduce-motion", "left")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Run with Python assertions enabled.")
    if len(sys.argv) != 6:
        sys.exit("usage: native_apps.py CALCULATOR SETTINGS FILES NOTES PLAYGROUND")
    main(*sys.argv[1:])
