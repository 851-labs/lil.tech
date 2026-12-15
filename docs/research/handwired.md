[Engine notes](../README.md) / [Research](README.md)

# Handwired

Open [Mini OS](https://chenglou.me/handwired/os/) and maximize the Notes window. Restore the window while it’s still growing. Watch when the text wraps and when the window stops moving. The two happen at different times. [[1]](#ref-1)

**Handwired** is an experiment in writing programs as neural networks by hand. Cheng used it to build this little desktop. We looked at how it keeps a window moving when the time between frames changes. [[1]](#ref-1)

**On this page**

- [How do you write a button as a neural network?](#how-do-you-write-a-button-as-a-neural-network)
- [What happens between two frames?](#what-happens-between-two-frames)
- [Does the refresh rate change the result?](#does-the-refresh-rate-change-the-result)
- [Which details should we borrow?](#which-details-should-we-borrow)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## How do you write a button as a neural network?

Start with a toggle switch. If you press inside it, drag away and let go outside, nothing should happen. The switch needs to remember where the press started. The demo calls that bit of memory `armed`. [[2]](#ref-2)

| Input | What the switch remembers | What you see |
| --- | --- | --- |
| Press inside | Armed | The switch stays off. |
| Release outside | Disarmed | It stays off. |
| Press and release inside | Disarmed, now on | The thumb slides across. |

In Rust you could write the decision as a single condition. [[2]](#ref-2)

```rust
if armed && released_inside {
    on = !on;
}
```

Handwired turns that decision into arithmetic. Let `flip` be 1 when the click counts and 0 otherwise. The expression below picks the new value. Try substituting each value of `flip`. [[2]](#ref-2)

```text
next = (1 - flip) * on + flip * (1 - on)
```

The author writes the rules. A builder connects operations into a fixed network of sums, products and simple functions. The program reads an array of numbers, computes the next values and tells the browser where to draw the switch. No training is involved. [[1]](#ref-1) [[2]](#ref-2)

Mini OS uses the same approach for three windows, including which is in front and which receives a key. The browser still handles editing, selection and scrolling inside Notes. [[1]](#ref-1)

## What happens between two frames?

Suppose a pane starts opening at 0 ms. You close it at 65 ms. On a 60 Hz display, the previous frame was at 50 ms. How much of the next 16.67 ms should the pane spend opening?

| Time | What should happen |
| --- | --- |
| 50 to 65 ms | Continue opening for 15 ms. |
| 65 ms | Change the target. Keep the current position and speed. |
| 65 to 66.67 ms | Move toward the new target for the remaining 1.67 ms. The pane can still be getting wider as it slows down. |

The original prototype applied the close and then advanced the entire interval toward the new target. That made a click at 65 ms take effect at 50 ms. The earlier the previous frame was, the larger the error. [[8]](#ref-8)

Mini OS processes input at its recorded time. Its simulation advances in 4 ms steps, so the change takes effect within one step. It checks every 64 ms of simulated time whether the springs can stop. The screen can still refresh at 120 Hz. [[3]](#ref-3)

When it only needs a picture, Mini OS works on a temporary copy. It keeps changes made by input, scheduled checks and explicit jumps to the destination. Asking for one extra frame generally leaves the next interaction alone. [[4]](#ref-4)

## Does the refresh rate change the result?

**Our pane test.** We split a 992 × 656 pt workspace to the right, closed the new pane at 65 ms and measured its width at 100 ms. We used our Rust layout code with simulated frame times. Both columns use the same spring. [[8]](#ref-8)

| Display | Original prototype | Close at 65 ms |
| --- | --- | --- |
| 30 Hz | 153.32 pt | 260.91 pt |
| 60 Hz | 216.17 pt | 260.91 pt |
| 120 Hz | 242.50 pt | 260.91 pt |
| 240 Hz | 254.29 pt | 260.91 pt |

When we applied the close at 65 ms, the widths differed by less than 0.0001 pt. The [regression test](../experiments/behavior.md#close-a-pane-while-it-opens) now checks that the widths at six refresh rates differ by less than 0.01 pt. That leaves us free to tune the spring.

<details>
<summary>Repeat the pane test in Rust</summary>

From `Rust/`, run `tmp=$(mktemp -d)` and save the first block as `$tmp/replay.rs`. The second block reads the original prototype from commit `3ae1413b` in your local Git history, builds its two crates with Rust 1.98.1 and runs the comparison. No window is involved.

```rust
use lil_layout::{Direction, Rect, Workspace};
fn replay(hz: i32, split_at_event: bool, event_ms: f64) -> f32 {
    let mut w = Workspace::default();
    w.set_bounds(
        Rect::new(80., 0., 920., 36.),
        Rect::new(4., 40., 992., 656.),
    );
    let id = w.split(Direction::Right);
    w.tick(0.);
    let mut last = 0.;
    for frame in 1..=hz / 10 {
        let t = (1000 * frame) as f64 / hz as f64;
        if last < event_ms && event_ms <= t {
            if split_at_event {
                w.tick(((event_ms - last) / 1000.) as f32);
                last = event_ms;
            }
            w.close_pane();
        }
        w.tick(((t - last) / 1000.) as f32);
        last = t;
    }
    w.frame().tabs[0]
        .content
        .as_ref()
        .unwrap()
        .panes
        .iter()
        .find(|p| p.id == id)
        .map_or(0., |p| p.rect.w)
}
fn main() {
    for t in [32., 65., 70., 85.] {
        for hz in [30, 60, 120, 240] {
            println!(
                "close at {t} ms, inspect at 100 ms, {hz} Hz: close before full frame tick {:.7} pt, tick split at event {:.7} pt",
                replay(hz, false, t),
                replay(hz, true, t)
            );
        }
    }
}
```

```sh
git -C .. archive 3ae1413b2e129491a92365d48e39fba242702af0:Rust/crates lil-motion/src lil-layout/src | tar -xf - -C "$tmp"
rustc --edition=2024 --crate-type=rlib --crate-name lil_motion "$tmp/lil-motion/src/lib.rs" -o "$tmp/liblil_motion.rlib"
rustc --edition=2024 --crate-type=rlib --crate-name lil_layout "$tmp/lil-layout/src/lib.rs" --extern lil_motion="$tmp/liblil_motion.rlib" -o "$tmp/liblil_layout.rlib"
rustc --edition=2024 -L "$tmp" --extern lil_layout="$tmp/liblil_layout.rlib" "$tmp/replay.rs" -o "$tmp/check"
"$tmp/check"
```

</details>

**Mini OS.** In the earlier lab experiment, Handwired’s authors report 168 replay comparisons with identical stored state and output at matching times. We tested the current demo separately with six resizes and a half-second pause in drawing. [[4]](#ref-4) [[5]](#ref-5)

| When the program saves state | Different states out of 101 | Different window outputs out of 101 |
| --- | --- | --- |
| On input and scheduled checks | 0 | 0 |
| After every calculation | 51 | 23 |

Here a difference can be a single bit in a number. The counts tell us whether we can reproduce a run exactly. They don’t tell us how many changes you’d notice.

<details>
<summary>Repeat the window test and the upstream tests</summary>

Use Handwired at ade1a75 and Bun 1.4.5. In the repository root save the script below as `replay.ts` and run `bun replay.ts`. For each policy we compared 10, 30, 60 and 120 Hz against 240 Hz at intervals of 100 ms, plus a 60 Hz run with no draws between 100 and 600 ms. Four runs contributed 21 samples each and the paused run contributed 17.

```typescript
import { createWindowManagerMachine } from './src/handwiredos/window-manager.ts'
const events = [[13,360,640],[67,1400,900],[113,780,420],[204,1400,900],[285,375,680],[555,1344,755]] as const
const bits = (values: Float32Array) => Buffer.from(values.slice().buffer)
function replay(hz: number, writeBack: 'events and settle checks' | 'every evaluation', stall = false) {
  const wm = createWindowManagerMachine({writeBack})
  let width = 1400, height = 900, next = 0
  const samples = new Map<number,{state:Buffer, geometry: Buffer}>()
  for(let i=0;i<=hz*2;i++){
    let time=i*1000/hz
    if (stall && time>100 && time<600) continue
    while(next<events.length && events[next]![0] <= time) {
      const [t,w,h]=events[next++]!; width=w; height=h; wm.resize(width,height,t)
    }
    const frame=wm.step(width,height,time)
    if (time%100===0) samples.set(time,{state:bits(wm.source), geometry:bits(Float32Array.from(wm.output.windows.map(wire=>frame[wire]!)))})
  }
  return samples
}
for(const policy of ['events and settle checks','every evaluation'] as const) {
  const baseline=replay(240,policy)
  for(const [hz,stall] of [[10,false],[30,false],[60,false],[120,false],[60,true]] as const) {
    let state=0, geometry=0
    const samples=replay(hz,policy,stall)
    for(const [time, sample] of samples){
      if (!baseline.get(time)!.state.equals(sample.state)) state++
      if (!baseline.get(time)!.geometry.equals(sample.geometry)) geometry++
    }
    console.log(policy, {hz,stall,shared:samples.size,stateDiff:state,geometryDiff:geometry})
  }
}
for(const t of [60,64]) {
  const machine=createWindowManagerMachine()
  machine.step(360,640,0)
  machine.step(360,640,t)
  machine.step(360,640,1204)
  console.log([0,t,1204],machine.evaluations.map(e=>e.kind+'@'+e.timeMs).join(' '))
}
```

We also ran the following selection of the project’s own tests. All 201 passed across 16 files.

```sh
bun test --timeout 30000 ./tests/handwiredos ./tests/runtime/spring-matrix.test.ts ./lab/ui-exploration/event-time ./lab/ui-exploration/guide/examples/springs ./lab/ui-exploration/guide/examples/patterns/fewer-dependencies
```

</details>

**What happens after a long pause?** Mini OS allows 300 spring steps per frame. With draws at 0, 60 and 1,204 ms, it ran out of steps and jumped to the target. Moving the second draw to 64 ms saved a scheduled check. The motion then settled by 640 ms of simulated time. Both runs drew the same final result. Only the path through the code changed. [[3]](#ref-3)

## Which details should we borrow?

**Wrapping text.** When a window maximizes, Mini OS lays out the text at its final width right away. It animates the outer rectangle and clips the text to the part you can see. A paragraph wraps once. When you drag a divider, the destination keeps changing, so it’s worth trying [Pretext’s approach](pretext.md) to repeated wrapping. [[7]](#ref-7)

**Clicking a moving target.** In one experiment, three clicks at the same spot dismissed three notifications when the code checked their final positions. Checking the moving positions dismissed only one. The trade-off is that a deliberate click can dismiss the wrong visible item. I’d use the visible position when you pick up a tab. [[6]](#ref-6)

**Combining input.** While everything is still, Mini OS can keep just the last mouse move. During a drag it processes each move. Monitor also keeps just the last navigation key at a given timestamp. For our tabs I’d keep every distinct key press in order, even if two arrive with the same timestamp. [[6]](#ref-6)

## Pros and cons

- The timing rule fits our existing Rust springs. We can change when we advance them and keep the math we have. [[8]](#ref-8)
- The fixed network works for three known windows. Both sides of a choice can cost work, and the experimental layout tree fixes its children ahead of time. Our users can split a pane at any moment. I’d keep our dynamic tree. [[9]](#ref-9)
- The research code also tries predicting future frames. If you grab a moving window while the app is busy, those predictions can become stale. The authors couldn’t verify continuous playback during the browser stall they tested. I’d leave prediction for later. [[7]](#ref-7)

## References

<a name="ref-1"></a>**[1] Cheng Lou.** [Handwired](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/README.md#L1-L40) · [Mini OS demo](https://chenglou.me/handwired/os/) · [Window manager and native controls](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/handwiredos/README.md#L3-L31). Source revision ade1a75, November 17, 2026.

<a name="ref-2"></a>**[2] Handwired contributors.** [Toggle tutorial](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/docs/tutorial.md) · [Switch logic](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/template/toggle.ts#L40-L89) · [Reference implementation](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/template/toggle-reference.ts) · [Arithmetic and compilation](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/docs/execution-model.md#L3-L51)

<a name="ref-3"></a>**[3] Handwired contributors.** [Clock defaults](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/runtime/host-timing.ts#L17-L43) · [Combining spring steps](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/runtime/host-timing.ts#L151-L221) · [Ordering and time limits](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/runtime/host-timing.ts#L272-L313) · [Equal timestamps](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/runtime/host-timing.ts#L392-L403)

<a name="ref-4"></a>**[4] Handwired contributors.** [Window manager defaults](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/handwiredos/window-manager.ts#L1459-L1467) · [Temporary frame data](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/handwiredos/window-manager.ts#L1598-L1628) · [Spring timing experiments](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/lab/ui-exploration/guide/sections/springs.md#L284-L317)

<a name="ref-5"></a>**[5] Handwired contributors.** [Event time and 168 comparisons](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/lab/ui-exploration/event-time/README.md#L63-L87) · [What reached the demo](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/lab/ui-exploration/event-time/README.md#L3-L13) · [Test cases](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/lab/ui-exploration/guide/README.md#L193-L213). The separate six-resize test on this page uses the public window manager in [4].

<a name="ref-6"></a>**[6] Handwired contributors.** [Which mouse moves can be skipped](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/handwiredos/window-manager.ts#L1581-L1596) · [Keys in Monitor](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/handwiredos/window-manager.ts#L1756-L1764) · [The toast experiment](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/lab/ui-exploration/guide/patterns/hit-test-destinations.md#L22-L26)

<a name="ref-7"></a>**[7] Handwired contributors.** [Animated bounds, clipping and focus](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/src/handwiredos/window-manager.ts#L2218-L2254) · [Costs of predicting future frames](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/lab/ui-exploration/event-time/README.md#L242-L253) · [Browser verification limits](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/lab/ui-exploration/event-time/README.md#L300-L311)

<a name="ref-8"></a>**[8] 851 Labs.** [Applying commands](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L146-L166) · [Frame timing](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L318-L336) · [Workspace updates](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L611-L627) · [Spring solver](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-motion/src/lib.rs#L120-L174). lil.tech revision 3ae1413. The replay code above uses these Rust sources.

<a name="ref-9"></a>**[9] Handwired contributors.** [Constraints on layout trees](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/lab/ui-exploration/layout-tree/README.md#L237-L242) · [Why unused branches still cost work](https://github.com/chenglou/handwired/blob/ade1a75a6adcb6b4d89cb5642280239775eab01f/lab/ui-exploration/guide/sections/model.md#L13-L17)
