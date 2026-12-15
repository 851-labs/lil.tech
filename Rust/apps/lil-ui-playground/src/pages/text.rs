//! Editable samples keep user text out of labels and inspection.
use super::*;
use lil_ui::ButtonStyle;

pub(crate) const SEARCH: u32 = 300;
pub(crate) const FIELD: u32 = 320;
pub(crate) const STYLED: u32 = 321;
pub(crate) const EDITOR: u32 = 350;
pub(crate) const SAMPLE: &str = "Edit this text or add a new line.";
const RESTORE: u32 = 353;

pub(crate) const COMPACT: u32 = 3001;
pub(crate) const EMPTY: u32 = 3201;
pub(crate) const NUMBER: u32 = 3202;
pub(crate) const TYPE: u32 = 3203;
pub(crate) const PLAIN: u32 = 3501;

const FIELDS: &[Case] = &[
    Case::new(
        "Single-line text",
        60.,
        r#"ui.field(FIELD, rect, &app.field, "Plain text");"#,
    )
    .hint("Type a value and press Return to move to the next field.")
    .input(FIELD),
    Case::new(
        "Rounded corners and custom fill",
        60.,
        r#"let style = ButtonStyle {
    fill: Color::rgb(0x493660), radius: r.h / 2.,
    ..ButtonStyle::default()
};
ui.field_styled(STYLED, r, &app.styled, "Text", style);"#,
    )
    .hint("Use half the field height as the radius to make a capsule.")
    .input(STYLED),
    Case::new(
        "Placeholder and character count",
        60.,
        r#"let value = app.input(EMPTY);
ui.field(EMPTY, rect, value, "Enter text");
let count = value.chars().count();"#,
    )
    .hint("Enter some text, then erase it to reveal the prompt again.")
    .input(EMPTY),
    Case::new(
        "Numeric validation and focus ring",
        60.,
        r#"let t = app.input(NUMBER);
let valid = t.is_empty() || t.parse::<i32>().is_ok();
ui.field_styled(NUMBER, r, t, "Integer", ButtonStyle {
    fill: s.content.mix(s.text, 0.06), text: s.text,
    focus: if valid { s.focus } else { s.red },
    size: s.body, radius: 6., bold: false,
});"#,
    )
    .hint("Enter -42, then add a letter to see the error.")
    .input(NUMBER),
    Case::new(
        "Bold display text",
        66.,
        r#"let style = ButtonStyle {
    text: Color::rgb(0xffdf95),
    size: 18., bold: true, ..ButtonStyle::default()
};
ui.field_styled(TYPE, rect, app.input(TYPE),
    "Bold text", style);"#,
    )
    .hint("The color, size and weight stay the same while you edit.")
    .input(TYPE),
];

const SEARCHES: &[Case] = &[
    Case::new(
        "Live results and keyboard selection",
        190.,
        r#"ui.search(SEARCH, rect, &app.search, "Name or city");
let results = search_results(&app.search);"#,
    )
    .hint("Search for “park”, use the arrow keys and press Return to select.")
    .input(SEARCH),
    Case::new(
        "Compact component filter",
        78.,
        r#"let q = app.input(COMPACT);
ui.search(COMPACT, rect, q, "Filter components");
let names: Vec<_> = Page::ALL.into_iter()
    .filter(|page| page.matches(q))
    .map(Page::name).collect();"#,
    )
    .hint("Type “text input” for three matches. Press Escape to clear.")
    .input(COMPACT),
];

const EDITORS: &[Case] = &[
    Case::new(
        "Undoable replacement",
        124.,
        r#"ui.editor_versioned(EDITOR, rect, &app.document,
    "Versioned text", app.revision);
// Increment the revision on external replacements.
// Keep it unchanged while typing."#,
    )
    .hint("Edit the text, click Restore sample, then press ⌘Z to undo.")
    .input(EDITOR),
    Case::new(
        "Plain multiline text",
        96.,
        r#"ui.editor(PLAIN, rect, app.input(PLAIN),
    "Enter multiple lines");"#,
    )
    .hint("Press Return to add lines. Longer lines wrap as you type.")
    .input(PLAIN),
];

pub(super) fn cases(page: Page) -> &'static [Case] {
    match page {
        Page::Fields => FIELDS,
        Page::Search => SEARCHES,
        Page::Editor => EDITORS,
        _ => unreachable!(),
    }
}

