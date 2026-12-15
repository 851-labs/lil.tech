use std::fmt::{self, Display};
use std::io::{self, BufRead, Read, Write};

use crate::{Catalog, InvokeError};

/// Maximum input bytes per command, excluding LF or CRLF.
pub const MAX_LINE_BYTES: usize = 4096;

impl<K: Copy> Catalog<'_, K> {
    /// Run the [line protocol](Self::run) on standard input and output.
    pub fn stdio<S, E: Display>(
        &self,
        state: &mut S,
        status: impl Fn(&S) -> String,
        apply: impl FnMut(&mut S, K) -> Result<(), E>,
    ) -> io::Result<()> {
        self.run(
            io::stdin().lock(),
            io::stdout().lock(),
            state,
            status,
            apply,
        )
    }

    /// Read one exact UTF-8 command per line until EOF. Each reply is a flushed
    /// JSON object. The final command may omit the line ending.
    ///
    /// - list returns the action IDs and descriptions in registration order.
    /// - status and successful actions return the current status as a string.
    /// - Invalid input and rejected actions return an error code and message.
    ///
    /// Only I/O failures stop the loop. Status and rejection messages are public
    /// to the caller. The handler owns state changes, including on rejection.
    pub fn run<S, E: Display>(
        &self,
        mut input: impl BufRead,
        mut output: impl Write,
        state: &mut S,
        status: impl Fn(&S) -> String,
        mut apply: impl FnMut(&mut S, K) -> Result<(), E>,
    ) -> io::Result<()> {
        let mut bytes = Vec::new();
        loop {
            bytes.clear();
            // Leave room for CRLF and consume the entire tail of an oversized
            // line so a suffix can never become a second command.
            let mut line = input.by_ref().take((MAX_LINE_BYTES + 2) as u64);
            if line.read_until(b'\n', &mut bytes)? == 0 {
                return Ok(());
            }
            let body = if let Some(body) = bytes.strip_suffix(b"\n") {
                body.strip_suffix(b"\r").unwrap_or(body)
            } else {
                if line.limit() == 0 {
                    input.skip_until(b'\n')?;
                }
                bytes.as_slice()
            };

            match std::str::from_utf8(body) {
                _ if body.len() > MAX_LINE_BYTES => error(
                    &mut output,
                    "line_too_long",
                    "command exceeds the line limit",
                )?,
                Err(_) => error(&mut output, "invalid_utf8", "expected a UTF-8 command")?,
                Ok("list") => self.list(&mut output)?,
                Ok(id) => {
                    let result = if id == "status" {
                        Ok(())
                    } else {
                        self.invoke(id, |key| apply(state, key))
                    };
                    match result {
                        Ok(()) => {
                            writeln!(output, r#"{{"ok":true,"status":{}}}"#, Json(&status(state)))?
                        }
                        Err(InvokeError::UnknownAction) => {
                            error(&mut output, "unknown_action", "unknown action")?
                        }
                        Err(InvokeError::Rejected(e)) => {
                            error(&mut output, "rejected", &e.to_string())?
                        }
                    }
                }
            }
            output.flush()?;
        }
    }

    fn list(&self, output: &mut impl Write) -> io::Result<()> {
        write!(output, r#"{{"ok":true,"actions":["#)?;
        for (i, action) in self.actions().iter().enumerate() {
            if i != 0 {
                write!(output, ",")?;
            }
            write!(
                output,
                r#"{{"id":{},"description":{}}}"#,
                Json(action.id),
                Json(action.description)
            )?;
        }
        writeln!(output, "]}}")
    }
}

fn error(output: &mut impl Write, code: &str, message: &str) -> io::Result<()> {
    writeln!(
        output,
        r#"{{"ok":false,"error":"{code}","message":{}}}"#,
        Json(message)
    )
}

// Quote application text without interpreting it as JSON or allowing extra lines.
struct Json<'a>(&'a str);

impl Display for Json<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use fmt::Write;
        f.write_char('"')?;
        for ch in self.0.chars() {
            match ch {
                '"' => f.write_str("\\\"")?,
                '\\' => f.write_str("\\\\")?,
                '\n' => f.write_str("\\n")?,
                '\r' => f.write_str("\\r")?,
                '\t' => f.write_str("\\t")?,
                '\0'..='\x1f' => write!(f, "\\u{:04x}", ch as u32)?,
                _ => f.write_char(ch)?,
            }
        }
        f.write_char('"')
    }
}
