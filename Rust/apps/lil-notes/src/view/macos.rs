//! System title bar, native toolbar actions and one mounted document.
use super::*;
use lil_ui::{ButtonFace, Symbol, SystemStyle};

pub(super) fn draw(notes: &Notes, ui: &mut Ui<Cmd>, s: SystemStyle) {
    let [side, page] = panels(ui.bounds());
    let [_, _, list, footer] = sections(side);
    let rule = if s.increase_contrast {
        s.secondary
    } else {
        s.separator
    };
    let caption = s.caption.max(11.);
    let entry = &notes.entries[notes.selected];
    let (pin_label, pin_symbol) = if entry.pinned {
        ("Unpin note", "pin.slash")
    } else {
        ("Pin note", "pin")
    };

    // On some appearances window and document backgrounds are identical.
    let sidebar = Color {
        a: 1.,
        ..s.window.mix(s.text, if s.dark { 0.055 } else { 0.045 })
    };
    ui.fill(side, sidebar, 0.);
    ui.fill(page, s.content, 0.);
    ui.fill(Rect { w: 1., ..page }, rule, 0.);

    let [title, new] = row(
        Rect::new(side.x + 20., side.y + 18., side.w - 36., 38.),
        6.,
        [Weight(1.), Fixed(40.)],
    );
    ui.label(
        10,
        title,
        "All Notes",
        s.body + 9.,
        s.text,
        true,
        Align::Left,
    );
    ui.system_button(
        NEW,
        new,
        Control::button("New note", Cmd::New),
        ButtonFace::Symbol("square.and.pencil"),
    );

    let mut previous_unselected = false;
    for (rect, item, selected) in notes.visible_rows(list) {
        if previous_unselected && !selected {
            ui.fill(
                Rect::new(rect.x + 12., rect.y - 2., rect.w - 24., 1.),
                rule,
                0.,
            );
        }
        previous_unselected = !selected;
        note_row(ui, rect, item, selected, s, sidebar);
        if selected {
            ui.context_item_for(item.editor_id(), rect, PIN, Some(pin_symbol));
        }
    }
    ui.context_item(list, NEW, Some("square.and.pencil"));

    let muted = secondary(s);
    let [clock, session] = row(inset_x(footer, 22.), 6., [Fixed(14.), Weight(1.)]);
    ui.symbol(Symbol::new("clock"), clock, muted);
    ui.label(
        12,
        session,
        "This session only",
        caption,
        muted,
        false,
        Align::Left,
    );

    let [tools, body, footer] = column(page, 0., [Fixed(74.), Weight(1.), Fixed(50.)]);
    let pad = (page.w * 0.02).round().min(16.);
    let [prev, next, position, pin] = row(
        tools.inset(18.),
        6.,
        [Fixed(38.), Fixed(38.), Weight(1.), Fixed(40.)],
    );
    ui.system_button(
        PREVIOUS,
        prev,
        Control::button("Previous note", Cmd::Previous),
        ButtonFace::Symbol("chevron.left"),
    );
    ui.system_button(
        NEXT,
        next,
        Control::button("Next note", Cmd::Next),
        ButtonFace::Symbol("chevron.right"),
    );
    let progress = format!("{} of {}", notes.selected + 1, notes.entries.len());
    ui.label(
        11,
        inset_x(position, 8.),
        progress,
        caption + 1.,
        muted,
        false,
        Align::Left,
    );
    ui.system_button(
        PIN,
        pin,
        Control::button(pin_label, Cmd::Pin),
        ButtonFace::Symbol(pin_symbol),
    );
    entry.editor(ui, inset_x(body, pad));
    ui.label(
        13,
        inset_x(footer, pad + 20.),
        entry.counts(),
        caption,
        muted,
        false,
        Align::Right,
    );
}

fn secondary(s: SystemStyle) -> Color {
    if s.increase_contrast {
        s.text
    } else {
        s.secondary.mix(s.text, if s.dark { 0.08 } else { 0.24 })
    }
}

fn note_row(
    ui: &mut Ui<Cmd>,
    rect: Rect,
    entry: &Entry,
    selected: bool,
    s: SystemStyle,
    sidebar: Color,
) {
    let strong = selected && s.increase_contrast;
    let background = if strong {
        s.selection
    } else if selected {
        sidebar.mix(s.yellow, if s.dark { 0.24 } else { 0.52 })
    } else {
        sidebar
    };
    ui.custom(
        entry.editor_id() + 1,
        rect,
        entry.choice(selected),
        move |scene, state| {
            let border = if state.input.focused { 2. } else { 0. };
            let fill = background.mix(s.text, state.highlight.abs());
            scene.quad(rect, fill, 9., border, s.focus);
        },
    );
    let (title, preview) = entry.preview();
    let inner = inset_x(rect, 12.);
    let [_, top, lower, _] = column(inner, 0., [Fixed(9.), Weight(1.), Weight(1.), Fixed(9.)]);
    let [title_rect, pin] = row(
        top,
        0.,
        [Weight(1.), Fixed(if entry.pinned { 18. } else { 0. })],
    );
    let text = if strong { s.selected_text } else { s.text };
    let muted = if strong {
        text
    } else if selected {
        text.opacity(0.9)
    } else {
        secondary(s)
    };
    if entry.pinned {
        ui.symbol(
            Symbol::new("pin.fill"),
            pin.inset(2.),
            if selected || s.increase_contrast {
                text
            } else if s.dark {
                s.yellow
            } else {
                s.orange.mix(text, 0.3)
            },
        );
    }
    ui.ellipsized_text(title_rect, title, s.body + 1., text, true, Align::Left);
    ui.ellipsized_text(
        lower,
        preview,
        s.caption.max(11.) + 1.,
        muted,
        false,
        Align::Left,
    );
}
