use super::*;
use lil_macos::access::Control;
use lil_scene::Scene;
use std::time::{Duration, Instant};
use std::{fs, thread};

fn draw(mail: &mut Mail, bounds: Rect) -> Scene {
    let mut scene = Scene::new(bounds);
    mail.draw(&mut scene, bounds, 1., true);
    scene
}

fn mailbox(w: f32, h: f32) -> (Mail, Rect) {
    let mut mail = Mail::new(PaneId(1), None);
    let bounds = Rect::new(0., 0., w, h);
    draw(&mut mail, bounds);
    (mail, bounds)
}

#[test]
fn a_word_moves_with_the_paragraph_and_remains_clickable() {
    let (mut mail, bounds) = mailbox(1040., 680.);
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
    let bounds = Rect::new(0., 0., 720., 680.);
    draw(&mut mail, bounds);
    let (_, new) = target(&mail);
    assert!(new.y > old.y);
    click(&mut mail, new);
    assert_eq!(mail.letters[3].highlight, Some(word));
    assert!(mail.press(mail.targets.body.right() - 1., mail.targets.body.y + 5.));
    assert_eq!(mail.letters[3].highlight, None);
}

#[test]
fn the_reader_keeps_each_reply_even_when_messages_are_switched_from_the_socket() {
    let (mut mail, bounds) = mailbox(1040., 680.);
    let (first, row) = mail.targets.rows[0];
    let editor = mail.field().unwrap().id;
    mail.edit(Edit::Changed, "an unsent reply ☕".into());
    assert!(mail.press(row.x + 5., row.y + 5.));
    assert_eq!(mail.selected, first);
    assert!(mail.field().is_none());
    draw(&mut mail, bounds);
    assert_ne!(mail.field().unwrap().id, editor);
    assert_eq!(mail.field().unwrap().initial, "");
    assert!(!mail.command("mail select 2").redraw); // hidden by the filter
    let reply = mail.command("mail select 4");
    assert!(reply.redraw);
    assert!(!reply.json.contains("unsent"));
    draw(&mut mail, bounds);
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
    let (mut mail, bounds) = mailbox(720., 420.);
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
    draw(&mut mail, bounds);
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

#[test]
fn mail_accessibility_only_describes_the_visible_reader_and_filtered_rows() {
    let (mut mail, bounds) = mailbox(480., 400.);
    mail.edit(Edit::Changed, "private reply".into());
    let viewport = draw(&mut mail, bounds).viewport();
    let controls = mail.controls(viewport);
    assert!(matches!(controls.as_slice(), [
        Control::Row(1, "Ada Park", _, false),
        Control::Row(4, "Dani Lee", _, true),
        Control::Text(_, "Lunch on Thursday", _),
        Control::Text(_, body, _),
    ] if body.contains("courtyard") && !body.contains("private reply")));
    assert!(!mail.activate_control(2, viewport));
    assert!(mail.activate_control(1, viewport));
    draw(&mut mail, bounds);
    assert!(matches!(
        mail.controls(viewport)[2],
        Control::Text(_, "A few notes on the proofs", _)
    ));
    assert!(!mail.activate_control(4, Rect::default()));
    let bounds = Rect::new(0., 0., 180., 300.);
    let tiny = draw(&mut mail, bounds).viewport();
    assert!(mail.controls(tiny).is_empty() && !mail.activate_control(1, tiny));
}

#[test]
fn mail_accessibility_revalidates_the_current_filter_and_button_visibility() {
    let (mut mail, bounds) = mailbox(820., 560.);
    let path = std::env::temp_dir().join(format!("lil-access-{}.rs", std::process::id()));
    fs::File::create_new(&path).unwrap();
    fs::write(&path, "pub fn matches(_:bool, _: &str)->bool {false}").unwrap();
    mail.filter = LiveFilter::new(Some(&path), || {});
    let viewport = draw(&mut mail, bounds).viewport();
    let button = |m: &Mail, wanted: &str| {
        m.controls(viewport)
            .into_iter()
            .find_map(|control| match control {
                Control::Button(id, label, _) if label == wanted => Some(id),
                _ => None,
            })
    };
    assert!(button(&mail, "Revert").is_none());
    let reload = button(&mail, "Reload").unwrap();
    assert!(mail.activate_control(reload, viewport));
    finish(&mut mail);
    fs::remove_file(&path).unwrap();
    assert!(!mail.activate_control(1, viewport)); // Previous row is still in the last frame.
    draw(&mut mail, bounds);
    let revert = button(&mail, "Revert").unwrap();
    assert!(mail.activate_control(revert, viewport));
    assert!(!mail.activate_control(revert, viewport));
    assert_eq!(mail.filter.current().ids(), [1, 4]);
    let bounds = Rect::new(0., 0., 500., 420.);
    draw(&mut mail, bounds);
    assert!(!mail.activate_control(reload, viewport));
}
