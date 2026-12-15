#!/usr/bin/env python3
"""Exercise every advertised action in fresh CLI and MCP sessions."""

import json
from pathlib import Path
import re
import subprocess
import sys


def run(app, mode, lines):
    runner = ["node", "--disable-warning=ExperimentalWarning", str(Path(__file__).with_name("wasi.mjs"))] if app.endswith(".wasm") else []
    process = subprocess.run(
        [*runner, app, mode], input="\n".join(lines) + "\n", encoding="utf-8",
        stdout=subprocess.PIPE, check=True, timeout=20,
    )
    assert process.stdout.endswith("\n"), (app, mode, "missing reply terminator")
    return [json.loads(line) for line in process.stdout[:-1].split("\n")]


def mcp(app, steps):
    def request(number, method, **params):
        return json.dumps(dict(jsonrpc="2.0", id=number, method=method, params=params))

    messages = [
        request(0, "initialize", protocolVersion="2025-11-25", capabilities={},
                clientInfo={"name": "actions-test", "version": "1"}),
        json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        request(1, "tools/list"),
    ]
    for number, line in enumerate(steps, 2):
        name, space, text = line.partition(" ")
        args = {"text": text} if space else {}
        messages.append(request(number, "tools/call", name=name, arguments=args))
    replies = run(app, "--mcp", messages)
    assert len(replies) == len(steps) + 2, (app, "MCP reply count")
    for number, reply in enumerate(replies):
        assert reply["jsonrpc"] == "2.0" and reply["id"] == number, (app, number)
    hello = replies[0]["result"]
    assert hello["protocolVersion"] == "2025-11-25" and "tools" in hello["capabilities"], app
    return replies[1]["result"]["tools"], replies[2:]


def check_catalog(app, actions, tools):
    names = [a["id"] for a in actions] + ["status"]
    assert len(set(names)) == len(names), (app, "duplicate ID")
    assert [t["name"] for t in tools] == names, (app, "catalog order")
    for action, tool in zip(actions, tools):
        assert action["description"] == tool["description"], (app, action)
        schema = {"type": "object", "properties": {}, "additionalProperties": False}
        if "argument" in action:
            assert action["argument"] == "text", (app, action)
            schema.update(properties={"text": {"type": "string"}}, required=["text"])
        assert tool["inputSchema"] == schema, (app, tool)
    return names


def compare(app, commands, rejected=None):
    rejected = rejected or {}
    steps = ["status", "no-such-action", "status", *commands]
    catalog, *rows = run(app, "--headless", ["list", *steps])
    tools, replies = mcp(app, steps)
    assert catalog["ok"] and len(rows) == len(steps), (app, "CLI reply count")
    names = check_catalog(app, catalog["actions"], tools)
    succeeded = set()
    for command, row, reply in zip(steps, rows, replies):
        if command == "no-such-action":
            assert row["ok"] is False and row["error"] == "unknown_action", app
            assert reply["error"]["code"] == -32602, app
            continue
        name = command.partition(" ")[0]
        assert name in names, (app, name, "missing from catalog")
        result = reply["result"]
        failed = command in rejected
        assert row["ok"] is (not failed), (app, name, "CLI outcome")
        assert result["isError"] is failed, (app, name, "MCP outcome")
        if failed:
            assert row["error"] == rejected[command], (app, name, "wrong error")
        text = row["message" if failed else "status"]
        assert result["content"] == [{"type": "text", "text": text}], (app, name, "content")
        if not failed:
            succeeded.add(name)
    missing = set(names) - succeeded
    assert not missing, (app, "add successful CLI and MCP cases for", sorted(missing))
    assert rows[0] == rows[2], (app, "unknown action changed state")
    return [row.get("status") for row in rows[3:]]