pub(super) fn draw(
    app: &Playground,
    ui: &mut Ui<Command>,
    area: Rect,
    s: SystemStyle,
    index: usize,
) {
    match app.page {
        Page::Fields => field(app, ui, area, s, index),
        Page::Search if index == 0 => search(app, ui, area, s),
        Page::Search if index == 1 => compact(app, ui, area, s),
        Page::Editor => editor(app, ui, area, s, index),
        _ => unreachable!(),
    }
}

const PLACES: [(&str, &str, &str); 4] = [
    ("Ferry Building", "San Francisco", "ferry.fill"),
    ("Forest Park", "Portland", "leaf.fill"),
    ("Golden Gate Park", "San Francisco", "tree.fill"),
    ("Pike Place Market", "Seattle", "basket.fill"),
];

fn count(value: usize, unit: &str) -> String {
    format!("{value} {unit}{}", if value == 1 { "" } else { "s" })
}

// Keyboard navigation and pointer selection use the same stable indices.
pub(crate) fn search_results(query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    PLACES
        .iter()
        .enumerate()
        .filter(|(_, (name, city, _))| {
            let haystack = format!("{name} {city}").to_lowercase();
            query.split_whitespace().all(|word| haystack.contains(word))
        })
        .map(|(index, _)| index)
        .collect()
}

fn search(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle) {
    let area = centered(area, 460., 190.);
    let [head, results] = column(area, 10., [Fixed(32.), Weight(1.)]);
    let [input, total] = row(head, 12., [Weight(1.), Fixed(68.)]);
    ui.search(SEARCH, input, &app.search, "Name or city");
    let matches = search_results(&app.search);
    ui.label(
        305,
        total,
        count(matches.len(), "place"),
        s.body,
        s.secondary,
        false,
        Align::Right,
    );
    if matches.is_empty() {
        let empty = centered(results, 180., 76.);
        let [label, button] = column(empty, 8., [Weight(1.), Fixed(32.)]);
        ui.label(
            307,
            label,
            "No matching places",
            s.body,
            s.text,
            true,
            Align::Center,
        );
        ui.system_button(
            306,
            centered(button, 100., 32.),
            Control::button("Show All", Command::ClearSearch),
            ButtonFace::Push,
        );
        return;
    }

    let row_height = (results.h / PLACES.len() as f32).floor();
    for (i, index) in matches.into_iter().enumerate() {
        let rect = Rect::new(
            results.x,
            results.y + i as f32 * row_height,
            results.w,
            row_height - 2.,
        );
        place_row(ui, rect, index, index == app.variant(Page::Search), s);
    }
}

fn place_row(ui: &mut Ui<Command>, rect: Rect, index: usize, selected: bool, s: SystemStyle) {
    let (name, city, symbol) = PLACES[index];
    let colors: [Color; PLACES.len()] = [s.blue, s.green, s.green, s.orange];
    let strong = selected && s.increase_contrast;
    let choice = Control::choice(
        format!("{name}, {city}"),
        selected,
        Command::Select(Page::Search, index),
    );
    ui.custom(
        SEARCH + 1 + index as u32,
        rect,
        choice,
        move |scene, state| {
            let fill = if strong {
                s.selection
            } else if selected {
                s.control.mix(s.accent, if s.dark { 0.25 } else { 0.12 })
            } else {
                s.text.opacity(state.highlight.abs())
            };
            let border = if state.input.focused { 2. } else { 0. };
            scene.quad(rect, fill, 8., border, s.focus);
        },
    );
    let [icon, place, region, check] = row(
        rect.inset(7.),
        9.,
        [Fixed(18.), Weight(1.), Fixed(108.), Fixed(16.)],
    );
    let text = if strong { s.selected_text } else { s.text };
    ui.symbol(
        Symbol::new(symbol),
        icon,
        if s.increase_contrast {
            text
        } else {
            colors[index]
        },
    );
    ui.ellipsized_text(place, name, s.body, text, selected, Align::Left);
    ui.ellipsized_text(
        region,
        city,
        s.body - 1.,
        if selected { text } else { s.secondary },
        false,
        Align::Right,
    );
    if selected {
        ui.symbol(
            Symbol::new("checkmark").weight(SymbolWeight::Semibold),
            check,
            if strong { text } else { s.accent },
        );
    }
}

