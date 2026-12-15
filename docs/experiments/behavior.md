[Engine notes](../README.md) / [Engine plan](../engine-plan.md)

# Pane and tab behavior

These six tests use the [layout](../../Rust/crates/lil-layout/src/lib.rs) and [motion](../../Rust/crates/lil-motion/src/lib.rs) crates. The [replay helper](#replay-helper) supplies a clock, simulated redraws and the prototype’s rule for held keys.

We can compare two ways of applying the same inputs. Suppose you close a pane 15 ms after a frame. Should the pane spend those 15 ms opening or closing?

**On this page**

- [Run the examples](#run-the-examples)
- [Close a pane while it opens](#close-a-pane-while-it-opens)
- [Close just before, on or after a frame](#close-just-before-on-or-after-a-frame)
- [Hold Next Tab](#hold-next-tab)
- [Press the key several times](#press-the-key-several-times)
- [Move focus as soon as a pane closes](#move-focus-as-soon-as-a-pane-closes)
- [Read the same frame twice](#read-the-same-frame-twice)
- [What’s still open](#whats-still-open)
- [Replay helper](#replay-helper)

## Run the examples

With the [pinned Rust toolchain](../../Rust/rust-toolchain.toml) installed through rustup, run the following block from the repository root. It builds the helper in a temporary directory and runs the Rust examples in this file with `rustdoc --test`.

````sh
(
  set -eu
  cd Rust
  export LIL_REPLAY_MODE=event
  spec=../docs/experiments/behavior.md
  tmp=$(mktemp -d)
  cleanup_replay() {
    for f in replay.rs liblil_motion.rlib liblil_layout.rlib libreplay.rlib; do
      if test -f "$tmp/$f"; then rm "$tmp/$f"; fi
    done
    rmdir "$tmp"
  }
  trap cleanup_replay EXIT
  awk '/^```rs$/ {copy=1; next} /^```$/ {copy=0} copy' "$spec" > "$tmp/replay.rs"
  rustc_path=$(rustup which rustc)
  rustdoc_path=$(rustup which rustdoc)
  "$rustc_path" --edition=2024 --crate-type=rlib --crate-name lil_motion \
    crates/lil-motion/src/lib.rs -o "$tmp/liblil_motion.rlib"
  "$rustc_path" --edition=2024 --crate-type=rlib --crate-name lil_layout \
    crates/lil-layout/src/lib.rs --extern lil_motion="$tmp/liblil_motion.rlib" \
    -o "$tmp/liblil_layout.rlib"
  "$rustc_path" --edition=2024 --crate-type=rlib --crate-name replay \
    "$tmp/replay.rs" -L "$tmp" --extern lil_layout="$tmp/liblil_layout.rlib" \
    -o "$tmp/libreplay.rlib"
  "$rustdoc_path" --test --edition=2024 "$spec" -L "$tmp" \
    --extern replay="$tmp/libreplay.rlib" --extern lil_layout="$tmp/liblil_layout.rlib"
)
````

- `event` advances motion to each input time, then applies the input. The pane spends those 15 ms opening. All six tests should pass.
- `frame` applies the inputs since the last frame, then advances the whole interval, so the pane spends those 15 ms closing. Change `LIL_REPLAY_MODE=event` to `LIL_REPLAY_MODE=frame` above to model the prototype at [3ae1413b](https://github.com/851-labs/lil.tech/tree/3ae1413b2e129491a92365d48e39fba242702af0/Rust). Both width tests and the held-key test should fail. The command exits with a nonzero status in this case.

Both modes skip native event delivery, GPUI, the app’s cap on elapsed time, pixel rendering and presentation.

## Close a pane while it opens

Split a 992 × 656 pt workspace to the right. Close the incoming pane 65 ms later. At 100 ms, its width should agree across redraw schedules. We allow 0.01 pt of rounding error. The absolute width can change as we tune the spring.

```rust
use replay::pane_width_at_100_ms;
let widths = [30, 60, 120, 240].map(|hz| pane_width_at_100_ms(hz, 65.0));
assert!(widths.iter().all(|&w| w.is_finite() && w > 0. && w < 992.));
let max = widths.iter().copied().fold(f32::NEG_INFINITY, f32::max);
let min = widths.iter().copied().fold(f32::INFINITY, f32::min);
assert!(max - min < 0.01, "Pane widths in points at 100 ms {widths:?}");
```

## Close just before, on or after a frame

Small changes in input time can legitimately change the width. Compare the same event time across schedules. A display exactly at an event time reads the updated state. Include 144 Hz, where 100 ms itself is an extra observation.

```rust
use replay::pane_width_at_100_ms;
for t in [32., 49.99, 50., 50.01, 65., 70., 85.] {
    let reference = pane_width_at_100_ms(240, t);
    for hz in [30, 60, 90, 120, 144] {
        let width = pane_width_at_100_ms(hz, t);
        assert!((reference - width).abs() < 0.01,
                "Closed at {t} ms, {hz} Hz gave {width} pt, 240 Hz gave {reference} pt");
    }
}
```

## Hold Next Tab

Start on the first of five tabs. Press Next Tab at 0 ms, then send four repeats. At each repeat’s timestamp, advance only if the active tab is more than halfway in view. With the current spring, the press selects tab 2 and only the first repeat advances to tab 3.

In both keyboard tests, `next_tab` supplies the press at 0 ms. We replay the sequence with zero through four additional inputs to check the selected tab after every step.

```rust
use replay::next_tab;
let repeats = [265, 299, 334, 368];
let rates = [30, 60, 90, 120, 144, 240];
let tabs = rates.map(|hz| {
    [0, 1, 2, 3, 4].map(|n| next_tab(hz, &repeats[..n], true))
});
assert_eq!(tabs, [[2, 3, 3, 3, 3]; 6], "Selected tabs at {rates:?} Hz");
```

## Press the key several times

Five deliberate presses should visit all five tabs and wrap to the first. The two presses at 1 ms should select tabs 3 and 4 in order, even though there’s no time to draw between them.

```rust
use replay::next_tab;
let presses = [1, 1, 2, 3];
let rates = [30, 60, 90, 120, 144, 240];
let tabs = rates.map(|hz| {
    [0, 1, 2, 3, 4].map(|n| next_tab(hz, &presses[..n], false))
});
assert_eq!(tabs, [[2, 3, 4, 5, 1]; 6], "Selected tabs at {rates:?} Hz");
```

## Move focus as soon as a pane closes

The old pane may still be visible. It should already be out of the set of focusable panes. After settling, it should also disappear from drawing and the workspace should report no motion.

```rust
use lil_layout::{Direction, Rect, Workspace};
let mut w = Workspace::default();
w.set_bounds(Rect::new(80., 0., 920., 36.), Rect::new(4., 40., 992., 656.));
let original = w.focused_pane();
let opening = w.split(Direction::Right);
w.tick(0.065);
assert_eq!(w.focused_pane(), opening);
w.close_pane();
assert_eq!(w.focused_pane(), original);
assert_eq!(w.pane_ids(), [original]);
let visible = |w: &Workspace| w.frame().tabs[0].content.as_ref().unwrap()
    .panes.iter().any(|p| p.id == opening);
assert!(visible(&w));
for _ in 0..240 { w.tick(1.0/120.0); }
assert!(!visible(&w));
assert!(!w.tick(1.0/120.0));
```

## Read the same frame twice

Asking what to draw twice should leave the active tab, focus and rendered geometry alone.

```rust
use lil_layout::{Direction, Rect, Workspace};
let mut w = Workspace::default();
w.set_bounds(Rect::new(80., 0., 920., 36.), Rect::new(4., 40., 992., 656.));
w.split(Direction::Right);
w.tick(0.065);
let snapshot = || (w.active_tab(), w.focused_pane(), w.frame().tabs[0].content
    .as_ref().unwrap().panes.iter().map(|p| (p.id, p.rect)).collect::<Vec<_>>());
let before = snapshot();
assert_eq!(before.2.len(), 2);
assert_eq!(before, snapshot());
```

## What’s still open

Should a held key advance after a long pause with no visible frame? How should we handle late input, and when should we remove settled panes if no one requests a redraw? Once the new scheduler exists, run these examples through it and remove the duplicate timing policy from the helper.

## Replay helper

The command above extracts this block as `replay.rs`. It uses the actual workspace for both timing policies.

<details>
<summary>Rust source for the simulated clock and inputs</summary>

```rs
//! Feed a real lil-layout Workspace synthetic events and display opportunities.
//! The choice of when to tick lives here so both policies see identical input.
//! Once the app exposes its event loop as a library, drive that directly.
use lil_layout::{Direction, Rect, Workspace};

struct Replay {
    workspace: Workspace,
    hz: u32,
    frame: u32,
    time_ms: f64,
}

impl Replay {
    fn new(hz: u32, workspace: Workspace) -> Self {
        assert!(hz > 0);
        Self {
            workspace,
            hz,
            frame: 1,
            time_ms: 0.0,
        }
    }

    fn tick_to(&mut self, ms: f64) {
        assert!(ms >= self.time_ms);
        if ms > self.time_ms {
            self.workspace.tick(((ms - self.time_ms) / 1000.0) as f32);
            self.time_ms = ms;
        }
    }

    fn frames_before(&mut self, ms: f64) {
        loop {
            let next = f64::from(self.frame) * 1000.0 / f64::from(self.hz);
            if next >= ms {
                break;
            }
            self.tick_to(next);
            self.frame += 1;
        }
    }

    fn input(&mut self, ms: f64, apply: impl FnOnce(&mut Workspace)) {
        self.frames_before(ms);
        // Input wins ties with a display opportunity. In event mode the old
        // target owns the entire interval ending at ms. Frame mode applies the
        // command after the preceding display and charges the whole next
        // interval to the new target, as in the original prototype.
        if std::env::var("LIL_REPLAY_MODE").as_deref() != Ok("frame") {
            self.tick_to(ms);
        }
        apply(&mut self.workspace);
    }
}

pub fn pane_width_at_100_ms(hz: u32, close_ms: f64) -> f32 {
    assert!((0.0..100.0).contains(&close_ms));
    let mut w = Workspace::default();
    w.set_bounds(
        Rect::new(80., 0., 920., 36.),
        Rect::new(4., 40., 992., 656.),
    );
    let incoming = w.split(Direction::Right);
    w.tick(0.);
    let mut r = Replay::new(hz, w);
    r.input(close_ms, |w| w.close_pane());
    r.frames_before(100.);
    r.tick_to(100.);
    r.workspace.frame().tabs[0]
        .content
        .as_ref()
        .unwrap()
        .panes
        .iter()
        .find(|p| p.id == incoming)
        .map_or(0., |p| p.rect.w)
}

pub fn next_tab(hz: u32, inputs_ms: &[u32], held: bool) -> usize {
    let mut w = Workspace::default();
    w.set_bounds(
        Rect::new(0., 0., 1050., 40.),
        Rect::new(0., 40., 1050., 740.),
    );
    for _ in 0..4 {
        w.new_tab();
    }
    w.tick(20.);
    w.go_to_tab(0);
    w.tick(20.);
    w.next_tab(true);
    w.tick(0.);
    let mut r = Replay::new(hz, w);
    assert!(inputs_ms.windows(2).all(|a| a[0] <= a[1]));
    for &time in inputs_ms {
        r.input(f64::from(time), |w| {
            if !held || w.shows_active_tab() {
                w.next_tab(true);
            }
        });
    }
    let w = r.workspace;
    w.tab_ids()
        .iter()
        .position(|id| *id == w.active_tab())
        .unwrap()
        + 1
}
```

</details>
