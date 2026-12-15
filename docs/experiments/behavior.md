[Engine notes](../README.md) / [Desktop prototype](../README.md#try-the-prototype)

# Pane and tab behavior

If you press Next Tab twice, you should move two tabs. If you hold the key, the OS can send 30 repeats a second. Taking every one makes the tabs change so fast that you can’t see which one you’re on.

The [window](../../Rust/multiplexer/lil-app/src/view.rs) and the [tests](../../Rust/multiplexer/lil-session/tests/behavior.rs) use the same [session](../../Rust/multiplexer/lil-session/src/lib.rs) to decide which repeats count.

**On this page**

- [Run the examples](#run-the-examples)
- [Hold Next Tab](#hold-next-tab)
- [Press the key several times](#press-the-key-several-times)
- [Close a pane while it opens](#close-a-pane-while-it-opens)
- [Two splits and a close](#two-splits-and-a-close)
- [Move a pane twice](#move-a-pane-twice)
- [Reduce Motion](#reduce-motion)
- [Move focus as soon as a pane closes](#move-focus-as-soon-as-a-pane-closes)
- [Read the same frame twice](#read-the-same-frame-twice)
- [Drag a tab or a divider](#drag-a-tab-or-a-divider)
- [Replay helper](#replay-helper)

## Run the examples

From the repository root, run the following command with the [pinned Rust toolchain](../../Rust/rust-toolchain.toml). It runs the tests without opening a window.

```sh
cd Rust
cargo test --locked -p lil-session --test behavior
```

## Hold Next Tab

Start on tab 1 of 5. A repeat counts when the active tab is [more than halfway into view](../../Rust/multiplexer/lil-layout/src/workspace.rs). The session advances the animation to the time of the repeat before checking.

| Time | Input | Active tab |
| --- | --- | --- |
| 0 ms | Press | 2 |
| 265 ms | Repeat | 3 |
| 299 ms | Repeat | 3 |
| 334 ms | Repeat | 3 |
| 368 ms | Repeat | 3 |

With the current spring, tab 3 is still coming into view at 368 ms. The test expects this sequence at **30, 60, 90, 120, 144 and 240 Hz**. A second test holds the shortcut for three seconds in each direction. It checks the order through wraparound and makes sure the selected tab stays put after release.

[Other shortcuts](../../Rust/multiplexer/lil-session/src/action.rs) have different rules. Holding Next Pane waits for the focus ring. Split accepts every repeat. Zoom runs once.

## Press the key several times

Press Next Tab at 0, 1, 1, 2 and 3 ms. You should visit tabs **2, 3, 4, 5, 1**. Both presses at 1 ms count, even though there’s no time to draw a frame between them.

A late event runs at the current session time. A repeat can also arrive when the window hasn’t drawn a frame since the last press. The session still uses the time the caller supplied.

## Close a pane while it opens

Split a 992 × 656 point workspace to the right. The last frame was at 50 ms and you press Close at 65 ms. The new pane spent those extra 15 ms opening. When it starts closing, it keeps the position and velocity it reached at 65 ms.

Measure the width at 100 ms. The six refresh rates should agree within 0.01 point. We can still change how fast the pane opens.

### Close just before, on or after a frame

Repeat the test with the close at 32, 49.99, 50, 50.01, 65, 70 and 85 ms. Compare the six widths for each close time separately. Moving the close from 32 to 85 ms should change the result.

## Two splits and a close

Split right twice. The three panes get one half, one quarter and one quarter of the available width. Close the last pane. The remaining panes should divide the space in a 2 to 1 ratio, whether you waited for either split to finish or ran all three commands at once.

The first version temporarily nested the second split. Closing the last pane before the animation ended gave its space to its immediate sibling, leaving two equal halves. We now put both panes directly in the parent split and transfer weight as the new pane opens. The [live test](../../Rust/multiplexer/lil-app/tests/live.py) checks that the window agrees with a headless session that settles after each command.

## Move a pane twice

Split right twice, then move the last pane to the right edge twice. It should get a third of the available space both times. This used to depend on how quickly you pressed the keys. While the other two panes were still moving, the second command counted them as a single column and gave the last pane half the window.

The [layout code](../../Rust/multiplexer/lil-layout/src/workspace.rs) now checks whether a group is waiting to merge. If so, it tries the edit on a settled copy to find the final sizes. It then changes the targets on the live panes. Setting a new target preserves the spring’s current position and velocity.

Run `cargo test -p lil-layout editing_a_temporary_group` from `Rust/`. The test issues commands at 0, 35, 150 and 350 ms intervals and compares the result with waiting for each animation to finish.

## Reduce Motion

At 65 ms, turn on Reduce Motion while the pane is opening. Both panes should immediately be the same width. Focus stays on the new pane, the clock still reads 65 ms, and there’s no need for another frame. You can now close that pane and see the remaining pane fill the workspace at the same timestamp.

## Move focus as soon as a pane closes

The left pane gets the next key, even while the right pane is still visible. Once motion stops, the left pane is the only one left to draw.

## Read the same frame twice

At 65 ms, read the frame twice without advancing the clock. Both reads should give you the same pane rectangles, active tab and focused pane.

## Drag a tab or a divider

- Pressing a tab selects it. Moving four points still counts as a click. Move past four points and the drag begins where the tab is, without a jump.
- Grab a divider one point from its edge. Move the pointer 30 points along the split axis. The divider should also move 30 points. On release, the pointer lets go.

Move the middle tab 24 points to the right at 90 ms. Release it at 95 ms. [The old code](../research/gpui.md#estimating-the-speed-of-a-tab-when-you-let-go) estimated speed on each redraw. It missed the move at 60 Hz and sent the tab back to the left.

The [session](../../Rust/multiplexer/lil-session/src/pointer.rs) now uses the time and distance between pointer events, including the final button-up. With the current spring, the tab moves another 0.84 points to the right by 100 ms, then settles at x = 254. The test checks that the direction and position agree across all six refresh rates and with no intermediate redraws.

Hold the tab still for a second before releasing. Its momentum should fade even if the window stopped drawing. If the window loses the button-up event, it lets go at the last known position.

## Replay helper

The [test helper](../../Rust/multiplexer/lil-session/tests/behavior.rs) supplies the times when a display would refresh. If a key and a refresh land at the same time, the test sends the key first. All the decisions about repeats happen inside the session.

The [original experiment](https://github.com/851-labs/lil.tech/blob/1f33d1f38997fedca93b7e9b930d9e3f77df3808/docs/experiments/behavior.md#run-the-examples) lets you compare both ways of handling time. It models the [earlier prototype](https://github.com/851-labs/lil.tech/tree/3ae1413b2e129491a92365d48e39fba242702af0/Rust) and explains why one held key could land on different tabs.

The [live clock](../../Rust/multiplexer/lil-app/src/host.rs) samples time when AppKit delivers input. It counts the whole interval while a tab is held and otherwise caps each step at 50 ms after a stall. The [offscreen scenes](../../Rust/multiplexer/lil-app/src/offscreen.rs) advance by a fixed step per frame. To measure how long it takes to see a key press on screen, we need a real display.
