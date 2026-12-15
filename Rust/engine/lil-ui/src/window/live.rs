//! Opt-in stdio for a running window. The worker owns only the protocol.
//! All model access, including status, stays on the window thread.

use crate::{Action, App, Catalog, Runtime};
use std::{
    io::{self, BufRead, Write},
    sync::mpsc::{self, Receiver, Sender, SyncSender},
    thread,
    time::Duration,
};

struct Call {
    name: &'static str,
    text: Option<String>,
    reply: Sender<Result<String, String>>,
}

pub(super) struct Live(Receiver<Call>);

impl Live {
    pub(super) fn start<A: App>(args: &[&str], wake: fn()) -> Result<Option<Self>, String> {
        let mcp = match args.first() {
            Some(&"--live-cli") => false,
            Some(&"--live-mcp") => true,
            _ => return Ok(None),
        };
        let (send, receive) = mpsc::sync_channel(1);
        // The window must never wait for stdin, even on close. Dropping the
        // receiver also releases a worker waiting for an in-flight reply.
        thread::Builder::new()
            .name("lil-stdio".into())
            .spawn(move || {
                let result = serve::<A>(mcp, send, wake, io::stdin().lock(), io::stdout().lock());
                if let Err(error) = result
                    && error.kind() != io::ErrorKind::BrokenPipe
                {
                    eprintln!("live stdio: {error}");
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Some(Self(receive)))
    }

    /// Never block the event loop. Return true after a successful app action.
    pub(super) fn dispatch<A: App>(
        &self,
        rt: &mut Runtime<A>,
        at: Duration,
        composing: bool,
    ) -> bool {
        let Ok(call) = self.0.try_recv() else {
            return false;
        };
        let result = match call.name {
            "status" => Ok(rt.model().status()),
            _ if composing => Err("Finish composing text before invoking an action.".into()),
            name => rt.invoke(at, name, call.text.as_deref()),
        };
        let changed = call.name != "status" && result.is_ok();
        let _ = call.reply.send(result);
        changed
    }
}

fn serve<A: App>(
    mcp: bool,
    send: SyncSender<Call>,
    wake: impl Fn(),
    input: impl BufRead,
    output: impl Write,
) -> io::Result<()> {
    // Pass stable IDs across the channel. Neither the app nor its typed keys
    // have to be Send or Sync.
    let names: Vec<_> = A::ACTIONS
        .iter()
        .map(|a| Action {
            id: a.id,
            description: a.description,
            key: a.id,
            takes_text: a.takes_text,
        })
        .collect();
    let catalog = Catalog::new(&names).map_err(io::Error::other)?;
    let call = |name, text: Option<&str>| -> Result<String, String> {
        let (reply, result) = mpsc::channel();
        send.send(Call {
            name,
            text: text.map(str::to_owned),
            reply,
        })
        .map_err(|_| "window closed")?;
        wake();
        // Read the next line only after this request has completed.
        result.recv().map_err(|_| "window closed")?
    };
    let status = |_: &()| call("status", None).unwrap_or_else(|e| e);
    let invoke = |_: &mut (), name, text: Option<&str>| call(name, text);
    if mcp {
        catalog.serve_with_text(input, output, &mut (), status, invoke)
    } else {
        catalog.run_with_text(input, output, &mut (), status, invoke)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Ui;
    use std::rc::Rc;

    // Deliberately not Send. Local and remote operations must share this model.
    #[derive(Default)]
    struct Draft(Rc<String>);

    impl App for Draft {
        type Action = bool;
        const ACTIONS: &'static [Action<bool>] = &[
            Action::text("write", "Replace the draft", true),
            Action::new("read", "Read the draft", false),
        ];
        fn view(&self, _: &mut Ui<bool>) {}
        fn update(&mut self, _: bool) -> Result<(), String> {
            Err("expected an explicit request".into())
        }
        fn status(&self) -> String {
            self.0.len().to_string()
        }
        fn invoke(&mut self, write: bool, text: Option<&str>) -> Result<String, String> {
            if write {
                *Rc::make_mut(&mut self.0) = text.unwrap().to_owned();
                Ok(self.status())
            } else {
                Ok(self.0.to_string())
            }
        }
    }

    const WAIT: Duration = Duration::from_secs(3);

    fn script(mcp: bool, bytes: &'static [u8], drive: impl FnOnce(Live, Receiver<()>)) -> String {
        let (tx, rx) = mpsc::sync_channel(1);
        let (wake, ready) = mpsc::channel();
        let (done, output) = mpsc::channel();
        thread::spawn(move || {
            let mut out = Vec::new();
            serve::<Draft>(mcp, tx, || wake.send(()).unwrap(), bytes, &mut out).unwrap();
            done.send(out).unwrap();
        });
        drive(Live(rx), ready);
        String::from_utf8(output.recv_timeout(WAIT).unwrap()).unwrap()
    }

    #[test]
    fn only_explicit_live_flags_connect_stdio() {
        for args in [&[][..], &["--smoke", "100"], &["--mcp"], &["--headless"]] {
            assert!(Live::start::<Draft>(args, || panic!()).unwrap().is_none());
        }
    }

    #[test]
    fn one_call_per_wake_uses_the_window_model_and_respects_marked_text() {
        let mut rt = Runtime::new(Draft::default(), 100., 100.);
        rt.invoke(Duration::ZERO, "write", Some("local")).unwrap();
        let input = b"list\nstatus\nwrite  private \nstatus\nwrite blocked\nread\n";
        let output = script(false, input, |live, ready| {
            for (step, composing) in [false, false, true, true, false].into_iter().enumerate() {
                ready.recv_timeout(WAIT).unwrap();
                assert!(ready.try_recv().is_err());
                let accepted =
                    live.dispatch(&mut rt, Duration::from_millis(step as u64), composing);
                assert_eq!(accepted, matches!(step, 1 | 4));
            }
        });
        assert_eq!(rt.model().0.as_str(), " private ");
        let rows: Vec<_> = output.lines().collect();
        assert_eq!(rows.len(), 6);
        assert!(rows[0].contains(r#""argument":"text""#));
        assert_eq!(rows[1], r#"{"ok":true,"status":"5"}"#);
        assert_eq!(rows[2], r#"{"ok":true,"status":"9"}"#);
        assert_eq!(rows[3], rows[2]);
        assert!(rows[4].contains(r#""error":"rejected""#));
        assert!(rows[5].contains(" private "));
        assert_eq!(output.matches("private").count(), 1);
    }

    #[test]
    fn mcp_negotiation_and_invalid_calls_do_not_touch_the_window() {
        let input = br#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","clientInfo":{"name":"test","version":"1"},"capabilities":{}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"write"}}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"write","arguments":{"text":"a\nb"}}}
"#;
        let mut rt = Runtime::new(Draft::default(), 100., 100.);
        let output = script(true, input, |live, ready| {
            ready.recv_timeout(WAIT).unwrap();
            assert!(live.dispatch(&mut rt, Duration::ZERO, false));
        });
        assert_eq!(rt.model().0.as_str(), "a\nb");
        assert_eq!(output.lines().count(), 3);
        assert!(output.contains(r#""isError":true"#));
        assert!(output.contains(r#""text":"3""#));
    }

    #[test]
    fn closing_with_a_pending_call_releases_the_reader() {
        let output = script(false, b"write pending\n", |live, ready| {
            ready.recv_timeout(WAIT).unwrap();
            drop(live);
        });
        assert!(output.contains(r#""ok":false"#) && output.contains("window closed"));
    }
}
