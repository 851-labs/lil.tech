#!/usr/bin/env python3
"""Opt-in macOS checks. Render offscreen and run only invisible timed windows."""

import json
import re
from struct import iter_unpack
import subprocess
import sys


SMOKE = ("--smoke", "450")


def run(app, *args, data=b""):
    return subprocess.run(
        [app, *args], input=data, stdout=subprocess.PIPE, check=True, timeout=20,
    ).stdout


def render(app, size, scale, *appearance, options=()):
    w, h = (n * scale for n in size)
    frame = run(app, *options, "--render", str(scale), *appearance)
    header = (f"P7\nWIDTH {w}\nHEIGHT {h}\nDEPTH 4\nMAXVAL 255\n"
              "TUPLTYPE RGB_ALPHA\nENDHDR\n").encode()
    case = (app, size, scale, *appearance)
    assert frame.startswith(header), (*case, "PAM dimensions")
    pixels = frame[len(header):]
    assert len(pixels) == w * h * 4, (*case, "PAM payload")
    colors = {pixels[i:i+3] for i in range(0, len(pixels), 4 * 97) if pixels[i+3]}
    assert len(colors) >= 3, (*case, "empty or flat render")
    return pixels


def check_control(pixels, width, scale, appearance, bounds, case):
    # Look for contrasting marks on a light or dark background, allowing for
    # different fonts and bezels in native controls and in the scene.
    left, top, right, bottom = (n * scale for n in bounds)
    stride = width * scale * 4
    levels = []
    for y in range(top, bottom):
        row = pixels[y * stride + left * 4:y * stride + right * 4]
        levels.extend((r + g + b) // 3 for r, g, b, a in iter_unpack("4B", row) if a)
    assert levels, (*case, "transparent region")
    mean = sum(levels) / len(levels)
    assert (mean > 128) == (appearance == "light"), (*case, "wrong control appearance", mean)
    assert sum(abs(v - mean) > 60 for v in levels) >= 10, (*case, "missing text or control")


def renders(app, window, minimum, controls):
    width, _, height = run(app, "--inspect").split(maxsplit=3)[:3]
    assert (int(width), int(height)) == window, (app, "default size", width, height)
    for scale in (1, 2):
        render(app, window, scale)

    w, h = minimum
    for x, y in ((w - 1, h), (w, h - 1)):
        result = subprocess.run(
            [app, "--size", str(x), str(y), "--inspect"], capture_output=True, timeout=20,
        )
        assert result.returncode == 1 and b"invalid window size" in result.stderr, (
            app, "expected size rejection", x, y, result.stderr,
        )

    for scale, appearance in ((1, "light"), (2, "dark")):
        pixels = render(app, minimum, scale, appearance, options=("--size", str(w), str(h)))
        for name, bounds in controls.items():
            check_control(pixels, w, scale, appearance, bounds, (app, appearance, name))


def gallery_previews(app, minimum):
    # Check the heading, hint, sample and code at their bounds after a jump.
    for page, title, appearance, ids, snippet in (
        ("buttons", "Push and prominent buttons", "light", (100,), "ui.system_button"),
        ("menus", "Different menus per trigger", "light", (2100, 2105), "ui.context_menu"),
        ("fields", "Single-line text", "light", (320,), "ui.field(FIELD"),
        ("fields", "Single-line text", "dark", (320,), "ui.field(FIELD"),
        ("search", "Compact component filter", "dark", (3001,), "ui.search(COMPACT"),
        ("typography", "Truncating long filenames", "dark", (633,), "ui.ellipsized_label"),
        ("editor", "Undoable replacement", "light", (350,), "ui.editor_versioned"),
    ):
        options = ("--size", *map(str, minimum), "--action", page, "--action", "case " + title)
        layout = run(app, *options, "--inspect").decode().splitlines()[1:]
        rows = {int(line.split()[0]): line for line in layout}
        assert rows.keys().isdisjoint({2, 23, 24, 25}), (page, "unexpected page toolbar")
        heading = next(i for i, line in rows.items() if f' Label "{title}" ' in line)
        source = next(i for i, line in rows.items() if snippet in line)
        pixels = render(app, minimum, 1, appearance, options=options)
        for tag in (heading, heading + 1, *ids, source):
            rect = re.search(r" x=([\d.]+) y=([\d.]+) w=([\d.]+) h=([\d.]+)", rows[tag])
            assert rect, (app, page, rows[tag])
            x, y, w, h = map(float, rect.groups())
            assert x >= 0 and x + w <= minimum[0] and y >= 86 and y + h <= minimum[1], rows[tag]
            # The field's focus ring alone must not count as visible text.
            inset = 4 if " Field " in rows[tag] or " Editor " in rows[tag] else 0
            bounds = tuple(map(round, (x + inset, y + inset, x + w - inset, y + h - inset)))
            check_control(pixels, minimum[0], 1, appearance, bounds, (app, title, tag))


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


def check(app, window, minimum, *commands, **controls):
    renders(app, window, minimum, controls)
    steps = [*commands, "status"]
    data = ("\n".join(steps) + "\n").encode()
    initial, *expected = map(json.loads, run(app, "--headless", data=b"status\n" + data).splitlines())
    assert len(expected) == len(steps) and all(r["ok"] for r in expected), app
    assert initial["status"] != expected[-1]["status"], (app, "action did not change status")
    size = ("--size", *map(str, minimum))
    assert not run(app, *size, *SMOKE, data=data), (app, "unexpected ordinary smoke output")
    live = run(app, "--live-cli", *SMOKE, data=data)
    assert list(map(json.loads, live.splitlines())) == expected, (app, "live CLI mismatch")
    content = [[{"type": "text", "text": r["status"]}] for r in expected]
    assert live_mcp(app, steps) == content, (app, "live MCP mismatch")
    print(f"{app} passed default and minimum previews, light/dark controls and all smoke modes", flush=True)
    return [r["status"] for r in expected]


def main(calculator, settings, files, notes, playground, ui_playground):
    # Bounds are (left, top, right, bottom) in points at the minimum size.
    check(calculator, (340, 474), (264, 370), "digit-7", keypad=(20, 160, 180, 250))
    check(settings, (740, 552), (400, 500), "toggle-compact", search=(25, 50, 195, 78))
    check(files, (960, 646), (640, 440), "pin", search=(475, 19, 610, 47), pin=(458, 393, 530, 423))
    draft = '  Private "draft" ☕  '
    saved, read, public = check(
        notes, (824, 544), (558, 392), "replace-note 1 0 " + draft, "read-note",
        pin=(502, 20, 538, 54), editor=(225, 76, 510, 155),
    )
    assert saved == public and "Private" not in public and read == "1 1 " + draft
    # Avoid comparing a running spring across different clocks.
    check(playground, (880, 620), (650, 560), "reduce-motion", "left", presets=(375, 330, 615, 362))
    minimum = (780, 570)
    gallery = check(
        ui_playground, (980, 680), minimum,
        "set-value 1", "editor", "type " + draft, "menus", "case Nested submenus",
        "next-case", "previous-case", "segments", "set-value 2",
        search=(16, 55, 194, 83),
    )
    assert "value=1" in gallery[0].split() and "value=2" in gallery[-1].split()
    assert "modified=true" in gallery[2].split()
    assert "case=10" in gallery[5].split() and "case=9" in gallery[6].split()
    assert all("Private" not in status for status in gallery)
    gallery_previews(ui_playground, minimum)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Run with Python assertions enabled.")
    if len(sys.argv) != 7:
        sys.exit("usage: native_apps.py CALCULATOR SETTINGS FILES NOTES PLAYGROUND UI_PLAYGROUND")
    main(*sys.argv[1:])
