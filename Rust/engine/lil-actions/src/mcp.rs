//! Optional MCP stdio tools. The app chooses its catalog and owns its state.

mod json;

use std::fmt::Display;
use std::io::{self, BufRead, Write};

use crate::headless::{Json, read_line};
use crate::{Catalog, InvokeError};
use json::{Object, Value};

/// Maximum bytes per MCP request, including JSON escaping but excluding LF or CRLF.
pub const MAX_MCP_BYTES: usize = 64 * 1024;

const SERVER: &str = concat!(
    r#"{"name":"lil-actions","version":""#,
    env!("CARGO_PKG_VERSION"),
    r#""}"#
);
const VERSIONS: &str = r#"["2026-07-28","2025-11-25","2025-06-18"]"#;
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPS_KEY: &str = "io.modelcontextprotocol/clientCapabilities";

#[derive(PartialEq)]
enum Legacy {
    New,
    Initializing,
    Ready,
}

impl<K: Copy> Catalog<'_, K> {
    /// Run [Self::serve] on standard input and output. Reserve stdout for MCP.
    pub fn mcp<S, E: Display>(
        &self,
        state: &mut S,
        status: impl Fn(&S) -> String,
        apply: impl FnMut(&mut S, K) -> Result<(), E>,
    ) -> io::Result<()> {
        self.serve(
            io::stdin().lock(),
            io::stdout().lock(),
            state,
            status,
            apply,
        )
    }

    /// Serve one tool per catalog action plus a read-only status tool.
    /// Successful calls return the current status as text. Enable the mcp
    /// feature to use this adapter. See [Self::serve_with_text] for limits.
    pub fn serve<S, E: Display>(
        &self,
        input: impl BufRead,
        output: impl Write,
        state: &mut S,
        status: impl Fn(&S) -> String,
        mut apply: impl FnMut(&mut S, K) -> Result<(), E>,
    ) -> io::Result<()> {
        self.require_plain()?;
        self.serve_with_text(input, output, state, &status, |state, key, _| {
            apply(state, key).map(|()| status(state))
        })
    }

    /// Run [Self::serve_with_text] on standard input and output.
    pub fn mcp_with_text<S, E: Display>(
        &self,
        state: &mut S,
        status: impl Fn(&S) -> String,
        apply: impl FnMut(&mut S, K, Option<&str>) -> Result<String, E>,
    ) -> io::Result<()> {
        self.serve_with_text(
            io::stdin().lock(),
            io::stdout().lock(),
            state,
            status,
            apply,
        )
    }

    /// Serve MCP tools until EOF. Accept the 2025 initialization handshake
    /// or 2026-07-28 per-request metadata. Limit each line to [MAX_MCP_BYTES]
    /// and nesting to 32 levels. Tool names must fit 128 ASCII characters.
    ///
    /// Text actions require exactly one string field named text. JSON escapes
    /// allow embedded newlines. An action's own reply or rejection becomes
    /// its text content. Only the status tool invokes the status function.
    pub fn serve_with_text<S, E: Display>(
        &self,
        mut input: impl BufRead,
        mut output: impl Write,
        state: &mut S,
        status: impl Fn(&S) -> String,
        mut apply: impl FnMut(&mut S, K, Option<&str>) -> Result<String, E>,
    ) -> io::Result<()> {
        if self.actions().iter().any(|a| a.id.len() > 128) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "MCP tool name exceeds 128 bytes",
            ));
        }
        let mut legacy = Legacy::New;
        let mut bytes = Vec::new();
        while let Some(body) = read_line(&mut input, &mut bytes, MAX_MCP_BYTES)? {
            let reply = self.respond(body, &mut legacy, |name, text| match (name, text) {
                ("status", None) => Ok(status(state)),
                ("status", Some(_)) => Err(InvokeError::InvalidArguments),
                _ => self.invoke_with_text(name, text, |key, text| apply(state, key, text)),
            });
            if let Some(reply) = reply {
                writeln!(output, "{reply}")?;
                output.flush()?;
            }
        }
        Ok(())
    }

    fn respond<E: Display>(
        &self,
        body: &[u8],
        legacy: &mut Legacy,
        call: impl FnOnce(&str, Option<&str>) -> Result<String, InvokeError<E>>,
    ) -> Option<String> {
        if body.len() > MAX_MCP_BYTES {
            return error("null", -32700, "Request exceeds line limit");
        }
        let Some(value) = json::parse(body) else {
            return error("null", -32700, "Parse error");
        };
        let Some(req) = value.object() else {
            return error("null", -32600, "Invalid Request");
        };
        let Some(method) = req.get("method").and_then(Value::text) else {
            return error("null", -32600, "Invalid Request");
        };
        if req.get("jsonrpc").and_then(Value::text) != Some("2.0")
            || req.contains_key("result")
            || req.contains_key("error")
        {
            return error("null", -32600, "Invalid Request");
        }
        let empty = Object::new();
        let params = req.get("params").map_or(Some(&empty), Value::object);
        let meta = params.and_then(|p| p.get("_meta").map_or(Some(&empty), Value::object));
        let id = match req.get("id") {
            Some(Value::Integer(n)) => n.clone(),
            Some(Value::Text(s)) => Json(s).to_string(),
            Some(_) => return error("null", -32600, "Invalid Request"),
            None => {
                if method == "notifications/initialized"
                    && *legacy == Legacy::Initializing
                    && meta.is_some()
                {
                    *legacy = Legacy::Ready;
                }
                return None;
            }
        };
        let invalid = || error(&id, -32602, "Invalid params");
        let (Some(params), Some(meta)) = (params, meta) else {
            return invalid();
        };

        let modern = meta.contains_key(VERSION_KEY) || meta.contains_key(CAPS_KEY);
        if modern {
            let Some(version) = meta.get(VERSION_KEY).and_then(Value::text) else {
                return invalid();
            };
            if version != "2026-07-28" {
                return Some(format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32022,"message":"Unsupported protocol version","data":{{"supported":{VERSIONS},"requested":{}}}}}}}"#,
                    Json(version)
                ));
            }
            if meta.get(CAPS_KEY).and_then(Value::object).is_none() {
                return invalid();
            }
        }

        let fields = match method {
            "initialize" if !modern && *legacy == Legacy::New => {
                let Some(fields) = initialize(params) else {
                    return invalid();
                };
                *legacy = Legacy::Initializing;
                fields
            }
            "ping" => String::new(),
            _ if !modern && *legacy != Legacy::Ready => return invalid(),
            "server/discover" if modern => {
                format!(r#""supportedVersions":{VERSIONS},"capabilities":{{"tools":{{}}}}"#)
            }
            "tools/list" if !params.contains_key("cursor") => self.tools(),
            "tools/list" => return invalid(),
            "tools/call" => match tool_result(self, params, call) {
                Ok(fields) => fields,
                Err(message) => return error(&id, -32602, message),
            },
            _ => return error(&id, -32601, "Method not found"),
        };
        let fields = if modern {
            let comma = if fields.is_empty() { "" } else { "," };
            format!(
                r#""resultType":"complete","_meta":{{"io.modelcontextprotocol/serverInfo":{SERVER}}}{comma}{fields}"#
            )
        } else {
            fields
        };
        Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id},"result":{{{fields}}}}}"#
        ))
    }

    fn tools(&self) -> String {
        let tools = self.actions().iter()
            .map(|a| (a.id, a.description, a.takes_text))
            .chain([("status", "Read current status", false)])
            .map(|(id, description, takes_text)| {
                let props = if takes_text {
                    r#""properties":{"text":{"type":"string"}},"required":["text"]"#
                } else {
                    r#""properties":{}"#
                };
                format!(r#"{{"name":{},"description":{},"inputSchema":{{"type":"object",{props},"additionalProperties":false}}}}"#, Json(id), Json(description))
            })
            .collect::<Vec<_>>().join(",");
        format!(r#""tools":[{tools}]"#)
    }
}

fn initialize(params: &Object) -> Option<String> {
    let requested = params.get("protocolVersion")?.text()?;
    params.get("capabilities")?.object()?;
    let info = params.get("clientInfo")?.object()?;
    info.get("name")?.text()?;
    info.get("version")?.text()?;
    let version = if requested == "2025-06-18" {
        requested
    } else {
        "2025-11-25"
    };
    Some(format!(
        r#""protocolVersion":"{version}","capabilities":{{"tools":{{}}}},"serverInfo":{SERVER}"#
    ))
}

// Malformed requests get protocol errors. Invalid tool inputs and app
// rejections return tool content so the caller can correct the arguments.
fn tool_result<K: Copy, E: Display>(
    catalog: &Catalog<'_, K>,
    params: &Object,
    call: impl FnOnce(&str, Option<&str>) -> Result<String, InvokeError<E>>,
) -> Result<String, &'static str> {
    let name = params
        .get("name")
        .and_then(Value::text)
        .ok_or("Invalid tool name")?;
    let empty = Object::new();
    let args = params
        .get("arguments")
        .map_or(Some(&empty), Value::object)
        .ok_or("Invalid arguments object")?;
    let result = if args.is_empty() {
        call(name, None)
    } else if args.len() == 1
        && let Some(text) = args.get("text").and_then(Value::text)
    {
        call(name, Some(text))
    } else if name != "status" && catalog.resolve(name).is_none() {
        // A malformed argument bypasses the handler's usual name lookup.
        Err(InvokeError::UnknownAction)
    } else {
        Err(InvokeError::InvalidArguments)
    };
    let (failed, message) = match result {
        Ok(message) => (false, message),
        Err(InvokeError::UnknownAction) => return Err("Unknown tool"),
        Err(error) => (true, error.to_string()),
    };
    Ok(format!(
        r#""content":[{{"type":"text","text":{}}}],"isError":{failed}"#,
        Json(&message)
    ))
}

fn error(id: &str, code: i32, message: &str) -> Option<String> {
    Some(format!(
        r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":{code},"message":{}}}}}"#,
        Json(message)
    ))
}
