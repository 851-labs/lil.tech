[Engine notes](../README.md) / [Research](README.md)

# Chenguini

[Chenguini](https://github.com/chenglou/chenguini) is a collection of notes and small demos by Cheng Lou. Each demo implements one interaction, like dragging a floating video into a corner or keeping a paragraph in place while images load above it. You can run them locally and read the TypeScript alongside them. [[1]](#ref-1)

**On this page**

- [The render loop](#the-render-loop)
- [How the flick demo picks a corner](#how-the-flick-demo-picks-a-corner)
- [Why the demo uses two springs](#why-the-demo-uses-two-springs)
- [Numerical integration and closed-form springs](#numerical-integration-and-closed-form-springs)
- [Hit testing and scroll anchoring](#hit-testing-and-scroll-anchoring)
- [Animation on another thread or in another process](#animation-on-another-thread-or-in-another-process)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## The render loop

Say you move the mouse five times between two frames. You only need to draw the cursor once, at its latest position. But if you’re dragging something and let go, you also need to know how fast the mouse was moving. [[2]](#ref-2)

| Input | What to save | Why |
| --- | --- | --- |
| Hover | The latest position | We need to know what’s under the pointer. |
| Scroll | The sum of the deltas for the same gesture | Each event contributes to the distance. |
| Clicks and keys | Each press, release, repeat and cancellation in order | You can press and release a key between frames. |
| Flick | Recent positions and their timestamps | We use these to estimate velocity. |

In Cheng’s demos the input handler saves the event and requests a frame. If a frame is already pending, the handler can return. When the frame runs, the demo processes the events, calculates layout, updates the animation and draws. The flick demo keeps requesting frames for as long as you hold the card. [[2]](#ref-2)

A browser can deliver several mouse movements together. To estimate speed, you want the time of each movement. If you use the time your handler ran, several samples can appear to have happened at once. [[3]](#ref-3) [[4]](#ref-4)

## How the flick demo picks a corner

When you let go, the demo estimates where the card would stop if it kept moving and gradually slowed down. It then picks the closest corner. This lets you flick the card to the right even if you let go on the left side of the window. [[5]](#ref-5)

The formula for the horizontal position is `x + velocityX / 4.5`. In a 600 × 600 window, the two possible x positions are 20 and 460. So a prediction above 240 sends the card to the right. I replayed the same three mouse events at two refresh rates. [[5]](#ref-5)

| Refresh rate | Last mouse sample used | Predicted x | Destination |
| --- | --- | --- | --- |
| 60 Hz | 100 px at 90 ms | 228 px | Bottom left |
| 120 Hz | 120 px at 95 ms | 287 px | Bottom right |

At 60 Hz the last move and the release arrived in the same frame. The demo read the release first and then overwrote it with the older move. At 120 Hz a frame happened between those two events, so the demo used the release position. [[5]](#ref-5)

<details>
<summary>How to reproduce the flick</summary>

I ran the TypeScript handlers in Node with a simulated document and clock. Keep the pointer at y = 520. Press at x = 40 at 0 ms, move to x = 100 at 90 ms and release at x = 120 at 95 ms. The pointer starts 20 px inside the card.

At 60 Hz, the handler counted the 90 ms sample twice. At 120 Hz the 91.67 ms frame processed the move. A separate calculation that kept all three events in order picked the bottom right corner at 30, 60, 90, 120, 144 and 240 Hz. A real browser can group events differently.

</details>

Our prototype had a related problem. It measured a tab’s speed once per frame. If the last movement and the release both happened between frames, that movement could be missing from the estimate. The [regression test](../experiments/behavior.md#drag-a-tab-or-a-divider) now covers that case. [[6]](#ref-6)

## Why the demo uses two springs

The first spring moves the card toward the predicted stopping point. The second adds the distance from there to the corner. Both springs have the same stiffness and damping. [[7]](#ref-7)

You can simplify this. Once you’ve picked the corner, start a single spring at the release position and give it the velocity of the mouse. In this example the two springs add up to the same motion. If they have different damping or stop independently, the paths can differ.

<details>
<summary>How I compared the two versions</summary>

I used the demo’s springStep function with four starting positions, seven starting velocities and 300 steps of 4 ms each. I disabled the final snap to rest on each spring. The largest difference across the 8,400 comparisons was less than a billionth of a pixel. [[7]](#ref-7)

</details>

## Numerical integration and closed-form springs

In February 2026, Cheng [updated his animation notes](https://github.com/chenglou/chenguini/commit/e05b02478c563bcbcc45386976ad2a2261e8ba0c) to recommend closed-form solutions for independent animations. There are two common ways to calculate a spring’s position. [[8]](#ref-8)

**Numerical integration**

```rust
velocity += acceleration * dt;
position += velocity * dt;
```

You advance the simulation in small steps. Each step uses the position and velocity from the previous one. Cheng’s demo uses a 6 ms step, so finding the position after 96 ms takes 16 steps. [[8]](#ref-8) [[9]](#ref-9)

**Closed-form solution**

```rust
let (position, velocity) = spring.sample(time);
```

You plug the elapsed time into the equation for the spring. You can ask for its position and velocity at 96 ms directly, even if you missed a few frames. This is how our Rust spring works. [[8]](#ref-8) [[6]](#ref-6)

| Property | Numerical integration | Closed form |
| --- | --- | --- |
| Dropped frames | May need several steps to catch up | Evaluate at the new time |
| Integration error | Can accumulate with each step | No integration steps |
| Independent UI springs | Accuracy depends on the solver and step size | Easy to sample at any time |
| Objects that collide | Can check for collisions at each step | Need to find when each collision happens |

If you reverse a spring while it’s moving to the right, it can keep moving to the right briefly. The target changed, but the spring still has its previous velocity. To handle a click between frames, calculate the spring’s position and velocity at the time of the click, change the target and then advance to the next frame. [[8]](#ref-8)

<details>
<summary>Values from the spring comparison demo</summary>

For a spring moving from 0 to 240 px with stiffness 333, damping 12 and mass 1, the 16 numerical steps gave 215.79 px at 96 ms. The closed-form result was 204.46 px. A smaller step or a different numerical solver would change the difference.

At 100 ms I changed the target back to zero. The spring was at 214.69 px and moving right at 2,516 px/s. At 108.33 ms it was still moving right, at 232.17 px. [[8]](#ref-8)

</details>

## Hit testing and scroll anchoring

If you click a moving tab, you expect to grab it where you see it. A row of close buttons is a little different. If you’re closing several tabs in a row, you may want to keep clicking in the same spot while the remaining tabs slide over. Cheng discusses when to use the current position and when to use the final one. [[10]](#ref-10)

The scroll demo remembers where a row appears on screen. For example, a row starts 248 px into a document, and you’ve scrolled down 150 px. That puts it 98 px from the top. When an image loads above it, the row moves to 356 px. The demo sets the scroll offset to 356 − 98 = 258 px, so the row stays exactly where you were reading. [[11]](#ref-11)

A child element can use coordinates relative to its parent. A close icon 12 points from the edge of a tab will move with the tab automatically. Giving the icon a separate spring would let it lag behind. [[10]](#ref-10)

## Animation on another thread or in another process

Cheng’s concern with a separate render process is how the app interrupts an animation. If you grab a moving card, the app needs its current position and a way to cancel the rest of the motion. He also recommends Bungie’s talk about dividing work across CPU cores. [[12]](#ref-12)

His predictive keyframes demo calculates 1.2 seconds of motion in advance and gives those frames to the browser. Every 300 ms the demo can replace them with a new prediction. This works for positions because you can discard the prediction. You wouldn’t want a prediction to trigger an action like closing a tab. [[13]](#ref-13)

## Pros and cons

- Recording the input and its timing lets you reproduce a gesture without having to perform it by hand every time.
- The demos handle input, timing and hit testing themselves. As the flick example shows, a small mistake in event ordering can change the result.

To **run the demos**, install the dependencies in the linked repository and run `HOST=127.0.0.1 bun run start`. The examples above are `gesture-flick-snap-target`, `spring-comparison` and `scroll-anchor`. [[1]](#ref-1) [[5]](#ref-5) [[8]](#ref-8) [[11]](#ref-11)

For lil.tech, I’d keep the existing rule that tabs swap when you drag one past another’s midpoint. I’d use the velocity at release to animate the tab into that slot. That way a fast release won’t reorder the tabs a second time.

## References

<a name="ref-1"></a>**[1] Cheng Lou.** [Chenguini](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/README.md#L1-L5) · [Scripts and examples](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/package.json#L1-L23). Source revision b4518d4 throughout.

<a name="ref-2"></a>**[2] Cheng Lou.** [Render loop](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/ui.md#L3-L45) · [What input to preserve](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/ui.md#L104-L122) · [Frame scheduling](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/FrameScheduling.md#L21-L38) · [Active drag exception](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/gesture-flick-snap-target/index.ts#L256-L259)

<a name="ref-3"></a>**[3] MDN contributors.** [requestAnimationFrame](https://developer.mozilla.org/en-US/docs/Web/API/Window/requestAnimationFrame) · [Event timeStamp](https://developer.mozilla.org/en-US/docs/Web/API/Event/timeStamp)

<a name="ref-4"></a>**[4] W3C, Chrome and Nolan Lawson.** [Coalesced pointer events](https://www.w3.org/TR/pointerevents3/#coalesced-events) · [Aligning input events](https://developer.chrome.com/blog/aligning-input-events/) · [Browsers, input events and frame throttling](https://nolanlawson.com/2019/08/14/browsers-input-events-and-frame-throttling/). The browser survey is from 2019.

<a name="ref-5"></a>**[5] Cheng Lou.** [Flick handler](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/gesture-flick-snap-target/index.ts#L163-L221) · [Corner selection](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/gesture-flick-snap-target/snap-layout.ts#L4-L44) · [Velocity guidance](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/Input.md#L75-L92) · [Gesture specification](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/todos/demos_with_specs/gesture-flick-snap-target/SPEC.md#L19-L51). We replayed the handlers in Node.

<a name="ref-6"></a>**[6] 851 Labs.** [Frame-based release estimate](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L1035-L1064) · [Spring implementation](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-motion/src/lib.rs#L115-L175). lil.tech 3ae1413.

<a name="ref-7"></a>**[7] Cheng Lou.** [Proposed snap model](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/Animation.md#L82-L95) · [Projection and correction](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/gesture-flick-snap-target/index.ts#L127-L155) · [Coefficients](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/gesture-flick-snap-target/index.ts#L13-L39) · [Stopping logic](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/gesture-flick-snap-target/index.ts#L227-L238)

<a name="ref-8"></a>**[8] Cheng Lou.** [February 2026 change](https://github.com/chenglou/chenguini/commit/e05b02478c563bcbcc45386976ad2a2261e8ba0c) · [Animation notes](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/Animation.md#L10-L18) · [Numerical solver](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/spring-comparison/index.ts#L12-L47) · [Analytical solver](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/spring-comparison/index.ts#L49-L98) · [Retarget loop](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/spring-comparison/index.ts#L172-L201)

<a name="ref-9"></a>**[9] Glenn Fiedler.** [Fix Your Timestep!](https://gafferongames.com/post/fix_your_timestep/). Gaffer on Games, 2004.

<a name="ref-10"></a>**[10] Cheng Lou.** [Hit testing](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/ui.md#L324-L330) · [Drag order](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/Input.md#L94-L111) · [Local coordinates](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/Animation.md#L76-L81)

<a name="ref-11"></a>**[11] Cheng Lou.** [Anchor calculation](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/scroll-anchor/anchor-layout.ts#L82-L135) · [Scrolling notes](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/Scrolling.md#L45-L61) · [Reading the clamped position](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/scroll-anchor/index.ts#L182-L200)

<a name="ref-12"></a>**[12] Cheng Lou.** [Render-server critique](https://x.com/_chenglou/status/2100046451107909881) · [Destiny talk recommendation](https://x.com/_chenglou/status/2100381841710866853) · [Scheduling follow-up](https://x.com/_chenglou/status/2100383764979609873). X, September 15–16, 2026.

<a name="ref-13"></a>**[13] Cheng Lou.** [Predictive keyframes](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/predictive-keyframes/index.ts#L308-L385) · [Time step](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/demos/predictive-keyframes/index.ts#L1-L4) · [Discarding predictions](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/Animation.md#L97-L142)
