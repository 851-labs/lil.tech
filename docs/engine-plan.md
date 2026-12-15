[Engine notes](README.md)

# Engine plan

Start with one interaction. If you close a pane while it’s opening, which pane gets the next keystroke? How much of the closing pane can you still see?

Write down what you expect, then make that example run as a test. When a rule changes, review the example and its implementation together. Commit each working change separately and push it to GitHub right away. Merge related checkpoints into `main` through a pull request once `pr-ok` passes.

**On this page**

- [First change](#first-change)
- [Close a pane while it opens](#close-a-pane-while-it-opens)
- [Testing the timing](#testing-the-timing)
- [Where animations run](#where-animations-run)
- [Build order](#build-order)
- [Editing an app while it runs](#editing-an-app-while-it-runs)
- [Other cases to test](#other-cases-to-test)

## First change

We started with **Next Tab**. A held key should land on the same tab whether the display refreshes at 60 or 120 Hz. Two quick presses should still count as two presses.

- [x] Run the [held key and separate press examples](experiments/behavior.md#hold-next-tab) against a Rust session that works without a window.
- [x] Use that session in the window. Advance to the time of each key callback before deciding whether to accept a repeat.
- [x] Run the offscreen keyboard, tab drag and demo scenes. Check that each comes to rest and that the keyboard visits tabs in order.
- [x] Remove the second copy of the repeat rule from the [replay helper](experiments/behavior.md#replay-helper).

**Next up** is the [tab drag that changed direction](research/gpui.md#estimating-the-speed-of-a-tab-when-you-let-go). Replay the same pointer positions and timestamps at 60 and 120 Hz. Check the tab’s first movement after release, then check where it settles.

## Close a pane while it opens

Start with one pane in a workspace 992 points wide. Split it to the right, then close the new pane.

| When | What you see | Where focus goes |
| --- | --- | --- |
| 0 ms | The new pane starts opening on the right. | The new pane gets focus. |
| 65 ms | You close it. It can keep growing briefly as it slows down. | Focus returns to the left pane immediately. |
| 100 ms | Both panes are still visible. | The left pane gets the next key. |
| At rest | The left pane fills the workspace. | Focus stays put. |

The prototype already [moves focus on close](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L674-L701). The [spring keeps its position and velocity](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-motion/src/lib.rs#L77-L80) when we change its target. The layout [removes the pane](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/tree.rs#L652-L661) once it finishes shrinking.

At 60 Hz the last frame before the close was at 50 ms. The pane spent another 15 ms opening. The original window [applied the close](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L126-L158) before [advancing the whole frame](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L318-L337), so we lost those 15 ms.

The [session](../Rust/crates/lil-session/src/lib.rs) now advances motion to the timestamp of each keyboard action, then applies it. Actions with the same timestamp run in arrival order. The [window](../Rust/crates/lil-app/src/view.rs) uses the time it receives the key because GPUI’s key event doesn’t include a hardware timestamp.

## Testing the timing

Run [Pane and tab behavior](experiments/behavior.md#run-the-examples) to check the same code the app uses. The [tests](../Rust/crates/lil-session/tests/behavior.rs) supply key events and redraws. The session checks when a [held key](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L444-L455) can repeat.

We first compared the two approaches in [six examples](https://github.com/851-labs/lil.tech/blob/1f33d1f38997fedca93b7e9b930d9e3f77df3808/docs/experiments/behavior.md#run-the-examples) run by [Rustdoc](https://doc.rust-lang.org/rustdoc/write-documentation/documentation-tests.html). With the old timing, one held shortcut selected tab 4 at 60 Hz and tab 3 at 120 Hz. With the new timing, the same sequence selects **tab 3 at all six rates** from 30 to 240 Hz.

In the [Handwired comparison](research/handwired.md), we tried the new order at 30, 60, 120 and 240 Hz. At 100 ms the closing pane was 260.91 points wide in every run. The test checks that the widths agree within 0.01 point. That leaves us free to tune the spring.

The tests use a simulated clock. They can tell us which tab was selected. To measure how quickly someone saw that selection, we need a real window.

## Where animations run

I’d start on the **CPU, on the UI thread**. Rust keeps each spring’s position, velocity and target together with layout and focus. On macOS, AppKit delivers input. A [display link](https://developer.apple.com/documentation/quartzcore/cametaldisplaylink) tells us when to prepare a frame. Metal draws the result on the GPU. Once the last spring settles and nothing else needs drawing, we stop asking for frames.

Cheng Lou’s [animation guide](https://github.com/chenglou/chenguini/blob/b4518d493e14cebdf1a752245a4b8bf79c9dde03/docs/Animation.md#L3-L16) explains why the app should control motion during a gesture. He [leaves threading open](https://x.com/_chenglou/status/2100383764979609873). Starting on one thread is our choice. We can measure whether text layout or another task needs its own worker.

## Build order

The [crate map](architecture.md) shows where each step fits.

1. **Run without a window.** We can now supply input and time, then read [the current frame](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L574-L627). The tests vary the redraw schedule and check which tab gets selected and how wide a closing pane is.
2. **Draw the split offscreen.** The [existing GPUI demo](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/offscreen.rs#L1-L19) uses an invisible window. We can compare its output with our renderer at 1× and 2×. Look for a gap at the divider, text outside a pane or a focus ring behind the wrong tab.
3. **Try it in a real window.** Keep window creation, input, text and GPU calls in a small macOS layer. Call the OS directly from Rust to avoid third-party dependencies. Linux and Windows can supply their own implementations later. Measure input to display, idle wakeups and the first key after rest.
4. **Select a tab from outside the window.** A [click](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L237-L246) and a [shortcut](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L909-L934) already end up in the same Rust function. Let a command select a tab by workspace and tab ID. Return the active tab and focused pane. Test it after reordering tabs, then after closing the target. A closed tab should return an error even if you can still see it shrinking.

## Editing an app while it runs

Suppose you’re halfway through a reply and ask your agent to add a filter for unread work mail. The draft, cursor and scroll position should survive the edit. You should see which messages the new rule would include before you save it.

The [app design](apps.md) describes how the UI and an agent can use the same actions. The [mail filter experiment](experiments/mail-filter.md) measures the time from a Rust edit to the first verified result and checks that a failed build leaves the current filter running.

## Other cases to test

- Replay a [tab drag](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L1035-L1060) at 60 and 120 Hz. Can we use pointer timestamps to keep the release direction consistent? Check that focus survives an interruption and [nothing jumps](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L1343-L1368). With [Reduce Motion](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-app/src/view.rs#L318-L337) on, verify the final layout appears immediately.
- What should a held key do after a long pause? Should a late click target the tab in the last frame you saw? Try both cases in the window before writing the rule.
- In the [Pretext test](research/pretext.md), widening a paragraph by one pixel moved a word up a line without changing the height. Click that word after resizing. Check the caret’s position and discard results measured for a width that’s already changed.
- [Split a pane downward](apps.md#checking-the-result) from the keyboard, menu, CLI and MCP. Verify the resulting geometry through the same headless test.
