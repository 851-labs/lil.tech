[Engine notes](../README.md) / [Crates and modules](../architecture.md)

# Swapping the spring solver

Can we replace the math in [`Spring::step`](../../Rust/engine/lil-motion/src/lib.rs) without changing the window manager? We tried two implementations of a private function. Each takes an offset from the target, a velocity, elapsed time and spring parameters. Each returns a new offset and velocity.

**On this page**

- [Results](#results)
- [Why the pane disappeared](#why-the-pane-disappeared)
- [Run the comparison](#run-the-comparison)
- [Alternative solver](#alternative-solver)

## Results

We used [the prototype at `3ae1413b`](https://github.com/851-labs/lil.tech/tree/3ae1413b2e129491a92365d48e39fba242702af0/Rust) on Apple silicon with Rust 1.98.1. Both versions used the same `Spring` type, the same stopping rule and the same tests.

| Calculation | Spring tests | Layout tests |
| --- | --- | --- |
| Existing [closed-form solution](../research/chenguini.md#numerical-integration-and-closed-form-springs) | 5 passed | 21 passed |
| [Fourth-order Runge–Kutta](https://mathworld.wolfram.com/Runge-KuttaMethod.html) (RK4) | 5 passed | 20 passed, 1 failed |

This tells us we can change the solver in one module. It also shows why the tests in `lil-motion` alone aren’t enough. We didn’t measure performance or draw pixels.

## Why the pane disappeared

The [continuity test](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L1343-L1417) drags a tab and compares the frames immediately before and after. During one drag with RK4, the test reported a missing pane. We logged the positions for random seed 16.

- The right edge of the test’s content area was at `x = 996`. Two panes on tab 18 started near `x = 1024`. Both were already outside the content area.
- The tab’s offset changed from `0.9999999` pages to `1.0`. [Layout includes a tab’s content](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L574-L603) only while its [offset is less than one page in either direction](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L173-L176).
- The [test](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L1127-L1145) allows a pane to disappear if it has shrunk to almost nothing. These panes were still large, so the assertion failed.

In a separate diagnostic run, we allowed a missing pane if its previous rectangle was entirely outside the test’s content area. Both solvers then passed all 26 tests. That change helped isolate the cause. Before changing the real test, we should decide which rectangle clips the pane and include cases where even a sliver remains visible.

## Run the comparison

Run this from the repository root with Python 3 and the [pinned Rust toolchain](../../Rust/rust-toolchain.toml). It reads the two libraries from commit `3ae1413b` in your local Git history and compiles them in a temporary directory. The first two runs use the original assertions. Expect one failure on the second run on the machine above. The last two runs change only the missing-pane check in the temporary copy. Floating-point results may vary by platform.

<details>
<summary>Run the Rust tests without building GPUI</summary>

````sh
(
  set -eu
  cd Rust
  python3 - <<'PY'
from pathlib import Path
from subprocess import check_output, run
from tempfile import TemporaryDirectory
from textwrap import dedent, indent

rustc = check_output(["rustup", "which", "rustc"], text=True).strip()
revision = "3ae1413b2e129491a92365d48e39fba242702af0"
def prototype(path):
    return check_output(["git", "show", f"{revision}:Rust/crates/{path}"], text=True)

source = prototype("lil-motion/src/lib.rs")
page = Path("../docs/experiments/spring-solvers.md").read_text()
fence = "`" * 3
rk4 = page.split(fence + "rust\n", 1)[1].split("\n" + fence, 1)[0]
start = source.index("            let SpringParams { omega, zeta } = params;")
math = source.index("            let (x, v) = if", start)
end = source.index("            self.value = self.target + x;", math)
closed = """use super::SpringParams;
pub(super) fn sample(x0: f32, v0: f32, dt: f32, params: SpringParams) -> (f32, f32) {
    let SpringParams { omega, zeta } = params;
""" + indent(dedent(source[math:end]), "    ") + "    (x, v)\n}\n"
call = "            let (x, v) = solver::sample(self.value - self.target, self.velocity, dt, params);\n"

with TemporaryDirectory() as tmp:
    root = Path(tmp)
    motion = root / "motion.rs"
    motion.write_text(source[:start] + call + source[end:] + "\nmod solver;\n")
    for file in ("geometry.rs", "lib.rs", "tree.rs", "workspace.rs"):
        (root / file).write_text(prototype(f"lil-layout/src/{file}"))
    lib = root / "liblil_motion.rlib"
    tests = root / "tests"
    def build(*args):
        run([rustc, "--edition=2024", *args], check=True)
    def compare(name, solver, allow_edge_case=False):
        print(name, flush=True)
        (root / "solver.rs").write_text(solver)
        build("--test", motion, "-o", tests)
        run([tests, "--quiet"], check=True)
        build("--crate-type=rlib", "--crate-name=lil_motion", motion, "-o", lib)
        build("--test", root / "lib.rs", "--extern", f"lil_motion={lib}", "-o", tests)
        result = run([tests, "--quiet"], capture_output=True, text=True)
        output = result.stdout + result.stderr
        print(output, flush=True)
        if allow_edge_case and "seed 16, drag tab to 13:" in output and "1 failed;" in output:
            return
        result.check_returncode()

    compare("Closed form", closed)
    compare("RK4", rk4, allow_edge_case=True)
    workspace = root / "workspace.rs"
    original = workspace.read_text()
    check = "old[2] < 0.5 || old[3] < 0.5,"
    if original.count(check) != 1:
        raise RuntimeError("The layout test has changed. Check the reference revision above.")
    workspace.write_text(original.replace(check, """
        old[2] < 0.5 || old[3] < 0.5 ||
        old[0] >= CONTENT.right() || old[1] >= CONTENT.bottom() ||
        old[0] + old[2] <= CONTENT.x || old[1] + old[3] <= CONTENT.y,"""))
    compare("Closed form with the diagnostic check", closed)
    compare("RK4 with the diagnostic check", rk4)
PY
)
````

</details>

## Alternative solver

This experiment uses `f64` for intermediate values and converts back to `f32` at the end of each call. It takes more steps for longer intervals and stiffer springs. The value `0.045` controls the step size in this example. It’s one choice for this comparison.

<details>
<summary>Rust implementation of the private function</summary>

```rust
use super::SpringParams;

pub(super) fn sample(x0: f32, v0: f32, dt: f32, params: SpringParams) -> (f32, f32) {
    let w = f64::from(params.omega);
    let z = f64::from(params.zeta);
    let n = (f64::from(dt) * w / 0.045).ceil().max(1.0) as u32;
    let h = f64::from(dt) / f64::from(n);
    let mut x = f64::from(x0);
    let mut v = f64::from(v0);
    let a = |y: f64, u: f64| -w * w * y - 2.0 * z * w * u;
    for _ in 0..n {
        let (x1, v1) = (v, a(x, v));
        let (x2, v2) = (v + h * v1 / 2., a(x + h * x1 / 2., v + h * v1 / 2.));
        let (x3, v3) = (v + h * v2 / 2., a(x + h * x2 / 2., v + h * v2 / 2.));
        let (x4, v4) = (v + h * v3, a(x + h * x3, v + h * v3));
        x += h * (x1 + 2. * x2 + 2. * x3 + x4) / 6.;
        v += h * (v1 + 2. * v2 + 2. * v3 + v4) / 6.;
    }
    (x as f32, v as f32)
}
```

</details>
