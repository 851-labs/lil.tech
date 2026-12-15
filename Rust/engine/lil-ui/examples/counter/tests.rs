use super::*;
use lil_ui::{Catalog, Event, Input, Runtime};
use std::time::Duration;

#[test]
fn every_entry_point_adds_one() {
    let start = || Runtime::new(Counter(0), 320., 272.);
    let now = Duration::ZERO;

    let mut click = start();
    let button = click.bounds(ADD_BUTTON).unwrap();
    let x = button.x + button.w / 2.;
    let y = button.y + button.h / 2.;
    click.input(now, Event::Input(Input::Press { x, y }));
    click.input(now, Event::Input(Input::Release { x, y }));

    let mut key = start();
    key.input(now, Event::Key(KeyPress::new(Key::Space)));

    let actions = Catalog::new(Counter::ACTIONS).unwrap();
    let (status, invoke) = (Counter::status, Counter::invoke);
    let mut replies = Vec::new();
    let mut cli = Counter(0);
    actions
        .run_with_text("add\n".as_bytes(), &mut replies, &mut cli, status, invoke)
        .unwrap();

    let mut mcp = Counter(0);
    let request = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"add","#,
        r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","#,
        r#""io.modelcontextprotocol/clientCapabilities":{}}}}"#
    );
    actions
        .serve_with_text(request.as_bytes(), &mut replies, &mut mcp, status, invoke)
        .unwrap();

    for model in [click.model(), key.model(), &cli, &mcp] {
        assert_eq!(model.status(), "1");
    }
    let replies = String::from_utf8(replies).unwrap();
    assert!(replies.contains(r#""status":"1""#));
    assert!(replies.contains(r#""text":"1""#));
}