def main(calculator, settings, files, notes, playground, ui_playground):
    values = compare(calculator, [
        "digit-2", "add", "digit-4", "equals", "equals",
        "subtract", "digit-6", "multiply", "digit-9", "divide", "digit-3", "equals",
        "clear", "digit-7", "digit-1", "decimal", "digit-0", "digit-5", "digit-8",
        "backspace", "sign", "percent",
    ])
    assert values[3:5] == ["6", "10"], "calculator repeat equals"
    assert values[11:13] == ["12", "0"], "calculator chained operators and clear"
    assert values[-4:] == ["71.058", "71.05", "-71.05", "-0.7105"]

    # A missing argument must fail. An explicit empty string clears the filter.
    prefs = compare(settings, [
        "status", "theme-plum", "toggle-contrast", "filter High contrast",
        "filter", "status", "filter ", "reset-defaults",
        "theme-pine", "theme-ocean", "toggle-compact", "toggle-descriptions",
        "toggle-sort", "filter compact", "clear-filter", "find", "about", "back", "forward",
        "appearance", "accessibility", "layout", "organization", "changes", "general", "all-settings",
        "changed-only",
    ], rejected={"filter": "invalid_arguments"})
    initial, themed, toggled, filtered, _, current, cleared, restored = prefs[:8]
    assert "theme=Plum" in themed and "contrast=true" in toggled
    assert "visible=[High contrast]" in filtered and current == filtered
    assert cleared == toggled and restored == initial
    assert "theme=Pine" in prefs[8] and prefs[9] == initial
    assert "changed_only=true" in prefs[-1] and "Color theme" not in prefs[-1]

    browser = compare(files, [
        "next", "pin", "sort-size", "filter Brand assets", "first", "open", "back",
        "show-all", "folders-only", "show-all", "sort-kind", "sort-name", "last",
        "previous", "page-up", "page-down", "scroll-up", "scroll-down", "reveal",
    ])
    _, pinned, sorted_by_size, filtered, selected, opened, back = browser[:7]
    assert "pins=1" in pinned and "sort=Size" in sorted_by_size
    assert "shown=1 " in filtered and opened != selected and back == selected
    all_items, folders, unfiltered = browser[7:10]
    assert all_items == unfiltered and folders != all_items
    visible, scrolled, returned, revealed = browser[-4:]
    assert scrolled != visible and returned == revealed == visible

    secret = '  Private "draft" ☕ 🗒️ \\ two spaces  '
    stale = "replace-note 1 0 overwritten"
    notebook = compare(notes, [
        "read-note", "replace-note 1 0 " + secret, "status", "read-note", stale, "read-note",
        "new-note", "pin-note", "next-note", "previous-note",
    ], rejected={stale: "rejected"})
    before, saved, public, read, _, after, new, pinned, older, previous = notebook
    assert before.startswith("1 0 ") and read == after == "1 1 " + secret, "Notes round-trip"
    assert saved == public and re.fullmatch(r"notes=\d+ selected=1 revision=1", public), (
        "Notes status should contain only the count, selection and revision"
    )
    assert new == pinned == previous and older.endswith("selected=1 revision=1")

    # JSON supports embedded line breaks in one MCP argument.
    draft = secret + "\n\nSecond paragraph\r\nLast line\n"
    _, replies = mcp(notes, ["replace-note 1 0 " + draft, "status", "read-note"])
    for reply, text in zip(replies, (public, public, "1 1 " + draft)):
        result = reply["result"]
        assert result["isError"] is False
        assert result["content"] == [{"type": "text", "text": text}], "multiline Notes"

    motion = compare(playground, [
        "left", "seek 120", "seek invalid", "status", "reverse", "reduce-motion",
        "reduce-motion", "reset", "right", "quick", "smooth", "bouncy",
        "shorter", "longer", "less-damping", "more-damping", "replay", "pause",
    ], rejected={"seek invalid": "rejected"})
    _, paused, _, current, reversed_motion, reduced = motion[:6]
    assert "Paused" in paused and "time=120ms" in paused and current == paused
    assert "target=100.00%" in reversed_motion and "Reduced motion" in reduced
    assert motion[-2].startswith("Replay") and motion[-1].startswith("Paused")

    pages = [
        "buttons", "switches", "segments", "menus", "custom", "fields", "search", "editor",
        "symbols", "colors", "typography", "glass", "window",
    ]
    examples = []
    for page in pages:
        examples.extend([
            (page, f"page={page}"), ("next-case", "case=2"), ("previous-case", "case=1"),
        ])
    examples += [
        ("buttons", "value=0"), ("set-value 1", "value=1"), ("reset", "value=0"),
        ("next", "page=switches"), ("previous", "page=buttons"),
        ("segments", "value=0"), ("set-value 2", "value=2"),
        ("set-value 3", None), ("status", "value=2"),
        ("menus", "case=1"), ("case 3", "case=3"), ("case Basic actions", "case=1"),
        ("case Nested submenus", "case=9"), ("case 0", None), ("status", "case=9"),
        ("case", None), ("case no such example", None), ("status", "case=9"),
        ("find", "matches=13"), ("filter Repeated labels", "case=13"),
        ("filter", None), ("status", "matches=1"), ("clear-filter", "matches=13"),
        ("filter no such example", "case=0"), ("clear-filter", "case=1"),
        ("fields", "modified=false"), ("type " + secret, "modified=true"),
        ("search", "modified=false"), ("type park", "modified=true"),
        ("editor", "modified=false"), ("type " + secret, "modified=true"),
        ("status", "modified=true"), ("reset", "modified=false"),
    ]
    gallery = compare(ui_playground, [command for command, _ in examples], rejected={
        "set-value 3": "rejected", "filter": "invalid_arguments", "case": "invalid_arguments",
        "case 0": "rejected", "case no such example": "rejected",
    })
    for (command, expected), status in zip(examples, gallery):
        if expected:
            assert expected in status.split(), (ui_playground, command, expected, status)
            assert "Private" not in status, "UI Playground text leaked"
    print("CLI and MCP agree on every action in Calculator, Settings, Files, Notes, "
          "Spring Playground and UI Playground.")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Run with Python assertions enabled.")
    if len(sys.argv) != 7:
        sys.exit("usage: actions.py CALCULATOR SETTINGS FILES NOTES PLAYGROUND UI_PLAYGROUND")
    main(*sys.argv[1:])
