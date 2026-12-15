[Engine notes](../README.md) / [Research](README.md)

# GPUI

GPUI is the Rust framework behind Zed. You describe the UI in Rust, and GPUI draws it using Metal on macOS. Our prototype uses the version that shipped with Zed 1.30.2. GPUI has since moved to its own repository. [[1]](#ref-1)

**On this page**

- [State and input](#state-and-input)
- [How GPUI draws a frame](#how-gpui-draws-a-frame)
- [Animating the width of a sidebar](#animating-the-width-of-a-sidebar)
- [Estimating the speed of a tab when you let go](#estimating-the-speed-of-a-tab-when-you-let-go)
- [What GPUI caches](#what-gpui-caches)
- [Frame timing on macOS](#frame-timing-on-macos)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## State and input

Say you have a sidebar that opens when you click a button. The view is a Rust struct with an `open` field. The click handler can be as simple as this. [[2]](#ref-2)

```rust
self.open = !self.open;
cx.notify();
```

The first line changes the state. The second tells GPUI which object changed. When GPUI calls `render()` again, the view reads the new value of `open` and returns a new set of elements. The same Rust struct can stick around for the lifetime of the window. [[2]](#ref-2)

To work out what you clicked, GPUI checks the clickable regions from the last frame, starting with the one in front. Our app remembers the tab you pressed by its `TabId`. Its index in the list changes when you drag it past a neighbor, but its ID stays the same. [[3]](#ref-3) [[4]](#ref-4)

## How GPUI draws a frame

| Step | What GPUI does |
| --- | --- |
| Render | Calls the view to get a tree of elements. |
| Layout | Uses Taffy to calculate each element’s size and position. |
| Prepaint | Records which parts of the elements are visible and where they can receive clicks. |
| Paint | Records drawing commands and event handlers. |
| Draw and present | Groups compatible commands and asks Metal to draw the frame on macOS. |

When a tab moves, its visible rectangle and the area you can click have to move together. GPUI already knows the tab’s position by the prepaint step, so it can use that information for both. [[5]](#ref-5) [[4]](#ref-4)

Drawing order matters too. When two tabs sit side by side, GPUI can draw both backgrounds together, then both titles. When you drag one tab over another, that order could put the lower tab’s title on top. GPUI checks which elements overlap before grouping the commands. [[6]](#ref-6)

## Animating the width of a sidebar

The sidebar can stay in the view while its width changes. We give the spring an ID so GPUI can find it again the next time the view runs. [[7]](#ref-7)

```rust
let target = px(if self.open { 240.0 } else { 0.0 });
let spring = SpringConfig::new(300.0, 30.0, 1.0);

div().with_spring(
    "sidebar",
    SpringAnimation::new(spring).to(target),
    |panel, width| panel.w(width),
)
```

If you click again while the sidebar is opening, the same spring starts moving toward zero with its current position and velocity. Each change in width also changes how much room the editor has, so it may need to wrap its text again. [[7]](#ref-7)

Rotating a loading icon is simpler. Its size and clickable area stay fixed, so GPUI can rotate the image without asking the view to lay out the other elements again. [[8]](#ref-8)

<details>
<summary>Zed’s loading icon benchmark</summary>

In Zed’s offscreen Metal test with five rotating icons and 60 rows of text, the main thread went from about 7.34 million instructions per frame to about 100,000. This measures CPU instructions for that example. It doesn’t measure the time a frame takes to reach the display. [[8]](#ref-8)

</details>

Our prototype calculates pane positions in `lil-layout` and gives GPUI the rectangles. The app limits each update to 50 ms. After a 100 ms pause, the animation advances by 50 ms even though the spring can handle a longer interval. [[9]](#ref-9)

## Estimating the speed of a tab when you let go

I replayed the same drag twice in `lil-layout`. I moved the tab 24 points to the right at 90 ms and let go at 95 ms. The only difference was how often the model updated. [[10]](#ref-10)

| Update rate | Position at release | Position at 100 ms | Distance since release |
| --- | --- | --- | --- |
| 60 Hz | 278 pt | 277.43 pt | 0.57 pt left |
| 120 Hz | 278 pt | 280.65 pt | 2.65 pt right |

At 120 Hz, the app updated at 91.67 ms, between the move and the release. At 60 Hz, both events happened between updates. The app still thought the tab’s speed was zero, so the spring immediately started pulling it back. This happened in our layout code before GPUI drew anything. [[10]](#ref-10)

The [session](../experiments/behavior.md#drag-a-tab-or-a-divider) now estimates velocity using the time of each mouse callback. AppKit provides event timestamps. The GPUI version we tested left them out. Newer GPUI code shows how to preserve timestamps when several touch events arrive together. [[11]](#ref-11)

<details>
<summary>Rust example for the two update rates</summary>

Link this example against `lil-layout` at `3ae1413`. It calls `grab_tab` directly, so it skips the four-point threshold for starting a drag. [[3]](#ref-3) [[10]](#ref-10)

```rust
use lil_layout::{Rect, TabId, Workspace};
fn x(w: &Workspace) -> f32 {
    w.frame()
        .tabs
        .into_iter()
        .find(|t| t.id == TabId(2))
        .unwrap()
        .pill
        .x
}
fn run(fps: u32) -> f32 {
    let mut w = Workspace::default();
    w.set_bounds(
        Rect::new(80., 0., 920., 36.),
        Rect::new(4., 40., 992., 656.),
    );
    w.new_tab();
    w.new_tab();
    w.activate_tab(TabId(2));
    for _ in 0..360 {
        w.tick(1. / 120.);
    }
    let start = x(&w) + 20.;
    w.grab_tab(TabId(2), start);
    let mut moved = false;
    let mut released = false;
    let mut left_at_release = 0.;
    for frame in 1..=fps / 10 {
        // Script elapsed time in milliseconds. Events occur before the first tick at or after each time.
        if !moved && frame * 1000 >= 90 * fps {
            w.drag_tab(start + 24.);
            moved = true;
        }
        if !released && frame * 1000 >= 95 * fps {
            left_at_release = x(&w);
            w.release_tab();
            assert_eq!(left_at_release, x(&w));
            released = true;
        }
        w.tick(1. / fps as f32);
    }
    let xfinal = x(&w);
    println!(
        "{fps:>3} Hz   release x={left_at_release:.4}   x at 100ms={xfinal:.4}   delta={:+.4}",
        xfinal - left_at_release
    );
    xfinal - left_at_release
}
fn main() {
    assert!(run(60) < 0.);
    assert!(run(120) > 0.);
}
```

</details>

## What GPUI caches

Reusing a view also means restoring its mouse handlers, keyboard focus, text input and the list of objects it read. A bug in Zed once left the cache pointing at a missing text input handler. The editor looked fine until someone typed. [[12]](#ref-12) [[13]](#ref-13)

Text layout has a smaller example. Ask for the same string twice at the same width, first with no line limit and then with a one-line limit. Our version of GPUI leaves the limit out of the cache key. A later fix added it so the two requests can return different layouts. [[14]](#ref-14)

## Frame timing on macOS

In one M5 Mac report, GPUI took about 3 ms to prepare a scene and around 33 ms to draw and present it. Much of that time went into waiting for Metal to provide a surface to draw into. Switching to `CAMetalDisplayLink` brought the example from 30 to 60 fps on that display. [[15]](#ref-15)

GPUI can also present the same scene several times without calling `render()` again. To check how much work an idle window does, we need to count how often the display callback fires, how often the view runs and how often the app presents a frame. [[16]](#ref-16)

## Pros and cons

- State lives in ordinary Rust objects. The view can describe how the interface should look each time that state changes. [[2]](#ref-2)
- Animations like a rotating icon can skip layout when the rest of the interface stays put. [[8]](#ref-8)
- Caching a view gets complicated once it contains editable text and keyboard shortcuts. [[12]](#ref-12) [[13]](#ref-13)
- GPUI depends on Taffy for layout, bindings to Apple APIs and several text and graphics libraries. Our copy contains 162,320 lines of Rust across GPUI’s source directories, including comments, tests and blank lines. The core accounts for 95,361. [[17]](#ref-17)

We can keep our existing pane tree and springs when we replace GPUI. I’d start by giving input and drawing the same list of rectangles and keeping the timestamp on every mouse event.

## References

<a name="ref-1"></a>**[1] 851 Labs and Zed Industries.** [The prototype’s Zed v1.30.2 pin](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/Cargo.toml#L15-L23) · [GPUI moves to a standalone repository](https://zed.dev/blog/gpui-own-repository) · [Standalone source at b0c463b](https://github.com/zed-industries/gpui/blob/b0c463b31c2548c3387f92b499a9b180a73968be/README.md#L9-L34)

<a name="ref-2"></a>**[2] Zed Industries.** [Views and elements](https://gpui.rs/docs/concepts/views-elements/) · [App notifications](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/app.rs#L3273-L3308) · [Window invalidation](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L171-L195). Zed 610ea4b.

<a name="ref-3"></a>**[3] 851 Labs.** [Tab press, drag threshold and listeners](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L237-L316) · [Tab ordering](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L529-L532) · [Drag ownership and swaps](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L954-L1033). lil.tech 3ae1413.

<a name="ref-4"></a>**[4] Zed Industries.** [Hit testing](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L1178-L1200) · [Event dispatch](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L6403-L6437) · [Element state keys](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L4732-L4753). Zed 610ea4b.

<a name="ref-5"></a>**[5] Zed Industries.** [Element phases](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/element.rs#L49-L104) · [Scene batches](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/scene.rs#L247-L273) · [Drawing in Metal](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_apple/src/metal_renderer.rs#L737-L830). Zed 610ea4b.

<a name="ref-6"></a>**[6] Zed Industries.** [Bounds tree](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/bounds_tree.rs#L123-L141) · [Draw order](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/scene.rs#L375-L389) · [Opaque quads and depth](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_apple/src/metal_renderer.rs#L780-L830). Zed 610ea4b.

<a name="ref-7"></a>**[7] Zed Industries.** [Starting a spring](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/elements/animation.rs#L119-L155) · [Advancing and retargeting it](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/elements/animation.rs#L254-L336) · [Requesting a frame](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L3031-L3055). Zed 610ea4b.

<a name="ref-8"></a>**[8] Zed Industries.** [Timed SVG transforms and their limits](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/elements/svg.rs#L74-L86) · [Render-count test](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/elements/svg.rs#L634-L661) · [Spinner benchmark, PR 66896](https://github.com/zed-industries/zed/pull/66896)

<a name="ref-9"></a>**[9] 851 Labs.** [The frame time cap](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L27-L36) · [Advancing the workspace](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L318-L337) · [Turning rectangles into elements](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L493-L532). lil.tech 3ae1413.

<a name="ref-10"></a>**[10] 851 Labs.** [Estimating drag speed](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L1035-L1064) · [Releasing a tab](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L991-L1007) · [Existing release test](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L1756-L1781). lil.tech 3ae1413. Basis for our model replay.

<a name="ref-11"></a>**[11] Apple and Zed Industries.** [NSEvent.timestamp](https://developer.apple.com/documentation/appkit/nsevent/timestamp) · [MouseMoveEvent at 610ea4b](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/interactive.rs#L492-L503) · [GPUI touch velocity, PR 366](https://github.com/zed-industries/gpui/pull/366) · [Regression test at b0c463b](https://github.com/zed-industries/gpui/blob/b0c463b31c2548c3387f92b499a9b180a73968be/crates/gpui/src/gestures.rs#L2126-L2157)

<a name="ref-12"></a>**[12] Zed Industries.** [View cache conditions](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/view.rs#L535-L574) · [Prepaint reuse](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L4369-L4398) · [Paint reuse](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L4444-L4479). Zed 610ea4b.

<a name="ref-13"></a>**[13] Zed issue tracker.** [Cached input crash, issue 50456](https://github.com/zed-industries/zed/issues/50456) · [Handler slot preservation at 610ea4b](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L3837-L3852)

<a name="ref-14"></a>**[14] Zed Industries.** [Wrapping and cache key at 610ea4b](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/text_system/line_layout.rs#L790-L806) · [Line-clamp fix, PR 67223](https://github.com/zed-industries/zed/pull/67223) · [Regression test at b0c463b](https://github.com/zed-industries/gpui/blob/b0c463b31c2548c3387f92b499a9b180a73968be/crates/gpui/src/text_system/line_layout.rs#L1421-L1435) · [Cached vs uncached layout test](https://github.com/zed-industries/gpui/blob/b0c463b31c2548c3387f92b499a9b180a73968be/crates/gpui/src/taffy.rs#L1161-L1218)

<a name="ref-15"></a>**[15] GPUI and Oxikube contributors.** [Frame pacing on macOS, Zed PR 65472](https://github.com/zed-industries/zed/pull/65472) · [Independent resize traces, Oxikube issue 601](https://github.com/karan-vk/Oxikube/issues/601)

<a name="ref-16"></a>**[16] Zed Industries.** [Presentation decisions](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L2057-L2098) · [Input bursts](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L1402-L1428) · [Presentation after input](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/src/window.rs#L1964-L1975) · [Pausing the display link](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_macos/src/display_link.rs#L299-L355). Zed 610ea4b.

<a name="ref-17"></a>**[17] Zed Industries.** [Taffy](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui/Cargo.toml#L108-L115) · [macOS backend](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_macos/Cargo.toml#L36-L52) · [Apple graphics and text dependencies](https://github.com/zed-industries/zed/blob/610ea4b8de1c6e887f03563f067278002f41256e/crates/gpui_apple/Cargo.toml#L33-L50). Zed 610ea4b. Size counts include all Rust files in `crates/gpui*/src`.
