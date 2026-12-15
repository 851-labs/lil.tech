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
    /// Catalogs with text actions must use [Self::run_with_text].
    /// Only I/O failures stop the loop. Status and rejection messages are public
    /// to the caller. The handler owns state changes, including on rejection.
    pub fn run<S, E: Display>(
        &self,
        input: impl BufRead,
        output: impl Write,
        state: &mut S,
        status: impl Fn(&S) -> String,
        mut apply: impl FnMut(&mut S, K) -> Result<(), E>,
    ) -> io::Result<()> {
        self.require_plain()?;
        self.run_with_text(input, output, state, &status, |state, key, _| {
            apply(state, key).map(|()| status(state))
        })
    }

    /// Run [Self::run_with_text] on standard input and output.
    pub fn stdio_with_text<S, E: Display>(
        &self,
        state: &mut S,
        status: impl Fn(&S) -> String,
        apply: impl FnMut(&mut S, K, Option<&str>) -> Result<String, E>,
    ) -> io::Result<()> {
        self.run_with_text(
            io::stdin().lock(),
            io::stdout().lock(),
            state,
            status,
            apply,
        )
    }

    /// Like [Self::run], accepting one literal space after a text action ID.
    /// The rest of the line is its exact argument, including any further spaces.
    /// No escape processing or embedded line feeds. The entire command must fit
    /// [MAX_LINE_BYTES] bytes before its LF or CRLF.
    ///
    /// Successful actions return the handler's own string in the status field.
    /// Only the explicit status command calls the separate status function.
    pub fn run_with_text<S, E: Display>(
        &self,
        mut input: impl BufRead,
        mut output: impl Write,
        state: &mut S,
        status: impl Fn(&S) -> String,
        mut apply: impl FnMut(&mut S, K, Option<&str>) -> Result<String, E>,
    ) -> io::Result<()> {
        let accepts_text = self.actions().iter().any(|a| a.takes_text);
        let mut bytes = Vec::new();
        while let Some(body) = read_line(&mut input, &mut bytes, MAX_LINE_BYTES)? {
            match std::str::from_utf8(body) {
                _ if body.len() > MAX_LINE_BYTES => error(
                    &mut output,
                    "line_too_long",
                    "command exceeds the line limit",
                )?,
                Err(_) => error(&mut output, "invalid_utf8", "expected a UTF-8 command")?,
                Ok("list") => self.list(&mut output)?,
                Ok(line) => {
                    let result = if line == "status" {
                        Ok(status(state))
                    } else {
                        let (id, text) = match line.split_once(' ') {
                            Some((id, text)) if accepts_text => (id, Some(text)),
                            _ => (line, None),
                        };
                        self.invoke_with_text(id, text, |key, text| apply(state, key, text))
                    };
                    match result {
                        Ok(reply) => {
                            writeln!(output, r#"{{"ok":true,"status":{}}}"#, Json(&reply))?
                        }
                        Err(InvokeError::UnknownAction) => {
                            error(&mut output, "unknown_action", "unknown action")?
                        }
                        Err(e @ InvokeError::InvalidArguments) => {
                            error(&mut output, "invalid_arguments", &e.to_string())?
                        }
                        Err(InvokeError::Rejected(e)) => {
                            error(&mut output, "rejected", &e.to_string())?
                        }
                    }
                }
            }
            output.flush()?;
        }
        Ok(())
    }

    fn list(&self, output: &mut impl Write) -> io::Result<()> {
        write!(output, r#"{{"ok":true,"actions":["#)?;
        for (i, action) in self.actions().iter().enumerate() {
            if i != 0 {
                write!(output, ",")?;
            }
            write!(
                output,
                r#"{{"id":{},"description":{}{}}}"#,
                Json(action.id),
                Json(action.description),
                if action.takes_text {
                    r#","argument":"text""#
                } else {
                    ""
                }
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
pub(crate) struct Json<'a>(pub(crate) &'a str);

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

// Reserve room for CRLF. Discard the tail of an oversized line so its suffix
// can never execute as a second command. Callers check the returned length.
pub(crate) fn read_line<'a>(
    input: &mut impl BufRead,
    bytes: &'a mut Vec<u8>,
    limit: usize,
) -> io::Result<Option<&'a [u8]>> {
    bytes.clear();
    let mut line = input.by_ref().take((limit + 2) as u64);
    if line.read_until(b'\n', bytes)? == 0 {
        return Ok(None);
    }
    if let Some(body) = bytes.strip_suffix(b"\n") {
        return Ok(Some(body.strip_suffix(b"\r").unwrap_or(body)));
    }
    if line.limit() == 0 {
        input.skip_until(b'\n')?;
    }
    Ok(Some(bytes))
}
