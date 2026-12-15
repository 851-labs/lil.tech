use super::*;
use std::{fs, process};

#[test]
fn typing_survives_reload_rejection_and_rollback() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("mail-draft-test-{}.rs", process::id()));
    fs::File::create_new(&path)?;
    let mut editor = Editor::sample();
    let mut filters = Filters::default();
    let original = editor.clone();

    fs::write(&path, "pub fn matches(u: bool, _: &str) -> bool { u }")?;
    for (expected, success, text) in [("1,2,4", true, " today"), ("1,4", false, " ☕")] {
        let build = filters.request(&path, Some(&super::expected(expected)?))?;
        let worker = thread::spawn(move || build.run());
        editor.insert(text);
        editor.scroll += 1;
        let latest = editor.clone();
        assert_eq!(filters.finish(worker.join().unwrap()), success);
        assert_eq!(editor, latest);
        assert_eq!(filters.revision(), 1);
        assert_eq!(filters.ids(), [1, 2, 4]);
    }
    fs::remove_file(path)?;
    assert!(filters.rollback());
    assert_eq!(filters.ids(), [1, 4]);
    assert_eq!(editor.draft, "See you at noon today ☕.");
    editor.undo();
    editor.undo();
    assert_eq!(editor.draft, original.draft);
    assert_eq!(editor.caret, original.caret);
    assert_eq!(editor.scroll, original.scroll + 2);
    Ok(())
}
