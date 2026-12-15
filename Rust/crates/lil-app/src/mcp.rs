//! Only `lil --mcp PATH` enters this stdio loop. The bridge shares the CLI's
//! socket client. The workspace and its actions stay in the running app.

use std::{io, path::Path};

#[cfg(not(target_os = "macos"))]
pub fn serve(_: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "MCP requires macOS",
    ))
}

#[cfg(target_os = "macos")]
pub fn serve(path: &Path) -> io::Result<()> {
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
        ));
    }
    let tools: Vec<_> = OPERATIONS
        .iter()
        .zip(&strings)
        .map(|(op, (verb, desc, arg))| Tool {
            verb: verb.as_ptr(),
            description: desc.as_ptr(),
            argument: arg.as_ptr(),
            read_only: op.read_only(),
            destructive: op.destructive(),
        })
        .collect();
    // SAFETY: Client, tools and their strings stay alive for the blocking call.
    // The adapter calls request serially and never retains the callback.
    match unsafe {
        lil_mcp_serve(
            (&raw mut client).cast(),
            request,
            tools.as_ptr(),
            tools.len(),
        )
    } {
        0 => Ok(()),
        errno => Err(io::Error::from_raw_os_error(errno)),
    }
}
