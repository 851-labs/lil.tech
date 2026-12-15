use lil_input::{Buttons, Event, Rect, Response, State, Target};

const WINDOW: Rect = Rect::new(0., 0., 80., 20.);
const A: Target = Target::new(7, Rect::new(0., 0., 40., 20.));
const B: Target = Target::new(2, Rect::new(40., 0., 40., 20.));
const DOWN: Event = Event::Press { x: 5., y: 5. };
const UP: Event = Event::Release { x: 5., y: 5. };
const NEXT: Event = Event::Tab { reverse: false };
const PREV: Event = Event::Tab { reverse: true };

fn buttons() -> Buttons {
    let mut buttons = Buttons::default();
    buttons.reconcile(&[A, B], WINDOW);
    buttons
}

fn pointer(x: f32, pressed: bool) -> Event {
    Event::Move { x, y: 5., pressed }
}

#[test]
fn a_focus_request_never_clicks_the_previous_or_new_target() {
    let mut b = buttons();
    b.input(DOWN);
    assert!(!b.focus(0));
    assert_eq!(b.captured(), Some(A.id));
    assert!(b.focus(B.id));
    assert_eq!(b.captured(), None);
    assert_eq!(b.input(UP).activated, None);
    assert_eq!(b.focused(), Some(B.id));
    b.reconcile(
        &[
            Target {
                disabled: true,
                ..A
            },
            B,
        ],
        WINDOW,
    );
    assert!(!b.focus(A.id));
    assert_eq!(b.focused(), Some(B.id));
}

#[test]
fn capture_survives_drag_out_and_back_and_release_fires_once() {
    let mut b = buttons();
    assert!(b.input(pointer(2., false)).redraw);
    assert!(!b.input(pointer(5., false)).redraw);
    let press = b.input(DOWN);
    assert!(press.handled && press.redraw && press.activated.is_none());
    assert!(b.state(7).pressed && b.state(7).focused);
    assert!(b.input(pointer(60., true)).redraw);
    assert_eq!(b.captured(), Some(7));
    assert!(!b.state(7).pressed && !b.state(2).pressed);
    b.input(pointer(8., true));
    assert!(b.state(7).pressed);
    assert_eq!(b.input(UP).activated, Some(7));
    assert_eq!(b.input(UP), Response::default());
    assert!(b.state(7).hovered && !b.state(7).pressed);
}

#[test]
fn release_outside_cancel_and_missed_button_up_never_click() {
    for event in [
        Event::Release { x: 40., y: 0. },
        Event::Release { x: -1., y: 0. },
        Event::Cancel,
        pointer(5., false),
    ] {
        let mut b = buttons();
        b.input(DOWN);
        let reply = b.input(event);
        assert!(reply.handled && reply.redraw && reply.activated.is_none());
        assert_eq!(b.captured(), None);
        assert_eq!(b.input(UP).activated, None);
    }
}

#[test]
fn reorder_and_resize_keep_identity_and_recompute_hover_at_a_stationary_pointer() {
    let mut b = buttons();
    b.input(DOWN);
    assert!(!b.reconcile(&[B, A], WINDOW));
    let moved = Target::new(7, B.bounds);
    assert!(b.reconcile(&[moved], WINDOW));
    assert!(b.state(7).focused && !b.state(7).pressed);
    assert_eq!(b.captured(), Some(7));
    assert_eq!(b.input(Event::Release { x: 50., y: 5. }).activated, Some(7));
    assert!(b.reconcile(&[A, B], WINDOW));
    assert!(b.state(2).hovered && b.state(7).focused);
}

#[test]
fn a_removed_disabled_hidden_or_ambiguous_button_cannot_regain_capture() {
    for targets in [
        vec![],
        vec![Target {
            disabled: true,
            ..A
        }],
        vec![Target::new(7, WINDOW.translated(80., 0.))],
        vec![A, Target::new(7, B.bounds)],
    ] {
        let mut b = buttons();
        b.input(DOWN);
        assert!(b.reconcile(&targets, WINDOW));
        assert_eq!(b.state(7), State::default());
        assert_eq!(b.captured(), None);
        assert_eq!(b.input(Event::Activate(7)), Response::default());
        b.reconcile(&[A], WINDOW);
        assert_eq!(b.input(UP).activated, None);
        assert_eq!(b.focused(), None);
    }
}

#[test]
fn clipped_rectangles_are_half_open_and_the_top_button_blocks_the_one_below() {
    let mut b = buttons();
    let clip = Rect::new(3., 0., 70., 20.);
    let top = Target::new(9, Rect::new(5., 0., 10., 10.));
    let invalid = Target::new(3, Rect::new(0., 0., f32::NAN, 1.));
    b.reconcile(&[A, B, top, invalid, Target::new(0, WINDOW)], clip);
    assert_eq!(b.targets().len(), 3);
    assert_eq!(b.targets()[0].bounds, Rect::new(3., 0., 37., 20.));
    for (x, expected) in [
        (2., None),
        (3., Some(7)),
        (5., Some(9)),
        (40., Some(2)),
        (73., None),
    ] {
        b.input(Event::Press { x, y: 0. });
        assert_eq!(b.captured(), expected);
    }
    b.reconcile(
        &[
            A,
            B,
            Target {
                disabled: true,
                ..top
            },
        ],
        clip,
    );
    assert!(!b.input(DOWN).handled);
    assert_eq!(b.input(UP).activated, None);
    assert_eq!(b.input(Event::Activate(0)), Response::default());
}

#[test]
fn keyboard_wraps_in_frame_order_and_suppresses_repeat() {
    let mut b = buttons();
    let disabled = Target {
        disabled: true,
        ..Target::new(9, WINDOW)
    };
    b.reconcile(&[A, disabled, B], WINDOW);
    assert_eq!(
        b.input(Event::Return { repeated: false }),
        Response::default()
    );
    for (tab, expected) in [(PREV, 2), (NEXT, 7), (NEXT, 2), (PREV, 7)] {
        assert!(b.input(tab).handled);
        assert_eq!(b.focused(), Some(expected));
    }
    for event in [
        Event::Return { repeated: true },
        Event::Space { repeated: true },
    ] {
        let response = b.input(event);
        assert!(response.handled && !response.redraw && response.activated.is_none());
    }
    assert_eq!(
        b.input(Event::Return { repeated: false }).activated,
        Some(7)
    );
    assert_eq!(b.input(Event::Space { repeated: false }).activated, Some(7));
    b.reconcile(&[disabled], WINDOW);
    assert_eq!(b.input(NEXT), Response::default());
}

#[test]
fn accessibility_and_keyboard_actions_end_a_pending_click() {
    let mut b = buttons();
    b.input(DOWN);
    assert_eq!(b.input(Event::Activate(8)), Response::default());
    assert_eq!(b.input(Event::Activate(2)).activated, Some(2));
    assert_eq!(b.focused(), Some(2));
    assert_eq!(b.input(UP).activated, None);
    b.input(DOWN);
    assert_eq!(b.input(Event::Space { repeated: false }).activated, Some(7));
    assert_eq!(b.input(UP).activated, None);
    b.input(DOWN);
    b.input(NEXT);
    assert_eq!(b.input(UP).activated, None);
    assert_eq!(b.focused(), Some(2));
}
