[Engine notes](../README.md) / [Apps and agents](../apps.md)

# Editing a mail filter while it runs

Start a reply to message 4, then change a filter to show all unread messages. The filter runs on four fictional messages. You can keep typing while the edited Rust file compiles.

The work filter returns IDs 1 and 4. The broader filter adds ID 2. The [pane](../../Rust/examples/lil-mail/src/pane.rs) owns the draft. It passes the [filter](../../Rust/examples/lil-mail/filter.rs) the unread flag and sender address for each sample.

**On this page**

- [Try it in a pane](#try-it-in-a-pane)
- [Edit a filter in the terminal](#edit-a-filter-in-the-terminal)
- [Measurements](#measurements)
- [Run the experiment](#run-the-experiment)
- [Source code](#source-code)
- [What to try next](#what-to-try-next)

## Try it in a pane

To try the sample inbox on macOS, run `cargo run -p lil-app -- --mail` from `Rust/`. Click a message or use the arrow keys in the reply field. Click a word in the message, then resize the pane. The highlight follows the word when the line breaks change. Replies live in memory and go away when you close the pane. Nothing can send mail.

The [example](../../Rust/examples/lil-mail/) uses the default `mail-demo` feature. Building `lil-app` with `--no-default-features` leaves out the sample, file compilation and mail commands.

**Use `--mail-filter` only with a file you trust.** It runs Rust on launch and after each save with your account’s permissions. Anyone or any tool that can edit that file can run code on your Mac. The separate process has no sandbox.

To try a live edit, run this from the repository root. It prints the path of a copy you can edit without changing the repository.

```sh
cd Rust
dir=$(mktemp -d)
cp examples/lil-mail/filter.rs "$dir/filter.rs"
echo "$dir/filter.rs"
cargo run --offline --locked -p lil-app -- --mail-filter "$dir/filter.rs"
```

1. Start a reply to Dani. Select a few words in your draft.
2. In the printed file, replace `unread && sender.ends_with("@work.example")` with `unread`. Save. Ben should appear between Ada and Dani. Your selection and undo history should still work.
3. Delete the closing brace and save. The last successful filter remains active. The terminal shows the compiler error.
4. Press ⇧⌘R to restore the previous result. Your source file still contains the syntax error. Fix it and save, or press ⌘R to retry the current file.

The [watcher](../../Rust/crates/lil-macos/native/watch.m) waits for a 100 ms pause after a save. It also handles an editor renaming a temporary file over the original. If you save again during a build, [the worker](../../Rust/examples/lil-mail/src/live.rs) drops the superseded result and builds the latest file. A compile has 30 seconds. The program has three seconds to answer. A result can be any ordered subset of the four IDs, including an empty list.

The reader keeps the open message even if a new filter hides it from the list. Each message has its own draft, scroll position and highlighted word. AppKit owns the caret, text selection, marked text and undo stack while the field stays mounted. Switching messages or opening a palette replaces that editor.

Run `cargo build -p lil-app && python3 crates/lil-app/tests/mail.py target/debug/lil` from `Rust/` to [test the window](../../Rust/crates/lil-app/tests/mail.py) with disposable source. It stays hidden. The [Rust tests](../../Rust/examples/lil-mail/src/pane/tests.rs) cover editing during a build and clicking a word after a resize.

## Edit a filter in the terminal

**Use only local Rust code you trust.** The compiler and the program run with your account’s permissions. There’s no sandbox.

From the repository root, make a private copy of the example and start the [terminal host](../../Rust/examples/lil-mail/examples/terminal/main.rs). This version waits for an explicit reload and checks the exact message IDs you request.

```sh
cd Rust
dir=$(mktemp -d)
cp examples/lil-mail/filter.rs "$dir/filter.rs"
echo "$dir/filter.rs"
cargo run --offline --locked -p lil-mail --example terminal -- "$dir/filter.rs"
```

1. Enter `reload 1,4`. The numbers tell the host which IDs you expect. Wait for revision 1.
2. In the file at the printed path, change the function body to `unread`. Save it and enter `reload 1,2,4`.
3. Type `type  today` with two spaces after `type`. The draft should say “See you at noon today.” Use `show` to check the results.
4. Leave the source alone and enter `reload 1,4`. The result fails the check. Revision 2 stays active.
5. Enter `rollback` to restore revision 1. The draft and the file stay as you left them. Enter `undo` to undo the typing, then `quit`.

[lil-mail](../../Rust/examples/lil-mail/src/lib.rs) copies the source on request, builds it in a fresh directory and runs the candidate once on a background thread. A failed compile, wrong answer or timeout leaves the previous result intact. Run `cargo test --offline --locked -p lil-mail` to exercise those paths with [fixture code](../../Rust/examples/lil-mail/src/tests.rs) and check [typing during a build](../../Rust/examples/lil-mail/examples/terminal/tests.rs).

## Measurements

These timings come from the original experiment below. Its Python host kept the previous process running until a fresh worker passed its first query. After a failed build the original process still answered with IDs 1 and 4. The terminal example above starts a short-lived process per check.

We measured two batches of ten edits on an M4 Max with Rust 1.98.1. Each batch started with a warm-up. Both batches alternated between the same two filters.

| Elapsed time in milliseconds | Batch 1 | Batch 2 |
| --- | ---: | ---: |
| First run with compilation | 540.05 | 460.66 |
| Write, build, start and check the result, median | 195.09 | 135.99 |
| Compile and link, median | 94.55 | 92.16 |
| Start the fresh executable and verify its reply, median | 100.81 | 42.56 |

The stage medians come from separate lists. Their sum can differ from the median total. In two controls of ten samples each, launching a previously run executable and checking the reply took 3.14 ms at the median. Querying a running worker took 0.016 ms. These controls test a fixed filter. They do not measure parsing and applying a new filter rule.

These numbers exclude agent generation, file watching, permission checks, rendering, presentation and cleanup of the old process. A whole app will have different build costs. The host owns the draft throughout, so this test also leaves migration of app state across versions open.

<details>
<summary>Time from source edit to verified result for each run</summary>

| Edit | Batch 1 (ms) | Batch 2 (ms) |
| --- | ---: | ---: |
| 1 | 202.84 | 135.89 |
| 2 | 196.51 | 133.35 |
| 3 | 195.56 | 136.09 |
| 4 | 194.99 | 144.44 |
| 5 | 194.98 | 154.84 |
| 6 | 192.81 | 145.59 |
| 7 | 197.46 | 144.27 |
| 8 | 195.01 | 127.68 |
| 9 | 191.55 | 134.91 |
| 10 | 195.16 | 131.06 |

</details>

## Run the experiment

On macOS, run this block from the repository root with Python 3 and the Rust toolchain installed through rustup. It extracts the three examples below into a temporary directory, runs the edit test, then runs the two controls.

The examples use fake messages and run with your local permissions. They have no sandbox. Review the [source code](#source-code) before running a modified version.

````sh
(
  set -eu
  cd Rust
  python3 - <<'PY'
from pathlib import Path
from tempfile import TemporaryDirectory
import re
import subprocess
import sys

text = Path("../docs/experiments/mail-filter.md").read_text()
with TemporaryDirectory() as tmp:
    for name in ("filter.rs", "probe.py", "control.py"):
        pattern = r"^### " + re.escape(name) + r"\n+```\w+\n(.*?)^```$"
        body, = re.findall(pattern, text, re.M | re.S)
        (Path(tmp) / name).write_text(body)
    for script in ("probe.py", "control.py"):
        subprocess.run([sys.executable, str(Path(tmp) / script)], check=True)
PY
)
````

## Source code

<details>
<summary>Show the Rust filter, Python host and control measurements</summary>

### filter.rs

```rust
use std::io::{self, BufRead, Write};

fn matches(unread: bool, sender: &str) -> bool {
    unread && sender.ends_with("@work.example")
}

fn main() -> io::Result<()> {
    // Each request ends with a blank line. Reply with matching message IDs.
    let mut ids = Vec::new();
    for line in io::stdin().lock().lines() {
        let row = line?;
        if row.is_empty() {
            println!("{}", ids.join(","));
            io::stdout().flush()?;
            ids.clear();
        } else {
            let mut fields = row.split('\t');
            let id = fields.next().unwrap();
            let unread = fields.next().unwrap() == "unread";
            let sender = fields.next().unwrap();
            if matches(unread, sender) {
                ids.push(id.to_owned());
            }
        }
    }
    Ok(())
}
```

### probe.py

```python
"""From lil.tech/Rust, run python3 /path/to/probe.py. Only uses fake mail.
This executes the supplied local Rust source directly. There is no sandbox.
"""
from pathlib import Path
from statistics import median
from subprocess import PIPE, Popen, check_output, run
from tempfile import TemporaryDirectory
from time import perf_counter_ns
import json
import os
import select

RUSTC = check_output(["rustup", "which", "rustc"], text=True).strip()
BASE = Path(__file__).with_name("filter.rs").read_text()
WORK = 'unread && sender.ends_with("@work.example")'
ALL = 'unread && !sender.is_empty()'
MAIL = (b"1\tunread\ta@work.example\n"
        b"2\tunread\tb@home.example\n"
        b"3\tread\tc@work.example\n"
        b"4\tunread\td@work.example\n\n")
STATE = {"draft": "See you at noon", "selected": "4"}
FIELDS = ["write_ms", "build_ms", "start_and_verify_ms", "total_ms"]


def query(worker):
    worker.stdin.write(MAIL)
    worker.stdin.flush()
    if not select.select([worker.stdout], [], [], 3)[0]:
        raise TimeoutError("no filter answer")
    return worker.stdout.readline().decode().strip()


def stop(worker):
    if worker:
        worker.stdin.close()
        worker.wait(timeout=3)
        worker.stdout.close()


def main(tmp):
    print(check_output([RUSTC, "-vV"], text=True).strip())
    active = None
    state = STATE.copy()
    host = os.getpid()
    rows = []
    try:
        for i in range(11):  # One warm-up plus ten measured edits.
            logic, expected = (ALL, "1,2,4") if i % 2 else (WORK, "1,4")
            source = BASE.replace(WORK, logic)
            binary = tmp / f"filter-{i}"
            start = perf_counter_ns()
            (tmp / "filter.rs").write_text(source)
            written = perf_counter_ns()
            run([RUSTC, "--edition=2024", "filter.rs", "-o", binary],
                cwd=tmp, check=True)
            built = perf_counter_ns()
            candidate = Popen([binary], stdin=PIPE, stdout=PIPE, cwd=tmp)
            if query(candidate) != expected:
                stop(candidate)
                raise ValueError("candidate failed fixtures")
            old, active = active, candidate
            end = perf_counter_ns()
            stop(old)
            assert state == STATE and os.getpid() == host
            assert state["selected"] in expected.split(",")
            timings = (written-start, built-written, end-built, end-start)
            row = dict(zip(FIELDS, [n / 1e6 for n in timings]))
            row.update(edit=i, source_bytes=len(source.encode()),
                       binary_bytes=binary.stat().st_size, matches=expected)
            print(("warmup" if i == 0 else "sample"), json.dumps(row))
            if i:
                rows.append(row)

        # Write one syntax error. Re-query the same worker after rustc fails.
        last = active.pid
        (tmp / "filter.rs").write_text(BASE.replace(WORK, "unread &&"))
        bad = run([RUSTC, "--edition=2024", "filter.rs", "-o", "invalid"],
                  cwd=tmp, stderr=PIPE)
        assert bad.returncode != 0 and b"expected expression" in bad.stderr
        assert query(active) == "1,4" and last == active.pid
        assert state == STATE and os.getpid() == host
        print("Syntax error rejected. Previous worker returned IDs 1,4.",
              "Parent, draft and selection unchanged.")
        for key in FIELDS:
            values = [r[key] for r in rows]
            print(key, "min", min(values), "median", median(values), "max", max(values))
    finally:
        stop(active)


if __name__ == "__main__":
    with TemporaryDirectory(prefix="lil-workers-", dir=Path(__file__).resolve().parent) as tmp:
        main(Path(tmp))
```

### control.py

```python
"""Two controls with the same immutable filter and four fake emails."""
from pathlib import Path
from statistics import median
from subprocess import PIPE, Popen, run
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from probe import BASE, RUSTC, query, stop

with TemporaryDirectory(prefix="lil-control-", dir=Path(__file__).resolve().parent) as path:
    tmp = Path(path)
    (tmp / "filter.rs").write_text(BASE)
    binary = tmp / "filter"
    run([RUSTC, "--edition=2024", "filter.rs", "-o", binary], cwd=tmp, check=True)

    def launch():
        return Popen([binary], stdin=PIPE, stdout=PIPE, cwd=tmp)

    # Warm the binary, then compare relaunching it with keeping it open.
    live = launch()
    try:
        assert query(live) == "1,4"
        for mode in ["same binary, new process", "same live process"]:
            timings = []
            for _ in range(10):
                start = perf_counter_ns()
                worker = launch() if mode == "same binary, new process" else live
                assert query(worker) == "1,4"
                timings.append((perf_counter_ns() - start) / 1e6)
                if worker != live:
                    stop(worker)
            print(mode, "ms", timings)
            print("median ms", median(timings))
    finally:
        stop(live)
```

</details>

## What to try next

Try a second process editing the same file while a user is typing in the source editor. We need to decide how to report conflicts before letting an agent overwrite a newer local edit. A store also needs to restrict what both a build and its resulting program can access.