fn compact(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle) {
    let [head, results] = column(centered(area, 352., 64.), 8., [Fixed(32.), Weight(1.)]);
    let [input, total] = row(head, 16., [Weight(1.), Fixed(124.)]);
    let q = app.input(COMPACT);
    ui.search(COMPACT, input, q, "Filter components");
    let names: Vec<_> = Page::ALL
        .into_iter()
        .filter(|page| page.matches(q))
        .map(Page::name)
        .collect();
    ui.label(
        308,
        total,
        count(names.len(), "component"),
        s.body,
        s.secondary,
        false,
        Align::Left,
    );
    let summary = if names.is_empty() {
        "No matching components".into()
    } else if names.len() > 3 {
        format!("{}  ·  +{} more", names[..3].join("  ·  "), names.len() - 3)
    } else {
        names.join("  ·  ")
    };
    ui.ellipsized_label(309, results, summary, s.body, s.text, false, Align::Left);
}

fn field(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    let rect = centered(area, 352., 38.);
    match index {
        0 => ui.field(FIELD, rect, &app.field, "Plain text"),
        1 => ui.field_styled(
            STYLED,
            rect,
            &app.styled,
            "Text",
            ButtonStyle {
                fill: Color::rgb(0x493660),
                radius: rect.h / 2.,
                ..ButtonStyle::default()
            },
        ),
        2 => {
            let [input, total] = row(rect, 16., [Weight(1.), Fixed(124.)]);
            let value = app.input(EMPTY);
            ui.field(EMPTY, input, value, "Enter text");
            ui.label(
                322,
                total,
                count(value.chars().count(), "character"),
                s.body,
                s.secondary,
                false,
                Align::Left,
            );
        }
        3 => {
            let [input, status] = row(rect, 16., [Weight(1.), Fixed(124.)]);
            let text = app.input(NUMBER);
            let valid = text.is_empty() || text.parse::<i32>().is_ok();
            ui.field_styled(
                NUMBER,
                input,
                text,
                "Integer",
                ButtonStyle {
                    fill: s.content.mix(s.text, 0.06),
                    text: s.text,
                    focus: if valid { s.focus } else { s.red },
                    size: s.body,
                    radius: 6.,
                    bold: false,
                },
            );
            let label = if text.is_empty() {
                "Optional"
            } else if valid {
                "Valid integer"
            } else {
                "Invalid integer"
            };
            ui.label(323, status, label, s.body, s.secondary, false, Align::Left);
        }
        4 => ui.field_styled(
            TYPE,
            centered(area, 352., 44.),
            app.input(TYPE),
            "Bold text",
            ButtonStyle {
                text: Color::rgb(0xffdf95),
                size: 18.,
                bold: true,
                ..ButtonStyle::default()
            },
        ),
        _ => unreachable!(),
    }
}

