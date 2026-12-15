use lil_notes::Notes;
use lil_ui::Window;

fn main() -> Result<(), String> {
    Window::new("Notes", 824., 544.)
        .min_size(558., 392.)
        .system_style()
        .run(Notes::default())
}
