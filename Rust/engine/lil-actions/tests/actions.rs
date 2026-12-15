use std::io::{self, BufReader, Write};

use lil_actions::{Action, Catalog, CatalogError, InvokeError, MAX_LINE_BYTES};

#[test]
fn only_valid_unique_action_ids_can_be_registered() {
    for id in [
        "",
        "X",
        "1",
        "2nd",
        "a ",
        "two words",
        "a\nb",
        "x-",
        "-x",
        "x--y",
        "𝑥",
    ] {
        assert_eq!(
            Catalog::new(&[Action::new(id, "", ())]).unwrap_err(),
            CatalogError::InvalidId(id)
        );
    }
    for id in ["list", "status"] {
        assert_eq!(
            Catalog::new(&[Action::new(id, "", ())]).unwrap_err(),
            CatalogError::ReservedId(id)
        );
    }
    let duplicate = [Action::new("a", "", 1), Action::new("a", "", 2)];
    assert_eq!(
        Catalog::new(&duplicate).unwrap_err(),
        CatalogError::DuplicateId("a")
    );
}

#[test]
fn discovery_preserves_order_and_dispatch_preserves_the_typed_result() {
    const SETTINGS: &[Action<bool>] = &[
        Action::new("show-hints", "Show hints", true),
        Action::new("hide-hints", "Hide hints", false),
    ];
    let c = Catalog::new(SETTINGS).unwrap();
    assert_eq!(c.actions(), SETTINGS);
    assert_eq!(c.resolve("hide-hints"), Some(false));
    let mut calls = Vec::new();
    let mut apply = |key| {
        calls.push(key);
        if key { Ok(42) } else { Err(7) }
    };
    assert_eq!(c.invoke("show-hints", &mut apply), Ok(42));
    assert_eq!(
        c.invoke("hide-hints", &mut apply),
        Err(InvokeError::Rejected(7))
    );
    assert_eq!(
        c.invoke("private", &mut apply),
        Err(InvokeError::UnknownAction)
    );
    assert_eq!(calls, [true, false]);
}

#[test]
fn a_script_and_four_button_presses_add_the_same_numbers() {
    #[derive(Clone, Copy)]
    enum Key {
        Digit(u8),
        Add,
        Equals,
    }
    use Key::*;
    const KEYS: &[Action<Key>] = &[
        Action::new("digit-2", "Two", Digit(2)),
        Action::new("digit-4", "Four", Digit(4)),
        Action::new("add", "Add", Add),
        Action::new("equals", "Calculate", Equals),
    ];
    fn apply((n, left): &mut (u8, Option<u8>), key: Key) -> Result<(), &'static str> {
        match key {
            Digit(d) => *n = d,
            Add => *left = Some(*n),
            Equals => *n += left.take().ok_or("choose an operator")?,
        }
        Ok(())
    }
    let mut buttons = (0, None);
    for key in [Digit(2), Add, Digit(4), Equals] {
        apply(&mut buttons, key).unwrap();
    }
    let mut script = (0, None);
    let mut out = Vec::new();
    let input = b"digit-2\nadd\ndigit-4\nequals\n";
    Catalog::new(KEYS)
        .unwrap()
        .run(
            &input[..],
            &mut out,
            &mut script,
            |s| s.0.to_string(),
            apply,
        )
        .unwrap();
    assert_eq!(script, buttons);
    assert_eq!(script.0, 6);
    assert_eq!(out.split(|b| *b == b'\n').count(), 5);
    assert!(out.ends_with(b"{\"ok\":true,\"status\":\"6\"}\n"));
}

#[test]
fn list_status_and_rejections_escape_text_and_do_not_dispatch_builtins() {
    let keys = [Action::new("test", "quote \" and \\ ☕", ())];
    let mut out = Vec::new();
    let mut calls = 0;
    Catalog::new(&keys)
        .unwrap()
        .run(
            &b"list\r\nstatus\ntest\nstatus"[..],
            &mut out,
            &mut calls,
            |_| "x\0\t\n".to_owned(),
            |n, ()| {
                *n += 1;
                Err("bad\r\n\"input\"")
            },
        )
        .unwrap();
    assert_eq!(calls, 1);
    let output = String::from_utf8(out).unwrap();
    assert_eq!(
        output.lines().collect::<Vec<_>>(),
        [
            r#"{"ok":true,"actions":[{"id":"test","description":"quote \" and \\ ☕"}]}"#,
            r#"{"ok":true,"status":"x\u0000\t\n"}"#,
            r#"{"ok":false,"error":"rejected","message":"bad\r\n\"input\""}"#,
            r#"{"ok":true,"status":"x\u0000\t\n"}"#,
        ]
    );
}

