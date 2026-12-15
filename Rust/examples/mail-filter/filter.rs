// Edit this predicate, then ask the host to reload with the expected IDs.
pub fn matches(unread: bool, sender: &str) -> bool {
    unread && sender.ends_with("@work.example")
}
