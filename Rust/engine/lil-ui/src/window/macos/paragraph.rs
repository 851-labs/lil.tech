//! Wrap text with Core Text when no native editor is drawing the document.
use crate::{Align, Color, Rect, Scene};
use lil_macos::Paragraph;

pub(super) fn paint(
    scene: &mut Scene,
    area: Rect,
    text: &str,
    size: f32,
    color: Color,
    line_height: f32,
) {
    let Some(paragraph) = Paragraph::new(text, area.w, size, false, line_height) else {
        return;
    };
    for line in paragraph.lines() {
        if line.bounds.bottom() > area.h {
            break;
        }
        scene.text(
            line.bounds.translated(area.x, area.y),
            &text[line.bytes.clone()],
            size,
            color,
            false,
            Align::Left,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Command, Text};
    use crate::{App, Runtime, Ui};
    use std::time::Duration;

    struct Editor(&'static str);

    impl App for Editor {
        type Action = ();

        fn update(&mut self, _: ()) -> Result<(), String> {
            Ok(())
        }

        fn view(&self, ui: &mut Ui<()>) {
            ui.editor(1, ui.bounds(), self.0, "Write a note");
        }
    }

    fn lines(scene: &Scene) -> Vec<&Text> {
        scene
            .commands()
            .iter()
            .filter_map(|command| match command {
                Command::Text(text) => Some(text),
                _ => None,
            })
            .collect()
    }

    fn preview(rt: &mut Runtime<Editor>) -> Scene {
        rt.draw_with(
            Duration::ZERO,
            crate::DrawOptions {
                paragraph: Some(&mut paint),
                ..Default::default()
            },
        )
    }

    #[test]
    fn preview_wraps_complete_words_without_changing_the_portable_scene() {
        let text = "Please review it.";
        let layout = Paragraph::new(text, 500., 16., false, 22.).unwrap();
        let threshold = layout.range_bounds(0.."Please review".len())[0]
            .right()
            .ceil();
        let mut rt = Runtime::new(Editor(text), 40. + threshold - 1., 120.);
        let portable = rt.draw(Duration::ZERO);
        assert_eq!(lines(&portable)[0].text, text);
        let scene = preview(&mut rt);
        let rows = lines(&scene);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].text.trim_end(), "Please");
        assert_eq!(rows[1].text, "review it.");
        assert_eq!(rt.draw(Duration::ZERO), portable);
    }

    #[test]
    fn narrow_columns_preserve_clusters_and_hard_breaks() {
        let mut rt = Runtime::new(
            Editor("a\u{301}👩🏽‍💻\n\nA\r\nB\rC\u{2028}D\u{2029}終"),
            40.5,
            240.,
        );
        let scene = preview(&mut rt);
        let rows = lines(&scene);
        let parts: Vec<_> = rows.iter().map(|row| row.text.as_str()).collect();
        assert_eq!(parts, ["a\u{301}", "👩🏽‍💻", "A", "B", "C", "D", "終"]);
        for (row, index) in rows.iter().zip([0., 1., 3., 4., 5., 6., 7.]) {
            assert_eq!(row.bounds.w, 0.5);
            assert_eq!(row.bounds.y, 16. + index * row.bounds.h);
        }
    }

    #[test]
    fn keeps_indentation_and_applies_the_parent_clip_without_moving_lines() {
        let mut scene = Scene::new(Rect::new(0., 0., 240., 120.));
        let area = Rect::new(10., 10., 180., 59.);
        let clip = Rect::new(31., 20., 40., 56.);
        scene.with_clip(clip, |scene| {
            paint(
                scene,
                area,
                "  first  \n   second\nthird",
                16.,
                Color::rgb(0xffffff),
                20.,
            );
        });
        let rows = lines(&scene);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].text, "  first  ");
        assert_eq!(rows[1].text, "   second");
        for row in rows {
            assert_eq!(row.bounds.x, area.x);
            assert!(row.bounds.bottom() <= area.bottom());
            assert_eq!(Some(row.clip), row.bounds.intersection(clip));
        }
    }

    #[test]
    fn empty_editors_wrap_the_placeholder_only_when_there_is_room() {
        let scene = preview(&mut Runtime::new(Editor(""), 106., 180.));
        let rows = lines(&scene);
        assert!(rows.len() >= 2);
        assert_eq!(
            rows.iter().map(|row| row.text.as_str()).collect::<String>(),
            "Write a note"
        );
        for (w, h) in [(40., 100.), (12., 10.), (160., 35.)] {
            let scene = preview(&mut Runtime::new(Editor("hello"), w, h));
            assert!(lines(&scene).is_empty());
        }
    }
}
