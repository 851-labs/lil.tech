use super::*;

#[test]
fn round_trip_preserves_spaces_unicode_line_endings_and_empty_notes() {
    let mut app = Notes::default();
    app.change(Cmd::New).unwrap();
    let id = app.read().id;
    let text = "   café ☕\r\n東京\n\n  leading and trailing   ";
    let payload = format!("{id} 0 {text}");
    let status = app.request(Cmd::Replace, Some(&payload)).unwrap();
    assert_eq!(status, format!("notes=5 selected={id} revision=1"));
    assert_eq!(
        app.request(Cmd::Read, None).unwrap(),
        format!("{id} 1 {text}")
    );
    let same = app.request(Cmd::Read, None).unwrap();
    app.request(Cmd::Replace, Some(&same)).unwrap();
    assert_eq!(app.read().revision, 1);
    app.request(Cmd::Replace, Some(&format!("{id} 1 ")))
        .unwrap();
    assert_eq!(app.read().text, "");
    assert_eq!(app.read().revision, 2);
}

#[test]
fn concurrent_edit_rejects_stale_writes_without_resetting_the_editor() {
    let mut app = Notes::default();
    let editor = app.entries[0].editor_id();
    assert!(app.edit(editor, "typing"));
    assert!(!app.edit(editor, "typing"));
    assert_eq!(app.entries[0].editor_version, 0);
    assert_eq!(app.read().revision, 1);
    assert!(app.replace(1, 0, "old".into()).is_err());
    assert_eq!(app.read().text, "typing");
    assert_eq!(app.replace(1, 1, "new".into()).unwrap(), 2);
    assert_eq!(app.entries[0].editor_version, 2);
    assert!(app.edit(editor, "newer"));
    assert_eq!(app.entries[0].editor_version, 2);
    assert_eq!(app.read().revision, 3);
}

#[test]
fn switching_and_pinning_preserve_edits_and_stable_ids() {
    let mut app = Notes::default();
    let editor = app.entries[0].editor_id();
    assert!(app.edit(editor, "first"));
    app.change(Cmd::Next).unwrap();
    assert!(!app.edit(editor, "late input"));
    assert!(app.replace(1, 1, "wrong target".into()).is_err());
    let second = app.read().id;
    app.change(Cmd::Pin).unwrap();
    assert_eq!(app.selected, 0);
    assert_eq!(app.read().id, second);
    app.change(Cmd::New).unwrap();
    assert_eq!(app.selected, 1);
    assert_eq!(app.read().text, "");
    assert_eq!(app.entries[0].id, second);
    app.change(Cmd::Select(1)).unwrap();
    assert_eq!(app.read().text, "first");
    assert_eq!(app.read().revision, 1);
    assert_eq!(app.entries[app.selected].editor_id(), editor);
    assert!(app.change(Cmd::Select(0)).is_err());
    assert_eq!(app.read().id, 1);
    app.change(Cmd::Select(second)).unwrap();
    app.change(Cmd::Pin).unwrap();
    assert!(!app.entries[app.selected].pinned);
    app.change(Cmd::Previous).unwrap();
    app.change(Cmd::Next).unwrap();
    assert_eq!(app.read().id, second);
}

#[test]
fn status_and_errors_never_disclose_note_text_or_replacement_arguments() {
    let mut app = Notes::default();
    let secret = "a private line";
    app.replace(1, 0, secret.into()).unwrap();
    for payload in [
        "",
        "1",
        "1 1",
        "1 0 a private line",
        "1 1 bad\0text",
        "a private line",
    ] {
        let error = app.request(Cmd::Replace, Some(payload)).unwrap_err();
        assert!(!error.contains(secret));
    }
    assert!(app.request(Cmd::Read, Some(secret)).is_err());
    assert!(app.request(Cmd::Replace, None).is_err());
    assert_eq!(app.read().text, secret);
    assert_eq!(app.summary(), "notes=4 selected=1 revision=1");
}
