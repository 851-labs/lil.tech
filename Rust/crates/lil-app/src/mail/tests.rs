use super::*;
use crate::view::View;
use std::time::{Duration, Instant};
use std::{fs, thread};

fn mailbox(w: f32, h: f32) -> (Mail, View) {
    let mut view = View::new(w, h, None);
    let mut mail = Mail::new(view.session.selection().focused_pane, None);
    mail.draw(&mut view, true);
    (mail, view)
}

#[test]
fn a_word_moves_with_the_paragraph_and_remains_clickable() {
    let (mut mail, mut view) = mailbox(1040., 680.);
    let target = |mail: &Mail| {
        let p = mail.paragraph.as_ref().unwrap();
        let start = p.text().find("courtyard").unwrap();
        let word = start..start + "courtyard".len();
        let b = mail.targets.body;
        let rect = p.range_bounds(word.clone())[0].translated(b.x, b.y);
        (word, rect)
    };
    let (word, old) = target(&mail);
    let click = |mail: &mut Mail, r: Rect| assert!(mail.press(r.x + r.w * 0.5, r.y + r.h * 0.5));
    click(&mut mail, old);
    assert_eq!(mail.letters[3].highlight.as_ref(), Some(&word));
    view.resize(720., 680.);
    mail.draw(&mut view, true);
    let (_, new) = target(&mail);
    assert!(new.y > old.y);
    click(&mut mail, new);
    assert_eq!(mail.letters[3].highlight, Some(word));
    assert!(mail.press(mail.targets.body.right() - 1., mail.targets.body.y + 5.));
    assert_eq!(mail.letters[3].highlight, None);
}

#[test]
fn the_reader_keeps_each_reply_even_when_messages_are_switched_from_the_socket() {
    let (mut mail, mut view) = mailbox(1040., 680.);
    let (first, bounds) = mail.targets.rows[0];
    let editor = mail.field().unwrap().id;
    mail.edit(Edit::Changed, "an unsent reply ☕".into());
    assert!(mail.press(bounds.x + 5., bounds.y + 5.));
    assert_eq!(mail.selected, first);
    assert!(mail.field().is_none());
    mail.draw(&mut view, true);
    assert_ne!(mail.field().unwrap().id, editor);
    assert_eq!(mail.field().unwrap().initial, "");
    assert!(!mail.command("mail select 2").redraw); // hidden by the filter
    let reply = mail.command("mail select 4");
    assert!(reply.redraw);
    assert!(!reply.json.contains("unsent"));
    mail.draw(&mut view, true);
    assert_eq!(mail.field().unwrap().id, editor);
    assert_eq!(mail.field().unwrap().initial, "an unsent reply ☕");
}

fn finish(mail: &mut Mail) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while mail.filter.current().pending() {
        assert!(Instant::now() < deadline);
        mail.finish(true);
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn two_saves_while_typing_preserve_the_editor_and_skip_the_superseded_build() {
    let (mut mail, mut view) = mailbox(720., 420.);
    let path = std::env::temp_dir().join(format!("lil-editing-{}.rs", std::process::id()));
    fs::File::create_new(&path).unwrap();
    mail.filter = LiveFilter::new(Some(&path), || {});
    fs::write(&path, "pub fn matches(_:bool, _: &str)->bool {false}").unwrap();
    let field = mail.field().unwrap().id;
    assert!(mail.reload());
    fs::write(&path, "pub fn matches(u:bool, _: &str)->bool {u}").unwrap();
    assert!(mail.reload());
    mail.edit(Edit::Changed, "See you at noon.".into());
    let area = mail.targets.body;
    assert!(mail.scroll(area.x, area.y, 38.));
    finish(&mut mail);
    fs::remove_file(&path).unwrap();
    mail.draw(&mut view, true);
    assert_eq!(mail.filter.current().ids(), [1, 2, 4]);
    assert_eq!(mail.filter.current().revision(), 2);
    assert_eq!(mail.field().unwrap().id, field);
    assert_eq!(mail.field().unwrap().initial, "See you at noon.");
    assert_eq!(mail.letters[3].scroll, 38.);
    assert!(mail.rollback());
    assert_eq!(mail.filter.current().revision(), 0);
    assert_eq!(mail.filter.current().ids(), [1, 4]);
    assert_eq!(mail.letters[3].scroll, 38.);
    assert_eq!(mail.field().unwrap().initial, "See you at noon.");
}
