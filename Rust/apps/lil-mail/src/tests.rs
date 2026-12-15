use super::*;
use std::path::PathBuf;
use std::process;
use std::thread;

const WORK: &str =
    r#"pub fn matches(u: bool, s: &str) -> bool { u && s.ends_with("@work.example") }"#;
const ALL: &str = "pub fn matches(u: bool, _: &str) -> bool { u }";
const EXTRA: &str = r#"pub fn matches(u: bool, _: &str) -> bool { println!("oops"); u }"#;

// Never load a developer's live predicate during a test.
struct Source(PathBuf);

impl Source {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("mail-test-{}-{id}.rs", process::id()));
        fs::File::create_new(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn snapshots_and_one_step_rollback_survive_failed_reloads() -> io::Result<()> {
    let file = Source::new()?;
    let mut filters = Filters::default();
    assert_eq!(filters.ids(), [1, 4]);
    assert!(!filters.can_rollback());

    for (source, expected, failure, revision, ids) in [
        (WORK, None, "", 1, &[1, 4][..]),
        (ALL, None, "", 2, &[1, 2, 4][..]),
        ("pub fn matches(", None, "build failed", 2, &[1, 2, 4][..]),
        (EXTRA, None, "invalid filter reply", 2, &[1, 2, 4][..]),
        (
            WORK,
            Some(&[1, 2, 4][..]),
            "expected IDs",
            2,
            &[1, 2, 4][..],
        ),
    ] {
        fs::write(&file.0, source)?;
        let build = filters.request(&file.0, expected)?;
        fs::write(&file.0, "newer edit")?;
        assert!(filters.pending());
        assert!(!filters.rollback());
        assert!(filters.request(&file.0, None).is_err());
        let result = thread::spawn(move || build.run()).join().unwrap();
        assert_eq!(filters.finish(result), failure.is_empty());
        assert!(!filters.pending());
        assert_eq!(filters.revision(), revision);
        assert_eq!(filters.ids(), ids);
        assert!(filters.last_error().unwrap_or("").starts_with(failure));
        assert_eq!(filters.active._program.as_ref().unwrap().preview()?, ids);
    }

    assert!(filters.rollback());
    assert_eq!(filters.revision(), 1);
    assert_eq!(filters.ids(), [1, 4]);
    assert_eq!(filters.active._program.as_ref().unwrap().preview()?, [1, 4]);
    assert_eq!(filters.last_error(), None);
    assert!(!filters.rollback());
    assert_eq!(fs::read_to_string(&file.0)?, "newer edit");
    Ok(())
}

#[test]
fn a_later_save_replaces_the_pending_build_and_close_prevents_a_restart() -> io::Result<()> {
    use std::sync::{OnceLock, mpsc};
    use std::time::Duration;

    static WAKE: OnceLock<mpsc::Sender<()>> = OnceLock::new();
    let (tx, rx) = mpsc::channel();
    WAKE.set(tx).unwrap();
    let file = Source::new()?;
    let mut live = LiveFilter::new(Some(&file.0), || WAKE.get().unwrap().send(()).unwrap());
    let wait = || rx.recv_timeout(Duration::from_secs(15)).unwrap();
    fs::write(&file.0, WORK)?;
    assert!(live.reload());
    fs::write(&file.0, ALL)?;
    assert!(live.reload());
    wait();
    assert!(live.poll(true) && live.current().pending());
    assert_eq!(live.current().revision(), 0);
    wait();
    assert!(live.poll(true));
    assert_eq!(live.current().revision(), 2);
    assert_eq!(live.current().ids(), [1, 2, 4]);
    assert!(live.rollback());
    assert_eq!(live.current().revision(), 0);
    assert!(live.reload() && live.reload());
    wait();
    assert!(live.poll(false));
    assert!(!live.current().pending());
    assert_eq!(live.current().revision(), 0);
    assert!(!LiveFilter::new(None, || panic!()).reload());
    Ok(())
}

#[test]
fn invalid_inputs_and_other_panes_cannot_replace_the_active_filter() -> io::Result<()> {
    let file = Source::new()?;
    fs::write(
        &file.0,
        "pub fn matches(_: bool, _: &str) -> bool { false }",
    )?;
    let mut pane = Filters::default();
    for ids in [&[2, 1][..], &[1, 1], &[5]] {
        assert!(pane.request(&file.0, Some(ids)).is_err());
        assert!(!pane.pending());
        assert!(pane.last_error().is_some());
    }
    #[cfg(unix)]
    {
        let link = file.0.with_extension("link.rs");
        std::os::unix::fs::symlink(&file.0, &link)?;
        assert!(pane.request(&link, None).is_err());
        fs::remove_file(link)?;
    }
    let job = pane.request(&file.0, Some(&[]))?;
    let other = Filters::default().request(&file.0, None)?;
    assert!(!pane.finish(other.run()));
    assert!(pane.pending());
    assert!(pane.finish(job.run()));
    assert!(pane.ids().is_empty());
    assert!(pane.rollback());
    assert_eq!(pane.revision(), 0);
    assert_eq!(pane.ids(), [1, 4]);
    Ok(())
}
