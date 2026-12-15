#![cfg(feature = "mcp")]

use lil_actions::{Action, Catalog, MAX_MCP_BYTES};
use std::io::{self, BufReader};

const INIT: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#;
const READY: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
const TICK: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"tick"}}"#;

fn run(input: &[u8]) -> (i32, Vec<String>) {
    let mut n = 0;
    let mut output = Vec::new();
    Catalog::new(&[Action::new("tick", "Tick", 1)])
        .unwrap()
        .serve(
            BufReader::with_capacity(7, input),
            &mut output,
            &mut n,
            i32::to_string,
            |n, key| {
                *n += key;
                Ok::<_, String>(())
            },
        )
        .unwrap();
    (
        n,
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect(),
    )
}

#[test]
fn the_handshake_precedes_dispatch_and_notifications_never_call_tools() {
    let input = [
        READY, TICK,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        INIT, TICK, READY,
        r#"{"jsonrpc":"2.0","method":"tools/call","params":{"name":"tick"}}"#,
        r#"{"jsonrpc":"2.0","id":-2,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":"list\n1","method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"tick","arguments":{"text":"extra"}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"other"}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"other"}"#,
        TICK,
    ].join("\n");
    let (n, rows) = run(input.as_bytes());
    assert_eq!(n, 1);
    assert_eq!(rows.len(), 10);
    for i in [0, 1, 3] {
        assert!(rows[i].contains(r#""code":-32602"#));
    }
    assert!(rows[2].contains(r#""protocolVersion":"2025-11-25""#));
    assert_eq!(rows[4], r#"{"jsonrpc":"2.0","id":-2,"result":{}}"#);
    assert!(rows[5].contains(r#""id":"list\n1""#));
    assert!(rows[5].contains(r#""name":"tick""#));
    assert!(rows[5].contains(r#""name":"status""#));
    assert!(rows[6].contains(r#""isError":true"#));
    assert!(rows[7].contains(r#""code":-32602"#));
    assert!(rows[8].contains(r#""code":-32601"#));
    assert!(rows[9].contains(r#""text":"1""#));
}

#[test]
fn unknown_names_remain_protocol_errors_even_with_unrecognized_arguments() {
    let input = [
        INIT, READY,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"missing","arguments":{"note":"private"}}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"missing","arguments":{"text":0}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"tick","arguments":{"note":"private"}}}"#,
        TICK,
    ].join("\n");
    let (n, rows) = run(input.as_bytes());
    assert_eq!(n, 1);
    assert_eq!(rows.len(), 5);
    assert!(rows[1..3].iter().all(|r| r.contains(r#""code":-32602"#)));
    assert!(rows[3].contains(r#""isError":true"#));
    assert!(rows[4].contains(r#""text":"1""#));
    assert!(rows.iter().all(|r| !r.contains("private")));
}

#[test]
fn malformed_frames_and_oversized_suffixes_do_not_dispatch_or_desync() {
    let mut input = format!("{INIT}\n{READY}\n").into_bytes();
    input.extend_from_slice(b"\xff\n");
    for bad in [
        TICK.replace(r#""id":1"#, r#""id":null"#),
        TICK.replace(r#""id":1"#, r#""id":1.2"#),
        TICK.replace(r#""id":1"#, r#""id":1,"id":2"#),
        TICK.replace(r#""name":"tick""#, r#""name":"tick","arguments":[]"#),
        format!("{TICK} trailing"),
        format!("{}{TICK}", " ".repeat(MAX_MCP_BYTES + 12)),
    ] {
        input.extend_from_slice(bad.as_bytes());
        input.push(b'\n');
    }
    input.resize(input.len() + MAX_MCP_BYTES - TICK.len(), b' ');
    input.extend_from_slice(format!("{TICK}\r\n").as_bytes());
    let (n, rows) = run(&input);
    assert_eq!(n, 1);
    assert_eq!(rows.len(), 9);
    assert!(rows[1..8].iter().all(|row| row.contains(r#""error":"#)));
    assert!(rows[8].contains(r#""text":"1""#));
}

#[test]
fn text_tools_validate_payloads_and_keep_contents_out_of_status() {
    let input = [INIT, READY,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"edit","arguments":{"text":"\uD83D\uDE00\n\""}}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"edit","arguments":{"text":"oops","unknown":1}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"edit","arguments":{"text":true}}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"edit"}} "#,
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"edit","arguments":{"text":""}}}"#,
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"status"}}"#,
        r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"read","arguments":{}}}"#,
    ].join("\n");
    let mut output = Vec::new();
    let mut note = String::new();
    Catalog::new(&[
        Action::text("edit", "Edit note", true),
        Action::new("read", "Read note", false),
    ])
    .unwrap()
    .serve_with_text(
        input.as_bytes(),
        &mut output,
        &mut note,
        |_| "private".into(),
        |note, edit, text| match (edit, text) {
            (true, Some("")) => Err("empty\nnote"),
            (true, Some(text)) => {
                *note = text.into();
                Ok("saved".into())
            }
            (false, None) => Ok(note.clone()),
            _ => panic!("invalid arguments reached handler"),
        },
    )
    .unwrap();
    assert_eq!(note, "😀\n\"");
    let output = String::from_utf8(output).unwrap();
    let rows: Vec<_> = output.lines().collect();
    assert_eq!(rows.len(), 9);
    assert!(rows[1].contains(r#""properties":{"text":{"type":"string"}},"required":["text"],"additionalProperties":false"#));
    assert!(rows[2].contains(r#""text":"saved""#));
    assert!(
        rows[3..7]
            .iter()
            .all(|line| line.contains(r#""isError":true"#))
    );
    assert!(rows[6].contains(r#""text":"empty\nnote""#));
    assert!(rows[7].contains(r#""text":"private""#));
    assert!(rows[8].contains(r#""text":"😀\n\"""#));
    assert_eq!(output.matches('😀').count(), 1);
}

#[test]
fn modern_requests_must_carry_their_own_metadata() {
    let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
    let tick = TICK.replace(r#""name":"tick""#, &format!(r#""name":"tick",{meta}"#));
    let discover =
        format!(r#"{{"jsonrpc":"2.0","method":"server/discover","id":"d","params":{{{meta}}}}}"#);
    let input = [
        discover,
        tick.replace("2026-07-28", "2099-11-01"),
        tick.replace("clientCapabilities", "other"),
        tick,
        TICK.into(),
    ]
    .join("\n");
    let (n, rows) = run(input.as_bytes());
    assert_eq!(n, 1);
    assert_eq!(rows.len(), 5);
    assert!(rows[0].contains(r#""supportedVersions":["2026-07-28""#));
    assert!(rows[1].contains(r#""code":-32022"#));
    assert!(rows[2].contains(r#""code":-32602"#));
    assert!(rows[3].contains(r#""resultType":"complete""#));
    assert!(rows[3].contains(r#""text":"1""#));
    assert!(rows[4].contains(r#""code":-32602"#));
}

#[test]
fn adapters_reject_incompatible_catalogs_before_reading() {
    let long = str::from_utf8(&[b'a'; 129]).unwrap();
    for action in [Action::new(long, "", ()), Action::text("edit", "", ())] {
        let result = Catalog::new(&[action]).unwrap().serve(
            io::empty(),
            io::sink(),
            &mut (),
            |_| String::new(),
            |_, _| Ok::<_, String>(()),
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }
}