#[test]
fn bad_bytes_and_an_oversized_suffix_cannot_execute_or_hide_the_next_command() {
    let limit_id = str::from_utf8(&[b'a'; MAX_LINE_BYTES]).unwrap();
    let keys = [Action::new(limit_id, "", ()), Action::new("tick", "", ())];
    let mut input = format!("{limit_id}\r\n{limit_id}xxxtick\n").into_bytes();
    input.extend_from_slice(b"\xff\ntick extra\n\ntick");
    let mut out = Vec::new();
    let mut n = 0;
    Catalog::new(&keys)
        .unwrap()
        .run(
            BufReader::with_capacity(3, &input[..]),
            &mut out,
            &mut n,
            i32::to_string,
            |n, ()| {
                *n += 1;
                Ok::<_, &'static str>(())
            },
        )
        .unwrap();
    let output = String::from_utf8(out).unwrap();
    let rows: Vec<_> = output.lines().collect();
    assert_eq!(rows.len(), 6);
    assert!(rows[0].contains(r#""status":"1""#));
    assert!(rows[1].contains("line_too_long"));
    assert!(rows[2].contains("invalid_utf8"));
    assert!(rows[3].contains("unknown_action"));
    assert_eq!(rows[3], rows[4]);
    assert!(rows[5].contains(r#""status":"2""#));
    assert_eq!(n, 2);
}

#[test]
fn a_failed_flush_stops_before_the_next_command() {
    struct Closed;
    impl Write for Closed {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    let mut n = 0;
    let err = Catalog::new(&[Action::new("tick", "", ())])
        .unwrap()
        .run(
            &b"tick\ntick\n"[..],
            Closed,
            &mut n,
            i32::to_string,
            |n, ()| {
                *n += 1;
                Ok::<_, &'static str>(())
            },
        )
        .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(n, 1);
}

#[test]
fn text_is_explicit_and_action_replies_are_independent_of_public_status() {
    let actions = [
        Action::text("set", "Set text", true),
        Action::new("read", "Read text", false),
    ];
    let c = Catalog::new(&actions).unwrap();
    assert_eq!(
        c.invoke("set", |_| Ok::<_, ()>(())),
        Err(InvokeError::InvalidArguments)
    );
    let err = c
        .run(
            &b""[..],
            io::sink(),
            &mut (),
            |_| String::new(),
            |_, _| Ok::<_, String>(()),
        )
        .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

    let mut note = String::new();
    let mut out = Vec::new();
    c.run_with_text(
        &b"list\nset\nread x\nset   private  \r\nstatus\nread\nset \nread\n"[..],
        &mut out,
        &mut note,
        |s| format!("{} bytes", s.len()),
        |s, set, text| match (set, text) {
            (true, Some(text)) => {
                *s = text.into();
                Ok("saved".into())
            }
            (false, None) => Ok(s.clone()),
            _ => Err("unexpected dispatch"),
        },
    )
    .unwrap();
    let output = String::from_utf8(out).unwrap();
    let rows: Vec<_> = output.lines().collect();
    assert_eq!(rows.len(), 8);
    assert_eq!(rows[0].matches(r#""argument":"text""#).count(), 1);
    assert!(rows[1].contains("invalid_arguments"));
    assert_eq!(rows[1], rows[2]);
    assert_eq!(rows[3], r#"{"ok":true,"status":"saved"}"#);
    assert_eq!(rows[4], r#"{"ok":true,"status":"11 bytes"}"#);
    assert_eq!(rows[5], r#"{"ok":true,"status":"  private  "}"#);
    assert_eq!(rows[6], rows[3]);
    assert_eq!(rows[7], r#"{"ok":true,"status":""}"#);
    assert!(note.is_empty());
}
