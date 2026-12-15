// Save to refresh the mail pane. The terminal example waits for a reload command.
pub fn matches(unread: bool, sender: &str) -> bool {
    unread && sender.ends_with("@work.example")
}
