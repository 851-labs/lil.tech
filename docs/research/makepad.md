[Engine notes](../README.md) / [Research](README.md)

# Makepad

Makepad is a Rust UI framework. On macOS it receives window events through AppKit and draws with Metal. Its tab bar and its tiling window manager use different ways to animate movement. They’re useful examples of how the display’s refresh rate can affect an animation. [[1]](#ref-1) [[2]](#ref-2) [[3]](#ref-3)

**On this page**

- [Scrolling a tab into view](#scrolling-a-tab-into-view)
- [Grabbing a moving window](#grabbing-a-moving-window)
- [Drawing a tab on macOS](#drawing-a-tab-on-macos)
- [When Makepad redraws](#when-makepad-redraws)
- [Editing the interface while the app runs](#editing-the-interface-while-the-app-runs)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## Scrolling a tab into view

When you select a tab that’s partly offscreen, Makepad scrolls far enough to show it. Each time it gets a frame callback, it moves 12% of the remaining distance. Once it’s less than one unit away, it goes straight to the target. [[2]](#ref-2)

```rust
x += (target - x) * 0.12;
```

I ran the tab bar’s scroll method with a simulated frame clock. A move from 0 to 240 took 44 callbacks at each refresh rate. A 120 Hz display can deliver those callbacks in half the time of a 60 Hz display.

| Callbacks per second | Position after 100 ms | Time to reach 240 |
| --- | --- | --- |
| 30 | 76.45 | 1,467 ms |
| 60 | 128.54 | 733 ms |
| 120 | 188.24 | 367 ms |

To keep the 60 Hz behavior, we can use elapsed time. Each 1/60 second leaves 88% of the distance. Two such intervals leave 0.88 × 0.88. The formula below works for any interval in seconds.

```rust
let fraction = 1.0 - 0.88_f64.powf(60.0 * dt_seconds);
x += (target - x) * fraction;
```

With that change, the position after 100 ms was 128.54 at all three rates. The exact finish time can still vary a little because the final distance check runs once per frame.

<details>
<summary>Rust example for both calculations</summary>

Save as `check.rs` and run `rustc check.rs && ./check`. The example assumes a fixed destination. The times come from the simulated callback schedule.

```rust
// Reproduce the tab calculation for a fixed destination 240 units away.
fn main() {
    for hz in [30, 60, 120] {
        let dt = 1.0 / hz as f64;
        for fraction in [0.12, 1.0 - 0.88_f64.powf(60.0 * dt)] {
            let mut x: f64 = 0.0;
            for frame in 1..=200 {
                let gap = 240.0 - x;
                if gap.abs() < 1.0 {
                    println!("{hz} Hz finished at {:.2} ms", frame as f64 * dt * 1000.0);
                    break;
                }
                x += fraction * gap;
                if frame == hz / 10 {
                    println!("{hz} Hz after 100 ms, x = {x:.2}");
                }
            }
        }
    }
}
```

</details>

## Grabbing a moving window

Makepad’s window manager uses a spring. When you change its target, it keeps its position and velocity. When you grab the window, a separate operation puts it under the pointer and clears the spring’s velocity. [[3]](#ref-3)

I tried setting the spring’s target to its current position instead. After 150 ms it was at 173.47 and moving at about 812 units per second. It carried on to 191.05 before coming back. That extra movement is why a direct drag needs its own behavior.

The spring reached 121.62 after 100 ms with either six or twelve equal updates. A single 100 ms update only reached 50.23 because the spring limits each step to 50 ms. The window manager also limits the time it passes in, using 1/60 second after idle and 1 to 25 ms on later updates. [[3]](#ref-3)

## Drawing a tab on macOS

AppKit delivers the mouse press. The tab checks whether the pointer is over its background. A press selects it and moving far enough starts the drag. Makepad stores tab widgets by ID and tracks their order separately. [[1]](#ref-1) [[4]](#ref-4)

An `Area` refers to a rectangle or a group of items in a drawing list. Makepad updates the references used for input and focus when the area changes. In the Robrix chat app, a click after a resize could crash when an old reference pointed to a different kind of item. Makepad added a check before reading that rectangle. [[5]](#ref-5)

The renderer records each tab’s bounds and appearance. If the drawing order allows, it sends several rectangles to Metal in one call. Its profiler can tell how long the renderer waited for a surface to draw on and when the frame reached the display. [[1]](#ref-1) [[6]](#ref-6)

## When Makepad redraws

Makepad can request a frame callback, change one value in an existing drawing or rebuild a drawing list. On macOS it waits for four unused callbacks before pausing the display link. A timer can handle a pending request if the display stops calling back while the window is covered. [[7]](#ref-7)

| Robrix example | What needed updating |
| --- | --- |
| The text cursor blinked | Update the cursor’s opacity. Redraw once when focus changes so the input method knows where the cursor is. |
| A bar slid over a list | Check the area the parent allows the list to draw into, even if the list itself hasn’t moved. |
| A reply arrived in a hidden tab | Refresh the conversation when the tab becomes visible again. |

In the first example, tabbing into a text field had depended on the next cursor blink to start text input. Removing the redraw on every blink exposed that missing update on focus. [[8]](#ref-8) [[9]](#ref-9)

## Editing the interface while the app runs

Makepad’s Splash language describes widgets and shaders. The live editor checks the revised design before applying it. On macOS, the compiler generates Metal shader code. One reported issue was that reapplying the design could reset labels and controls to their initial values. The runtime has a separate path for reapplying an unchanged design while preserving the current values. [[10]](#ref-10)

## Pros and cons

- Keeping drawing commands around lets a small change like a blinking cursor reuse the rest of a text field.
- Cached drawings need extra checks for clipping and focus. Makepad also includes third-party font code such as Rustybuzz. We plan to call Core Text directly on macOS. [[11]](#ref-11)

Makepad’s window manager records recent window positions and clickable areas. I’d use a short history like that to check a hidden pane after a resize. When we switch back, we should be able to click the text we see on the very first frame. [[12]](#ref-12)

## References

<a name="ref-1"></a>**[1] Makepad contributors.** [Splash and widgets](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/docs/agents/splash.md#L1-L66) · [Platform crate](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/Cargo.toml#L1-L8) · [AppKit events](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/hal/src/backend/apple/appkit/classes.rs#L505-L554) · [Metal draws](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/hal/src/backend/apple/metal/frame.rs#L2148-L2166). Source revision 15cf31c, December 2026.

<a name="ref-2"></a>**[2] Makepad contributors.** [Picking a scroll target](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/core/src/tab_bar.rs#L638-L685) · [Scrolling a tab into view](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/core/src/tab_bar.rs#L516-L550) · [Scroll limits](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/core/src/scroll_bar.rs#L610-L637)

<a name="ref-3"></a>**[3] Makepad contributors.** [Spring](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/apps/wm/src/motion/mod.rs#L20-L86) · [Grabbing a window](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/apps/wm/src/desk.rs#L985-L1022) · [Motion tests](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/apps/wm/src/motion/mod.rs#L243-L281) · [Timing policy](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/apps/wm/src/desk.rs#L3306-L3319) · [Cubic alternative](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/apps/wm/src/motion/mod.rs#L142-L213)

<a name="ref-4"></a>**[4] Makepad contributors.** [Pointer input on a tab](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/core/src/tab.rs#L449-L566) · [Keyboard and accessibility selection](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/core/src/tab_bar.rs#L380-L423) · [Tab IDs and ordering](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/core/src/tab_bar.rs#L687-L740) · [Split and merge tests](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/families/data/src/dock.rs#L3551-L3574)

<a name="ref-5"></a>**[5] Kevin Boos and Makepad contributors.** [Area types](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/area.rs#L12-L40) · [Stale entries](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/area.rs#L114-L140) · [Replacing references](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/cx_api.rs#L3094-L3106) · [Resize crash, PR 1285](https://github.com/makepad/makepad/pull/1285)

<a name="ref-6"></a>**[6] Makepad contributors.** [Tab colors](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/core/src/tab.rs#L31-L70) · [Quad data](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/draw/src/shader/draw_quad.rs#L243-L271) · [Grouping commands](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/draw/src/draw_list_2d.rs#L514-L558) · [Drawing order](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/draw_list.rs#L2824-L2914) · [Presentation timing](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/hal/src/backend/apple/metal/frame.rs#L968-L999)

<a name="ref-7"></a>**[7] Makepad contributors.** [Frame requests and drawing](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/os/hal/event_loop.rs#L346-L368) · [Dispatching callbacks](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/os/hal/event_loop.rs#L1097-L1128) · [Requesting a frame](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/cx_api.rs#L3172-L3184) · [Redrawing an area](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/cx_api.rs#L2940-L2948) · [AppKit timing](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/hal/src/backend/apple/appkit/app.rs#L41-L46) · [Display link and fallback timer](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/hal/src/backend/apple/appkit/app.rs#L1494-L1590)

<a name="ref-8"></a>**[8] Kevin Boos and Makepad contributors.** [Text input and cursor blink, PR 1368](https://github.com/makepad/makepad/pull/1368) · [Timer](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/core/src/text_input.rs#L3240-L3263) · [Focus change](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/core/src/text_input.rs#L3426-L3437) · [Updating shader values](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/draw_vars.rs#L525-L576)

<a name="ref-9"></a>**[9] Kevin Boos and Makepad contributors.** [Parent clip, PR 1367](https://github.com/makepad/makepad/pull/1367) · [Clip check](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/draw/src/cx_2d.rs#L451-L465) · [Hidden tabs, PR 1290](https://github.com/makepad/makepad/pull/1290) · [Redrawing a panel](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/families/data/src/dock.rs#L482-L489) · [Test](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/widgets/families/data/src/dock.rs#L3521-L3548)

<a name="ref-10"></a>**[10] Makepad contributors and Jason Yau.** [Checking live edits](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/live_reload.rs#L457-L513) · [Reloading a design](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/live_reload.rs#L833-L865) · [Generating shaders](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/src/os/hal/shader.rs#L72-L105) · [Metal compilation](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/platform/hal/src/backend/apple/metal/pipeline.rs#L578-L632) · [Reset values, issue 1218](https://github.com/makepad/makepad/issues/1218)

<a name="ref-11"></a>**[11] Makepad contributors and Yevhenii Reizner.** [Drawing dependencies](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/draw/Cargo.toml#L11-L25) · [Rustybuzz](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/libs/rustybuzz/Cargo.toml#L12-L23)

<a name="ref-12"></a>**[12] Makepad contributors.** [Frame history](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/apps/wm/src/desk/frametrace.rs#L1-L89) · [Hit areas](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/apps/wm/src/desk/frametrace.rs#L149-L179) · [Storage reuse](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/apps/wm/src/desk/frametrace.rs#L282-L309)
