[Engine notes](../README.md) / [Apps and agents](../apps.md)

# Editing a mail filter while it runs

This is a small experiment with four fictional messages. The Rust filter alternates between unread mail from work and unread mail from any sender. The Python host retains a draft and a selection in memory. It compiles the edited filter while the previous process runs, checks the new result, then switches. It also tries a broken edit and checks that the last good process still answers.

The selected message has ID 4. The work filter returns IDs 1 and 4. The broader filter returns 1, 2 and 4. When compilation failed, the previous process still returned 1 and 4. The draft and selection stayed with the host.

**On this page**

- [Measurements](#measurements)
- [Run the experiment](#run-the-experiment)
- [Source code](#source-code)
- [What to try next](#what-to-try-next)

## Measurements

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

Keep typing in a draft as a new filter builds. Force the new program to fail its first query. Check which revision remains active, which messages match, and whether the most recent keystroke survived.
