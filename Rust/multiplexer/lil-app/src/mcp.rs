//! Only `lil --mcp PATH [--mail]` enters this stdio loop. The bridge shares the CLI's
//! socket client. The workspace and its actions stay in the running app.

use std::{io, path::Path};

/// CLI exit status follows the same top-level JSON boolean as MCP's isError.
#[cfg(target_os = "macos")]
pub fn reply_ok(reply: &str) -> bool {
    unsafe extern "C" {
        fn lil_workspace_reply_ok(bytes: *const u8, len: usize) -> bool;
    }
    // SAFETY: Foundation reads exactly this UTF-8 slice during the call.
    unsafe { lil_workspace_reply_ok(reply.as_ptr(), reply.len()) }
}

// Other Unix builds have no Foundation. Keep accepting lil's canonical wire format.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn reply_ok(reply: &str) -> bool {
    reply == r#"{"ok":true}"# || reply.starts_with(r#"{"ok":true,"#)
}

#[cfg(not(target_os = "macos"))]
pub fn serve(_: &Path, _: bool) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "MCP requires macOS",
    ))
}

#[cfg(target_os = "macos")]
pub fn serve(path: &Path, _mail: bool) -> io::Result<()> {
    use lil_session::catalog::{Argument, OPERATIONS};
    use std::ffi::{CStr, CString, c_char, c_int, c_void};

    #[repr(C)]
    struct Tool {
        verb: *const c_char,
        description: *const c_char,
        argument: *const c_char,
        read_only: bool,
        destructive: bool,
    }

    type Request = unsafe extern "C" fn(*mut c_void, *const c_char) -> *const c_char;
    unsafe extern "C" {
        fn lil_mcp_serve(
            client: *mut c_void,
            request: Request,
            tools: *const Tool,
            count: usize,
            mail_count: usize,
        ) -> c_int;
    }

    struct Client<'a> {
        path: &'a Path,
        reply: CString,
    }

    unsafe extern "C" fn request(client: *mut c_void, command: *const c_char) -> *const c_char {
        // SAFETY: mcp.m calls us synchronously with our own client and a
        // NUL-terminated command. It copies the reply before the next call.
        let client = unsafe { &mut *client.cast::<Client<'_>>() };
        let Ok(command) = unsafe { CStr::from_ptr(command) }.to_str() else {
            return std::ptr::null();
        };
        let Ok(reply) = crate::ipc::request(client.path, command) else {
            return std::ptr::null();
        };
        client.reply = CString::new(reply).unwrap_or_default();
        client.reply.as_ptr()
    }

    let mut client = Client {
        path,
        reply: CString::default(),
    };
    let mut strings = Vec::new();
    for op in OPERATIONS {
        let argument = match op.argument() {
            Argument::None => String::new(),
            Argument::Id => "id".into(),
            Argument::Direction(choices) => choices.join(" "),
        };
        strings.push((
            CString::new(op.verb)?,
            CString::new(op.description)?,
            CString::new(argument)?,
            op.read_only(),
            op.destructive(),
        ));
    }
    #[cfg(feature = "mail-demo")]
    if _mail {
        use crate::mail::Operation;
        for op in crate::mail::OPERATIONS {
            strings.push((
                CString::new(op.verb())?,
                CString::new(op.description())?,
                CString::new(if op.takes_id() { "id" } else { "" })?,
                *op == Operation::Status,
                *op == Operation::Rollback,
            ));
        }
    }
    let tools: Vec<_> = strings
        .iter()
        .map(|(verb, desc, arg, read_only, destructive)| Tool {
            verb: verb.as_ptr(),
            description: desc.as_ptr(),
            argument: arg.as_ptr(),
            read_only: *read_only,
            destructive: *destructive,
        })
        .collect();
    // SAFETY: Client, tools and their strings stay alive for the blocking call.
    // The adapter calls request serially and never retains the callback.
    match unsafe {
        lil_mcp_serve(
            (&raw mut client).cast(),
            request,
            tools.as_ptr(),
            OPERATIONS.len(),
            tools.len() - OPERATIONS.len(),
        )
    } {
        0 => Ok(()),
        errno => Err(io::Error::from_raw_os_error(errno)),
    }
}
