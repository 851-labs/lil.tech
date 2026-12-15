//! The live window and the replay drive this view with the same events.
//! A press lands on the last frame we showed. The session has already advanced
//! to the event time when we change the target of a spring.

use std::time::Duration;

use lil_layout::Frame;
use lil_motion::{Spring, SpringParams};
use lil_scene::Scene;
use lil_session::Session;

use crate::commands::{self, Command};
use crate::demo;
use crate::scene::{self, Hit, Overlay};

struct Demo {
    step: usize,
    wait: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Move { pressed: bool },
    Press,
    Release,
}

pub struct View {
    pub session: Session,
    pub frame: Frame,
    width: f32,
    height: f32,
    pub overlay: Overlay,
    cursor: Option<(f32, f32)>,
    demo: Option<Demo>,
    slow: Spring,
    pub reduce_motion: bool,
}

impl View {
    pub fn new(width: f32, height: f32, demo_after: Option<f32>) -> Self {
        let mut session = Session::default();
        let (bar, content) = crate::viewport::bounds(width, height);
        session.set_bounds(bar, content);
        let frame = session.workspace().frame();
        let mut view = Self {
            session,
            frame,
            width,
            height,
            overlay: Overlay::default(),
            cursor: None,
            demo: None,
            slow: Spring::at(0.),
            reduce_motion: false,
        };
        if let Some(lead) = demo_after {
            view.toggle_demo(lead);
        }
        view
    }

    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        if (self.width, self.height) != (width, height) {
            self.width = width;
            self.height = height;
            let (bar, content) = crate::viewport::bounds(width, height);
            self.session.set_bounds(bar, content);
        }
    }

    pub fn cancel(&mut self) -> bool {
        self.cursor = None;
        let hovered = std::mem::take(&mut self.overlay.hover) != Hit::None;
        self.session.cancel_pointer(self.session.time()) || hovered
    }

    fn toggle_demo(&mut self, lead: f32) {
        self.demo = if self.demo.is_some() {
            None
        } else {
            Some(Demo {
                step: 0,
                wait: lead + demo::SCRIPT[0].0 as f32 / 1_000.,
            })
        };
    }

    pub fn run(&mut self, command: Command) {
        match command {
            Command::Workspace(action) => self.session.dispatch(self.session.time(), action),
            Command::ToggleSlowMotion => {
                self.slow.set_target(1. - self.slow.target());
            }
            Command::PlayDemo => self.toggle_demo(0.),
        }
    }

    pub fn key(&mut self, key: u32, modifiers: u32, repeated: bool) -> bool {
        let Some(command) = commands::key_command(key, modifiers) else {
            return false;
        };
        if !repeated {
            self.run(command);
        } else if let Command::Workspace(action) = command {
            self.session.repeat(self.session.time(), action);
        }
        true
    }

    pub fn hit(&self, x: f32, y: f32) -> Hit {
        scene::hit_test(&self.frame, self.width, self.height, x, y)
    }

    pub fn pointer(&mut self, event: Pointer, x: f32, y: f32) -> bool {
        self.cursor = Some((x, y));
        let hit = self.hit(x, y);
        let at = self.session.time();
        let changed = match event {
            Pointer::Press => match hit {
                Hit::Tab(id) => {
                    self.session.press_tab(at, id, x);
                    true
                }
                Hit::Pane(id) => {
                    self.session.press_pane(at, id);
                    true
                }
                Hit::Divider(d) => {
                    self.session.press_divider(at, d, x, y);
                    true
                }
                Hit::None | Hit::TitleBar => self.session.cancel_pointer(at),
            },
            Pointer::Move { pressed: true } => self.session.move_pointer(at, x, y),
            Pointer::Move { pressed: false } => self.session.cancel_pointer(at),
            Pointer::Release => self.session.release_pointer(at, x, y),
        };
        let hover_changed = hit != self.overlay.hover;
        self.overlay.hover = hit;
        changed || hover_changed
    }

    /// Advance the animation clock by elapsed real seconds. Demo commands
    /// use motion time, so slowing the springs slows the script by the same amount.
    pub fn step(&mut self, dt: f32) -> bool {
        let mut moving = if self.reduce_motion {
            self.slow.finish();
            false
        } else {
            self.slow.step(dt, SpringParams::new(0.5, 0.), 1e-3)
        };
        let elapsed = dt * (1.0 - 0.75 * self.slow.value().clamp(0., 1.));
        if let Some(demo) = &mut self.demo {
            moving = true;
            demo.wait -= elapsed;
            while let Some(demo) = &mut self.demo {
                if demo.wait > 0. {
                    break;
                }
                let command = demo::SCRIPT[demo.step].1;
                demo.step += 1;
                match demo::SCRIPT.get(demo.step) {
                    Some(&(ms, _)) => demo.wait += ms as f32 / 1_000.,
                    None => self.demo = None,
                }
                self.run(command);
            }
        }
        let at = self.session.time() + Duration::from_secs_f32(elapsed);
        let animating = self.session.advance_to(at);
        if self.reduce_motion {
            self.session.finish_animations();
            self.slow.finish();
        }
        moving || (!self.reduce_motion && animating)
    }

    pub fn draw(&mut self) -> Scene {
        self.draw_with(scene::placeholder)
    }

    pub fn draw_with(
        &mut self,
        paint: impl FnMut(&mut Scene, &lil_layout::PaneFrame, f32),
    ) -> Scene {
        self.frame = self.session.workspace().frame();
        self.overlay.slowness = self.slow.value();
        self.overlay.dragged_divider = self.session.dragged_divider();
        if let Some((x, y)) = self.cursor {
            self.overlay.hover = self.hit(x, y);
        }
        scene::draw_with(&self.frame, self.width, self.height, &self.overlay, paint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::CMD;

    #[test]
    fn a_divider_press_moves_what_the_scene_drew() {
        let mut view = View::new(820., 560., None);
        view.reduce_motion = true;
        assert!(view.key('d' as u32, CMD, false));
        assert!(!view.step(0.));
        view.draw();
        let divider = |frame: &Frame| frame.tabs[0].content.as_ref().unwrap().dividers[0].rect.x;
        let x = divider(&view.frame);
        assert!(view.pointer(Pointer::Press, x + 1., 200.));
        assert!(view.pointer(Pointer::Move { pressed: true }, x + 31., 200.));
        assert!(view.pointer(Pointer::Release, x + 41., 200.));
        assert!(!view.step(0.));
        view.draw();
        assert!((divider(&view.frame) - x - 40.).abs() < 0.01);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_native_split_has_a_clear_gutter_a_label_and_one_focus_ring() {
        let mut view = View::new(820., 560., None);
        view.key('d' as u32, CMD, false);
        view.session.finish_animations();
        let scene = view.draw();
        let mut renderer = lil_macos::Renderer::new().unwrap();
        for scale in [1, 2] {
            let image = renderer.offscreen(&scene, scale as f32).unwrap();
            let rgb = |x: u32, y: u32| {
                let offset = ((image.width * y + x) * scale * 4) as usize;
                let [b, g, r, a] = image.pixels[offset..offset + 4] else {
                    unreachable!()
                };
                assert_eq!(a, 255);
                u32::from_be_bytes([0, r, g, b])
            };
            assert_eq!(rgb(10, 240), 0x2b2b36);
            assert_eq!(rgb(11, 240), 0x16161c);
            for x in 406..414 {
                assert_eq!(rgb(x, 240), 0x0c0c10);
            }
            assert_eq!(rgb(414, 240), 0x8fa2ff);
            assert_eq!(rgb(415, 240), 0x8fa2ff);
            assert_eq!(rgb(416, 240), 0x1d1d26);
            assert!((60..79).any(|y| (41..78).any(|x| rgb(x, y) > 0x666666)));
        }
    }
}
