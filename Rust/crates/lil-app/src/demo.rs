//! A scripted run through the motion: actions that interrupt each other, timed more tightly
//! than fingers manage. `lil --demo` plays it on launch, and ⌘⇧P plays it at any time.
//!
//! Every step is a [`Command`], the same thing a key press runs. The view steps the script with
//! its frames, so the timing is the same on every run.

use lil_layout::Direction::{Down, Left, Right};

use crate::commands::Command::{self, *};

/// Each step: how long to wait since the previous one, in milliseconds, and what to do. The
/// waits are in the motion's time, so in slow motion they stretch with it. A pane's spring takes
/// about 420 ms, so a wait of 150 lands a third of the way into the previous step's motion.
pub const SCRIPT: &[(u64, Command)] = &[
    // Splits that interrupt splits: a grid of four, before the first split has finished opening.
    (700, Split(Right)),
    (150, Split(Down)),
    (150, Focus(Left)),
    (130, Split(Down)),
    // Closing a pane that's still entering.
    (900, Split(Right)),
    (170, ClosePane),
    // The same again, slowly.
    (900, ToggleSlowMotion),
    (200, Split(Right)),
    (160, Split(Down)),
    (160, ClosePane),
    (160, ClosePane),
    (700, ToggleSlowMotion),
    // Tabs opened and switched mid-slide, then closed mid-slide.
    (500, NewTab),
    (150, NewTab),
    (150, Split(Right)),
    (150, NextTab { forward: false }),
    (150, NextTab { forward: false }),
    (170, NextTab { forward: true }),
    (170, GoToTab(2)),
    (170, CloseTab),
    (170, CloseTab),
    // Panes that swap, zoom and move while the others are still catching up.
    (800, Swap(Right)),
    (170, ToggleZoom),
    (240, ToggleZoom),
    (180, MoveToEdge(Left)),
    (220, Focus(Right)),
    (170, ClosePane),
];
