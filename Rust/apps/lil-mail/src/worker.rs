// Compiled in a fresh directory with the requested snapshot and fictional messages.
use std::io::{self, Write};

mod messages;

mod filter {
    include!("filter.rs");
}

fn main() -> io::Result<()> {
    // A leading zero distinguishes an empty result from a missing reply.
    let mut reply = vec![0];
    for (id, unread, sender) in messages::MESSAGES {
        if filter::matches(unread, sender) {
            reply.push(id);
        }
    }
    io::stdout().write_all(&reply)
}
