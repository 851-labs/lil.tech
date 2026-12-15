//! A scripted run through the motion: actions that interrupt each other, timed more tightly
//! than fingers manage. `lil --demo` plays it on launch, and ⌘⇧P plays it at any time.
//!
//! Every step is a [`Command`], the same thing a key press runs. The view steps the script with
//! its frames, so the timing is the same on every run.

use lil_layout::Direction::{Down, Left, Right};
use lil_session::Action::*;

use crate::commands::Command::{self, ToggleSlowMotion, Workspace};

/// Each step: how long to wait since the previous one, in milliseconds, and what to do. The
/// waits are in the motion's time, so in slow motion they stretch with it. A pane's spring takes
/// about 420 ms, so a wait of 150 lands a third of the way into the previous step's motion.
pub const SCRIPT: &[(u64, Command)] = &[
    // Splits that interrupt splits: a grid of four, before the first split has finished opening.
    (700, Workspace(Split(Right))),
    (150, Workspace(Split(Down))),
    (150, Workspace(Focus(Left))),
    (130, Workspace(Split(Down))),
    // Closing a pane that's still entering.
    (900, Workspace(Split(Right))),
    (170, Workspace(ClosePane)),
    // The same again, slowly.
    (900, ToggleSlowMotion),
    (200, Workspace(Split(Right))),
    (160, Workspace(Split(Down))),
    (160, Workspace(ClosePane)),
    (160, Workspace(ClosePane)),
    (700, ToggleSlowMotion),
    // Tabs opened and switched mid-slide, then closed mid-slide.
    (500, Workspace(NewTab)),
    (150, Workspace(NewTab)),
    (150, Workspace(Split(Right))),
    (150, Workspace(NextTab { forward: false })),
    (150, Workspace(NextTab { forward: false })),
    (170, Workspace(NextTab { forward: true })),
    (170, Workspace(GoToTab(2))),
    (170, Workspace(CloseTab)),
    (170, Workspace(CloseTab)),
    // Panes that swap, zoom and move while the others are still catching up.
    (800, Workspace(Swap(Right))),
    (170, Workspace(ToggleZoom)),
    (240, Workspace(ToggleZoom)),
    (180, Workspace(MoveToEdge(Left))),
    (220, Workspace(Focus(Right))),
    (170, Workspace(ClosePane)),
];
