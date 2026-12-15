"""On a logged-in Mac run python3 multiplexer/lil-app/tests/mail.py target/debug/lil."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
from mcp import exchange, initialize, rpc


WORK = 'pub fn matches(u: bool, s: &str) -> bool { u && s.ends_with("@work.example") }'
UNREAD = 'pub fn matches(u: bool, _: &str) -> bool { u }'
BROKEN = 'pub fn matches( /* private-filter-marker */'
FIELDS = {"ok", "revision", "pending", "failed", "ids", "selected", "can_rollback"}


def check(program, directory):
    path, source = directory / "s", directory / "filter.rs"
    source.write_text(WORK)
    other = directory / "other.rs"
    other.write_text(UNREAD)
    deadline = time.monotonic() + 6

    def command(words, ok=True):
        result = subprocess.run([program, "--socket", path, *words.split()],
                                text=True, capture_output=True, timeout=3)
        assert result.returncode == (0 if ok else 1), (words, result)
        assert not result.stderr, (words, result.stderr)
        for secret in ('"draft"', '"source"', "See you at noon", "pub fn matches",
                       "private-filter-marker", str(directory)):
            assert secret not in result.stdout, f"{words} exposed private mail data"
        reply = json.loads(result.stdout)
        assert reply["ok"] is ok, (words, reply)
        if ok and words.startswith("mail "):
            assert set(reply) == FIELDS, (words, set(reply))
        return reply

    def wait_for(label, ready):
        last = None
        while time.monotonic() < deadline:
            if app.poll() is not None:
                raise AssertionError(f"app exited during {label}: {app.stderr.read()}")
            if path.is_socket():
                last = command("mail status")
                if not last["pending"] and ready(last):
                    return last
            time.sleep(0.04)
        raise AssertionError(f"timed out waiting for {label}, last status {last}")

    launch = [program, "--mail-filter", source, "--listen", path, "--smoke", "6000"]
    app = subprocess.Popen(launch, stdin=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True,
                           env=dict(os.environ, TMPDIR=str(directory)))
    try:
        initial = wait_for("initial filter", lambda r: r["revision"] > 0)
        assert initial == dict(ok=True, revision=1, pending=False, failed=False,
                               ids=[1, 4], selected=4, can_rollback=True), initial
        for invalid in ("mail draft", "mail source", "mail select 99", "mail select +1", "mail select 1 extra",
                        f"mail reload {other}", f"mail rollback {other}", f"mail status {other}"):
            command(invalid, ok=False)
        assert command("mail status") == initial
        selected = command("mail select 1")
        assert selected == dict(initial, selected=1), selected

        split = command("pane split down")
        assert split["panes"] == [1, 2] and split["focused_pane"] == 2, split
        away = command("tab new")
        assert away["active_tab"] != split["active_tab"], away
        source.write_text(UNREAD)
        broad = wait_for("in-place save on inactive tab", lambda r: r["revision"] > 1)
        assert broad == dict(selected, revision=2, ids=[1, 2, 4]), broad
        assert command("status") == away, "reloading mail changed the active tab or focus"
        returned = command("tab select 1")
        assert returned == dict(split, tabs=[1, 2]), (split, returned)
        assert command("mail select 4") == dict(broad, selected=4)

        source.write_text(BROKEN)
        failed = wait_for("syntax error", lambda r: r["failed"])
        assert failed == dict(broad, selected=4, failed=True), failed
        restored = command("mail rollback")
        assert restored == dict(initial, can_rollback=False), restored
        assert source.read_text() == BROKEN, "rollback overwrote the edited filter"

        # Simulate an editor that saves to a new inode and replaces the old one.
        other.replace(source)
        saved = wait_for("rename save", lambda r: r["revision"] > broad["revision"])
        assert saved == dict(broad, revision=saved["revision"], selected=4), saved
        assert command("status") == returned

        start = [initialize(), rpc("notifications/initialized"), rpc("tools/list", 2)]
        _, plain = exchange(path, start)
        assert not any(t["name"].startswith("mail_") for t in plain["result"]["tools"])
        _, listing, status, opened, reverted = exchange(path, [
            *start, rpc("tools/call", 3, name="mail_status"),
            rpc("tools/call", 4, name="mail_select", arguments={"id": 1}),
            rpc("tools/call", 5, name="mail_rollback"),
        ], mail=True)
        assert len(listing["result"]["tools"]) == len(plain["result"]["tools"]) + 3
        assert status["result"]["structuredContent"] == saved
        assert opened["result"]["structuredContent"] == dict(saved, selected=1)
        assert reverted["result"]["structuredContent"] == dict(restored, selected=1)
        assert command("mail status") == reverted["result"]["structuredContent"]
        assert command("status") == returned
        command("pane select 1")
        command("pane close")
        command("mail status", ok=False)
        assert exchange(path, start, mail=True)[1] == plain
        _, log = app.communicate(timeout=7)
        assert app.returncode == 0, log
        assert not path.exists(), "window left its socket behind"
        assert not list(directory.glob("lil-mail-*")), "worker files were left behind"
        print("Mail reload, selection, inactive tab, failed edit, rollback, atomic save and live MCP passed.")
    finally:
        if app.poll() is None:
            app.kill()
            app.wait()
        app.stderr.close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="lm-") as tmp:
        check(sys.argv[1], Path(tmp))
