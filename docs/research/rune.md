[Engine notes](../README.md) / [Research](README.md)

# Rune

Rune is a Rust UI framework for desktop, mobile and the web. You can describe a sidebar as either open or closed. Rune remembers how wide it is right now and how quickly it’s moving, so your view doesn’t have to calculate a new width on every frame. [[1]](#ref-1) [[2]](#ref-2)

Rune’s design notes credit SwiftUI for how it groups changes into a transaction, Core Animation for separating the current and target values, and Motion for handling elements as they disappear. The authors also mention Compose, Flutter, Rive and GPUI. [[1]](#ref-1)

**On this page**

- [How a view works](#how-a-view-works)
- [Interrupting an animation](#interrupting-an-animation)
- [When a click happens between frames](#when-a-click-happens-between-frames)
- [Swapping two panes while they’re moving](#swapping-two-panes-while-theyre-moving)
- [What runs on the UI thread](#what-runs-on-the-ui-thread)
- [Code size and dependencies](#code-size-and-dependencies)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## How a view works

The view is declarative. In this example, a click handler changes `state.open`. The view describes the width for each state, and the key tells Rune which sidebar this is across updates. [[2]](#ref-2)

```rust
el().key("sidebar")
    .w(if state.open { 240.0 } else { 0.0 })
    .motion(motion::SNAPPY)
```

When the state changes, Rune runs the view and uses Taffy to calculate the layout. It matches the results to the elements it already knows. Rune calls this a **commit**. While the sidebar animates, Rune can update its width, adjust the area you can click and draw the next frame without running the view again. [[2]](#ref-2)

## Interrupting an animation

I used Rune’s `SNAPPY` spring to open the sidebar from 0 to 240 points. After 100 ms I changed its target back to zero. Here’s what Rune reported. [[3]](#ref-3) [[4]](#ref-4)

| Time | Width and velocity |
| --- | --- |
| 100 ms, before closing | 171.70 pt, moving right at 1,228 pt/s |
| 100 ms, after closing | 171.70 pt, moving right at 1,228 pt/s |
| 108.33 ms | 176.72 pt, moving right at 54 pt/s |
| 116.67 ms | 173.71 pt, moving left at 720 pt/s |

The sidebar grew another five points before it started closing. That’s because its edge was still moving to the right when I clicked. Changing the target preserved that velocity. I got the same values at 100 ms whether I updated the spring at 60 Hz, at 120 Hz or in one step.

The key also matters if you undo a close. In Rune’s `blur_replace` transition, the panel was still about 26% opaque 100 ms after it left the layout. Restoring it with the same ID resumed the animation from that opacity. A new ID created a second panel while the first was still fading out. [[5]](#ref-5)

<details>
<summary>Rust examples for reversing a spring and undoing a close</summary>

I ran the 177 integration tests in `rune-motion` at `0ab819a`. All passed. Compile `crates/rune-motion/src/lib.rs` as `rune_motion` for the two examples below. They run the scene with a clock we control. [[3]](#ref-3) [[5]](#ref-5)

```rust
use rune_motion::{Mount, NodeId, NodeSpec, Rect, Scene, Transition, motion, prop};
fn run(hz: i32) {
    let mut s = Scene::new();
    let sidebar = NodeId(1);
    let rect = |w| Rect::new(0., 0., w, 320.);
    s.insert(sidebar, NodeSpec::new(rect(0.)), Mount::Initial);
    s.frame_at(0.);
    s.set_frame(sidebar, rect(240.), motion::SNAPPY);
    for i in 1..(hz / 10) {
        s.frame_at(i as f64 / hz as f64);
    }
    s.frame_at(0.100);
    let read = |s: &Scene| {
        (
            s.presented(sidebar).unwrap().rect.w,
            s.store().velocity(sidebar, prop::FRAME).unwrap().w,
        )
    };
    let before = read(&s);
    s.set_frame(sidebar, rect(0.), motion::SNAPPY);
    s.frame_at(0.100);
    let after = read(&s);
    println!("hz={} before={:?} after={:?}", hz, before, after);
    assert_eq!(before.0, after.0);
    assert!((before.1 - after.1).abs() < 1e-3);
    for t in [
        0.10833333333333334,
        0.11666666666666667,
        0.150,
        0.200,
        0.250,
    ] {
        s.frame_at(t);
        println!("at={:.4} width and velocity={:?}", t, read(&s));
    }
    s.frame_at(2.);
    assert_eq!(s.presented(sidebar).unwrap().rect.w, 0.);
}
fn close_reopen(same: bool) {
    let mut s = Scene::new();
    let key = NodeId(1);
    let key2 = if same { key } else { NodeId(2) };
    let spec = NodeSpec::new(Rect::new(0., 0., 240., 320.)).transition(Transition::blur_replace());
    s.insert(key, spec, Mount::Initial);
    s.frame_at(0.);
    s.remove(key);
    s.frame_at(0.100);
    let before = s.presented(key).unwrap();
    s.insert(key2, spec, Mount::Animated);
    s.frame_at(0.100);
    let old = s.presented(key).unwrap();
    let new = s.presented(key2).unwrap();
    println!(
        "reuse={same} before={:?} opacity={:.5} blur={:.5} in_flow={} old={:?} opacity={:.5} new={:?} opacity={:.5} blur={:.5} in_flow={} exiting={:?}",
        before.phase,
        before.opacity,
        before.blur,
        before.in_flow,
        old.phase,
        old.opacity,
        new.phase,
        new.opacity,
        new.blur,
        new.in_flow,
        s.exiting()
    );
    if same {
        assert!((before.opacity - new.opacity).abs() < 1e-4);
        assert!(s.exiting().is_empty());
    } else {
        assert_eq!(s.exiting(), &[key]);
    }
    for t in [
        0.10833333333333334,
        0.11666666666666667,
        0.150,
        0.200,
        0.250,
        1.500,
    ] {
        s.frame_at(t);
        println!(
            "at={:.4} old={:?} new={:?}",
            t,
            s.presented(key).map(|x| x.opacity),
            s.presented(key2).map(|x| x.opacity)
        );
    }
    assert_eq!(s.presented(key2).unwrap().opacity, 1.);
}
fn main() {
    for hz in [60, 120, 0] {
        run(hz);
    }
    close_reopen(true);
    close_reopen(false);
}
```

</details>

## When a click happens between frames

Suppose a sidebar is opening. The last frame was at 100 ms, and the next one is at 150 ms. If you click Close at 149 ms, the sidebar spent 49 ms opening and only 1 ms closing.

Rune allows a new change up to 8.33 ms of the elapsed time. In this example it advances the old animation by 41.67 ms and the new one by 8.33 ms. Our prototype applies the command first, then advances the spring by up to 50 ms. [[6]](#ref-6) [[7]](#ref-7)

I used the same `lil-motion` spring for both calculations so we could compare the timing rules in isolation. [[7]](#ref-7) [[6]](#ref-6)

| When the target changes | Width at 150 ms |
| --- | --- |
| 100 ms, as in our prototype during motion | 127.75 pt |
| 101 ms | 129.91 pt |
| 141.67 ms, using Rune’s rule | 209.03 pt |
| 149 ms, when the click happened | 213.53 pt |

The difference between the first and last rows comes entirely from when we applied the click. If the OS gives us an event timestamp, we can use it to decide how long each animation ran.

<details>
<summary>Rust example for the timing comparison</summary>

```rust
use lil_motion::{Spring, SpringParams};
fn main() {
    let p = SpringParams::new(0.25, 0.);
    for ms in [0., 1., 25., 41.66667, 49., 50.] {
        let mut s = Spring::from_to(0., 240.);
        s.step(0.1, p, 1e-5);
        s.step(ms / 1000., p, 1e-5);
        s.set_target(0.);
        s.step((50. - ms) / 1000., p, 1e-5);
        println!(
            "close at +{ms} ms width @150ms = {:.4}, velocity = {:.3}",
            s.value(),
            s.velocity()
        );
    }
}
```

</details>

## Swapping two panes while they’re moving

To check what happens to a moving edge, I split a 1,000 × 600 point workspace and swapped the new pane from right to left 100 ms later. Here’s what the original prototype did. [[8]](#ref-8)

| New pane | Before the swap | After the swap |
| --- | --- | --- |
| Position | 682.96 pt | 682.96 pt |
| Velocity | −2,540 pt/s | −7 pt/s |
| Rate of change of pane width | +2,541 pt/s | −2,534 pt/s |

The position stayed the same, but the left edge almost stopped. The pane moves relative to a slot in the layout, and that slot can also move. We kept the speed of the pane relative to its old slot. Rune accounts for both speeds when it changes coordinate systems. For a slot that only moves horizontally, the calculation looks like this. [[8]](#ref-8) [[9]](#ref-9)

```rust
offset = old_screen_x - new_slot_x;
offset_velocity = old_screen_velocity - new_slot_velocity;
```

When the width changes too, the edges can move at different speeds. Rune can choose a single direction for both edges so the pane doesn’t stretch unintentionally. [[9]](#ref-9)

The [current swap code](../../Rust/multiplexer/lil-layout/src/tree.rs) calculates the velocity of both slots, including any split above them that’s still resizing. Repeating the same measurement, the left edge went from −2,540 to −2,543 pt/s. The width grew at 2,541 pt/s before the swap and 2,537 pt/s after it. Those small differences include acceleration over the sampling interval. The [regression test](../../Rust/multiplexer/lil-layout/src/workspace.rs) measures all four edges of both panes.

<details>
<summary>Rust example for the pane swap</summary>

I measured the change in position over 0.1 ms on either side of the swap. The example also includes an 8.33 ms interval, roughly one frame at 120 Hz. [[8]](#ref-8)

```rust
use lil_layout::{Direction, Rect, Workspace};
fn main() {
    for ms in [0.1_f32, 0.25, 0.5, 1., 2., 8.333333] {
        let dt = ms * 0.001;
        let mut w = Workspace::default();
        w.set_bounds(
            Rect::new(0., 0., 1000., 50.),
            Rect::new(0., 50., 1000., 600.),
        );
        let id = w.split(Direction::Right);
        let read = |w: &Workspace| {
            w.frame().tabs[0]
                .content
                .as_ref()
                .unwrap()
                .panes
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .rect
        };
        w.tick(0.100 - dt);
        let t0 = read(&w);
        w.tick(dt);
        let t1 = read(&w);
        w.swap(Direction::Left);
        let t2 = read(&w);
        w.tick(dt);
        let t3 = read(&w);
        println!(
            "Δ={ms}ms x={:.5}→{:.5}→{:.5}→{:.5}   v≈ {:.1}→{:.1}pt/s  w={:.5}→{:.5}→{:.5}→{:.5}  wv≈ {:.1}→{:.1}pt/s",
            t0.x,
            t1.x,
            t2.x,
            t3.x,
            (t1.x - t0.x) / dt,
            (t3.x - t2.x) / dt,
            t0.w,
            t1.w,
            t2.w,
            t3.w,
            (t1.w - t0.w) / dt,
            (t3.w - t2.w) / dt
        );
    }
}
```

</details>

## What runs on the UI thread

Rune normally handles input, layout, animation and painting on the UI thread. A slow event handler can delay the next frame even if the view never runs again. Some layers can animate on another thread. Complex clipping, background blur and active text input can limit when Rune uses that option. [[10]](#ref-10) [[11]](#ref-11)

Rune also lets you update certain values directly. For example, a `Live` translation can move a tab without running the view. Changing its label or reordering it may require a new commit. In debug builds Rune sometimes rebuilds the view to check that the two approaches agree. [[12]](#ref-12)

The display also has to request frames often enough. In one OpenCode scrolling report, 779 of 800 frames took less than 8.33 ms of CPU time, but the app drew about 46 frames per second on a 120 Hz Mac. The fix checks how often macOS calls back and can restart the display link if the callbacks slow down. [[13]](#ref-13)

## Code size and dependencies

Rune includes controls, text editing, media, accessibility and native overlays. A native overlay could be a macOS panel that floats above another app while that app keeps keyboard focus. [[14]](#ref-14)

I counted 2,801,609 lines of Rust in `crates/*/src` across 38 crates, including comments and blank lines. Files and folders named for tests account for 1,191,299 lines, before counting inline tests. The animation crate on its own has 19,115 lines and no external dependencies by default. [[14]](#ref-14) [[3]](#ref-3)

Rune maintains local changes to these five dependencies. Its full dependency list is longer. [[14]](#ref-14)

| Crate | What it handles |
| --- | --- |
| `winit` | Native windows and input events |
| `sctk-adwaita` | Window borders and title bars on Wayland |
| `parley_engine` | Text layout and shaping |
| `wgpu-hal` | Low-level access to GPU APIs |
| `naga` | Reading, validating and translating shaders |

## Pros and cons

- Rune can animate a view between state changes. You can interrupt an animation or undo a close and preserve the element’s current appearance. [[2]](#ref-2) [[5]](#ref-5)
- The engine has to keep track of which elements still exist, which ones are fading out and where each one accepts input. Changing an ID at the wrong time can leave two copies on screen. [[5]](#ref-5) [[10]](#ref-10)

Rune’s replay tests record a sequence of events and run it again with a clock the test controls. We could use that approach to repeat the same pane swap at different refresh rates and check both position and speed. We’d still need a real display to measure when a frame becomes visible. [[14]](#ref-14) [[13]](#ref-13)

## References

<a name="ref-1"></a>**[1] Anomaly.** [Rune](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/README.md) · [Design goals](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/PLAN.md#L37-L52) · [Animation influences](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/research/06-reactivity-animation.md#L871-L885). Source snapshot 0ab819a throughout.

<a name="ref-2"></a>**[2] Anomaly.** [The view API](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/README.md#L96-L117) · [Applying a measurement](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/src/runtime/commit/apply.rs#L19-L26) · [Runtime phases](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/ARCHITECTURE.md#L83-L91) · [Rendering](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/ARCHITECTURE.md#L134-L151)

<a name="ref-3"></a>**[3] Anomaly.** [Standalone integration tests](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/tests/integration/main.rs) · [Motion crate dependencies](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/Cargo.toml#L10-L15). We ran the tests and isolated the scene with a controlled clock.

<a name="ref-4"></a>**[4] Anomaly.** [SNAP and the SNAPPY alias](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/src/tokens.rs#L11-L41) · [Moving frame edges](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/src/scene/layout.rs#L26-L43) · [Property velocity](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/src/store/typed.rs#L176-L188)

<a name="ref-5"></a>**[5] Anomaly.** [Exit tests](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/tests/integration/scene.rs#L121-L151) · [Inert subtrees](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/src/runtime/tests/springs.rs#L281-L299) · [Re-entry](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/src/scene/presence.rs#L220-L241) · [Exit generations](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/src/scene.rs#L41-L47)

<a name="ref-6"></a>**[6] Anomaly.** [Host clock split](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/src/frame/clock.rs#L22-L61) · [Applying time before a commit](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/src/runtime/frame/step.rs#L108-L119)

<a name="ref-7"></a>**[7] 851 Labs.** [Commands](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L146-L163) · [Frame step](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L318-L335) · [Closed-form spring](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-motion/src/lib.rs#L120-L140). lil.tech 3ae1413. Used in the timing experiment.

<a name="ref-8"></a>**[8] 851 Labs.** [Splitting available space](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/tree.rs#L162-L176) · [Swapping pane identities](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/tree.rs#L453-L465) · [Offset correction](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L631-L660) · [Continuity test](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L1343-L1354). lil.tech 3ae1413. Used in the swap replay.

<a name="ref-9"></a>**[9] Anomaly.** [Position and its derivative](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/src/scene/layout.rs#L5-L29) · [Changing coordinate systems](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/src/scene/layout.rs#L94-L117) · [Projecting edge speeds](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/src/scene/travel.rs#L205-L219) · [Best fit](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-motion/src/scene/travel.rs#L302-L308)

<a name="ref-10"></a>**[10] Anomaly.** [UI thread model](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/ARCHITECTURE.md#L69-L79) · [Retained layers](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/src/present/mod.rs#L147-L164) · [Hit-test regression](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/src/present/blocker_regression_tests.rs#L384-L451)

<a name="ref-11"></a>**[11] Independent review.** [Rune Architecture Review](https://entrpi.github.io/misc/rune-review/). Read alongside the implementation at 0ab819a.

<a name="ref-12"></a>**[12] Anomaly.** [Live-only updates](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/src/el/tx.rs#L494-L505) · [Checking for stale labels](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/src/runtime/live_only_tests.rs#L94-L115) · [Rewrapping text](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-text/src/rewrap_tests.rs#L80-L132) · [Latest results](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune-core/src/latest.rs#L16-L34)

<a name="ref-13"></a>**[13] OpenCode and Rune contributors.** [120 Hz scrolling report, issue 4080](https://github.com/anomalyco/opencode-rune/issues/4080) · [Hona’s display-link fix, PR 6852](https://github.com/anomalyco/rune/pull/6852) · [Recovery policy](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/src/platform/promotion.rs#L507-L530)

<a name="ref-14"></a>**[14] Anomaly.** [Workspace manifest](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/Cargo.toml#L1-L42) · [Native hosts](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/ARCHITECTURE.md#L121-L130) · [Local dependency patches](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/Cargo.toml#L143-L182) · [Headless replay](https://github.com/anomalyco/rune/blob/0ab819ab218b3a55c9f56612a23c5052271ea48a/crates/rune/README.md#L389-L407)
