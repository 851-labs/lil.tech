/// Fictional messages shared by the preview and its host (ID, unread, sender).
pub const MESSAGES: [(u8, bool, &str); 4] = [
    (1, true, "a@work.example"),
    (2, true, "b@home.example"),
    (3, false, "c@work.example"),
    (4, true, "d@work.example"),
];