fn editor(app: &Playground, ui: &mut Ui<Command>, area: Rect, s: SystemStyle, index: usize) {
    let area = centered(area, 492., area.h);
    let paper = |ui: &mut Ui<Command>, r: Rect| {
        ui.quad(r, s.content, 9., 1., s.separator);
        r.inset(5.)
    };
    if index == 1 {
        let rect = paper(ui, area);
        let value = app.input(PLAIN);
        let prompt = "Enter multiple lines";
        // A live type command can also replace the mounted plain document.
        if app.plain_revision == 0 {
            ui.editor(PLAIN, rect, value, prompt);
        } else {
            ui.editor_versioned(PLAIN, rect, value, prompt, app.plain_revision);
        }
        return;
    }
    let [body, foot] = column(area, 8., [Weight(1.), Fixed(32.)]);
    let rect = paper(ui, body);
    ui.editor_versioned(EDITOR, rect, &app.document, "Versioned text", app.revision);
    let [stats, restore] = row(foot, 10., [Weight(1.), Fixed(130.)]);
    let words = app
        .document
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count();
    let lines = app.document.split('\n').count();
    let text = format!("{}  ·  {}", count(words, "word"), count(lines, "line"));
    let size = s.caption.max(11.) + 1.;
    ui.label(351, stats, text, size, s.secondary, false, Align::Left);
    ui.system_button(
        RESTORE,
        restore,
        Control::button("Restore sample", Command::RestoreText).enabled(app.document != SAMPLE),
        ButtonFace::Push,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use lil_ui::{App, Event, Input, Key, KeyPress, Runtime, Widget};
    use std::time::Duration;

    const NOW: Duration = Duration::ZERO;

    fn open(page: &str) -> Runtime<Playground> {
        let mut rt = Runtime::new(Playground::default(), crate::MINIMUM.0, crate::MINIMUM.1);
        rt.set_system_style(Some(SystemStyle {
            body: 13.,
            caption: 11.,
            text: Color::rgb(0x121212),
            ..SystemStyle::default()
        }));
        rt.command(NOW, page).unwrap();
        rt
    }

    fn edit(id: u32, text: &str) -> Event {
        Event::Edit {
            id,
            text: text.into(),
        }
    }

    fn activate_case(rt: &mut Runtime<Playground>, number: &str, id: u32) {
        rt.invoke(NOW, "case", Some(number)).unwrap();
        assert_eq!(rt.focused(), Some(id));
    }

    fn has_label(rt: &Runtime<Playground>, id: u32, label: &str) -> bool {
        rt.elements().iter().any(|e| e.id == id && e.label == label)
    }

    #[test]
    fn search_keeps_place_ids_and_clears_without_leaking_the_query() {
        let mut rt = open("search");
        assert_eq!(rt.system_controls().widget(SEARCH), Some(Widget::Search));
        assert!(rt.input(NOW, edit(SEARCH, "pARk")).handled);
        assert!(rt.bounds(301).is_none() && rt.bounds(304).is_none());
        assert!(rt.bounds(302).is_some() && rt.bounds(303).is_some());
        assert!(rt.input(NOW, Event::Input(Input::Activate(303))).handled);
        assert_eq!(rt.model().variant(Page::Search), 2);
        assert!(rt.input(NOW, Event::Input(Input::Activate(SEARCH))).handled);
        assert!(rt.input(NOW, edit(SEARCH, "park   Portland")).handled);
        assert!(rt.bounds(302).is_some() && rt.bounds(303).is_none());
        assert!(
            rt.input(NOW, Event::Key(KeyPress::new(Key::Escape)))
                .handled
        );
        assert_eq!(rt.field_value(SEARCH), Some(""));
        assert!(rt.input(NOW, edit(SEARCH, "Private destination")).handled);
        assert!(!rt.inspect().contains("Private"));
        assert!(!rt.model().status().contains("Private"));
        assert!(rt.input(NOW, Event::Input(Input::Activate(306))).handled);
        assert_eq!(rt.focused(), Some(SEARCH));
        assert!((301..=304).all(|id| rt.bounds(id).is_some()));
        assert!(rt.bounds(306).is_none());
    }

    #[test]
    fn return_moves_between_private_fields_before_drawing() {
        let mut rt = open("fields");
        assert!(rt.input(NOW, edit(FIELD, "Private first")).handled);
        assert!(rt.input(NOW, Event::Submit(FIELD)).handled);
        assert_eq!(rt.focused(), Some(STYLED));
        assert!(!rt.input(NOW, edit(FIELD, "Delayed")).handled);
        assert!(rt.input(NOW, edit(STYLED, "Private second")).handled);
        assert!(rt.input(NOW, Event::Submit(STYLED)).handled);
        assert_eq!(rt.focused(), Some(FIELD));
        assert_eq!(rt.field_value(FIELD), Some("Private first"));
        assert_eq!(rt.field_value(STYLED), Some("Private second"));
        assert!(!rt.inspect().contains("Private"));
        assert!(!rt.model().status().contains("Private"));
    }

    #[test]
    fn compact_filter_has_independent_search_state() {
        let mut rt = open("search");
        assert!(rt.input(NOW, edit(SEARCH, "Seattle")).handled);
        activate_case(&mut rt, "2", COMPACT);
        assert_eq!(rt.system_controls().widget(COMPACT), Some(Widget::Search));
        assert!(rt.input(NOW, edit(COMPACT, "Private query")).handled);
        assert!(has_label(&rt, 308, "0 components"));
        assert!(has_label(&rt, 309, "No matching components"));
        assert!(!rt.inspect().contains("Private"));
        assert!(rt.input(NOW, edit(COMPACT, "ui.field_styled")).handled);
        assert!(has_label(&rt, 308, "1 component"));
        assert!(has_label(&rt, 309, Page::Fields.name()));
        assert!(rt.input(NOW, edit(COMPACT, "text input")).handled);
        assert!(has_label(&rt, 308, "3 components"));
        assert!(has_label(
            &rt,
            309,
            "Text Fields  ·  Search  ·  Text Editor"
        ));
        assert_eq!(rt.model().search, "Seattle");
        assert!(
            rt.input(NOW, Event::Key(KeyPress::new(Key::Escape)))
                .handled
        );
        assert_eq!(rt.field_value(COMPACT), Some(""));
        let remaining = Page::ALL.len() - 3;
        assert!(
            rt.elements()
                .iter()
                .any(|e| { e.id == 309 && e.label.ends_with(&format!("+{remaining} more")) })
        );
        assert_eq!(rt.model().search, "Seattle");
        rt.command(NOW, "reset").unwrap();
        assert!(!rt.model().changed());
    }

    #[test]
    fn extra_fields_count_unicode_and_validate_without_rejecting_input() {
        let mut rt = open("fields");
        activate_case(&mut rt, "3", EMPTY);
        assert!(has_label(&rt, 322, "0 characters"));
        assert!(rt.input(NOW, edit(EMPTY, "🌊")).handled);
        assert!(has_label(&rt, 322, "1 character"));
        activate_case(&mut rt, "4", NUMBER);
        for (value, status) in [
            ("2147483648", "Invalid integer"),
            ("-42", "Valid integer"),
            ("", "Optional"),
        ] {
            assert!(rt.input(NOW, edit(NUMBER, value)).handled);
            assert!(has_label(&rt, 323, status));
            assert_eq!(rt.field_value(NUMBER), Some(value));
        }
        activate_case(&mut rt, "5", TYPE);
        assert!(rt.input(NOW, edit(TYPE, "Private display")).handled);
        assert!(!rt.inspect().contains("Private"));
        assert_eq!(rt.model().input(EMPTY), "🌊");
        rt.command(NOW, "reset").unwrap();
        assert!(!rt.model().changed());
    }

    #[test]
    fn only_model_replacements_advance_the_document_revision() {
        let mut rt = open("editor");
        assert_eq!(rt.focused(), Some(EDITOR));
        assert!(
            !rt.elements()
                .iter()
                .find(|e| e.id == RESTORE)
                .unwrap()
                .enabled
        );
        assert!(rt.input(NOW, edit(EDITOR, "秘密\n🌊")).handled);
        assert_eq!(rt.editor_revision(EDITOR), Some(0));
        assert!(has_label(&rt, 351, "1 word  ·  2 lines"));
        assert!(!rt.inspect().contains("秘密"));
        for _ in 0..2 {
            let response = rt.invoke(NOW, "type", Some("Private draft")).unwrap();
            assert!(!response.contains("Private"));
            assert!(!rt.inspect().contains("Private"));
            assert_eq!(rt.editor_revision(EDITOR), Some(1));
        }
        rt.command(NOW, "fields").unwrap();
        assert!(!rt.input(NOW, edit(EDITOR, "Delayed")).handled);
        rt.command(NOW, "editor").unwrap();
        assert_eq!(rt.native_editors().document.unwrap().text, "Private draft");
        assert!(
            rt.input(NOW, Event::Input(Input::Activate(RESTORE)))
                .handled
        );
        assert_eq!(rt.focused(), Some(EDITOR));
        assert_eq!(rt.editor_revision(EDITOR), Some(2));
        assert_eq!(rt.native_editors().document.unwrap().text, SAMPLE);
        assert!(
            !rt.elements()
                .iter()
                .find(|e| e.id == RESTORE)
                .unwrap()
                .enabled
        );
    }

    #[test]
    fn plain_document_owns_the_native_view_while_focused() {
        let mut rt = open("editor");
        activate_case(&mut rt, "2", PLAIN);
        assert!(rt.input(NOW, edit(PLAIN, "Private\ninput")).handled);
        let document = rt.native_editors().document.unwrap();
        assert_eq!(document.id, PLAIN);
        assert_eq!(document.revision, 0);
        assert_eq!(document.text, "Private\ninput");
        assert_eq!(rt.model().document, SAMPLE);
        assert!(!rt.inspect().contains("Private"));
        assert!(!rt.model().status().contains("Private"));
        activate_case(&mut rt, "1", EDITOR);
        assert_eq!(rt.native_editors().document.unwrap().id, EDITOR);
        assert!(!rt.input(NOW, edit(PLAIN, "Delayed")).handled);
        assert!(rt.input(NOW, edit(EDITOR, "First draft")).handled);
        assert!(
            rt.input(NOW, Event::Input(Input::Activate(RESTORE)))
                .handled
        );
        assert_eq!(rt.model().document, SAMPLE);
        activate_case(&mut rt, "2", PLAIN);
        assert_eq!(rt.native_editors().document.unwrap().text, "Private\ninput");
        for _ in 0..2 {
            rt.invoke(NOW, "type", Some("External change")).unwrap();
            assert_eq!(rt.editor_revision(PLAIN), Some(1));
            assert_eq!(rt.model().revision, 1);
        }
        rt.command(NOW, "reset").unwrap();
        assert!(!rt.model().changed());
        assert_eq!(rt.focused(), Some(EDITOR));
        activate_case(&mut rt, "2", PLAIN);
        assert!(rt.native_editors().document.unwrap().text.is_empty());
    }
}
