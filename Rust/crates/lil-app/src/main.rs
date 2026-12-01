//! lil: the start of the next lil.tech, on GPUI. For now it's a window manager: tabs, each
//! divided into panes by splits, where everything that changes is animated and every animation
//! can be interrupted.

mod commands;
mod demo;
#[cfg(feature = "offscreen")]
mod offscreen;
mod theme;
mod view;

use gpui::{
    App, Bounds, KeyBinding, Menu, MenuItem, TitlebarOptions, WindowBounds, WindowOptions, actions,
    point, prelude::*, px, size,
};

use crate::view::WorkspaceView;

actions!(lil, [Quit]);

fn main() {
    // `--demo` plays the scripted demo a few seconds after launch (time to start a recording), in
    // a smaller window, so that what's in it is larger in a video.
    let demo = std::env::args().any(|argument| argument == "--demo");
    // `--render` plays a scene without a screen, and writes the frames to standard output.
    #[cfg(feature = "offscreen")]
    let scene = {
        let arguments: Vec<String> = std::env::args().collect();
        let at = arguments.iter().position(|argument| argument == "--render");
        at.map(|at| {
            let name = arguments.get(at + 1).map(String::as_str);
            offscreen::Scene::named(name).unwrap_or_else(|| {
                eprintln!("lil: --render plays `demo`, `tabs` or `hold`");
                std::process::exit(2);
            })
        })
    };
    #[cfg(not(feature = "offscreen"))]
    let scene: Option<()> = None;
    let render = scene.is_some();
    let window_size = if demo || render {
        size(px(820.), px(560.))
    } else {
        size(px(1040.), px(680.))
    };
    #[cfg(feature = "offscreen")]
    let demo_after = match scene {
        Some(offscreen::Scene::Demo) => Some(0.5),
        Some(_) => None,
        None => demo.then_some(4.0),
    };
    #[cfg(not(feature = "offscreen"))]
    let demo_after = demo.then_some(4.0);

    gpui_platform::application().run(move |cx: &mut App| {
        cx.bind_keys(commands::key_bindings());
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus([Menu::new("lil").items([MenuItem::action("Quit lil", Quit)])]);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let mut options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                window_size,
                cx,
            ))),
            // The tab bar is the title bar: the view draws it and moves the window from it.
            titlebar: Some(TitlebarOptions {
                title: Some("lil".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(14.), px(14.))),
            }),
            app_owns_titlebar_drag: true,
            window_min_size: Some(size(px(520.), px(340.))),
            // A window that's rendered offscreen never shows up.
            show: !render,
            focus: !render,
            ..Default::default()
        };
        if demo {
            // GPUI draws a window that isn't the active one, or a Mac in Low Power Mode, at 30
            // frames a second. The demo is for watching (and recording), so it gets every frame.
            options.inactive_frame_interval = None;
            options.low_power_frame_interval = None;
        }
        let window = cx
            .open_window(options, |window, cx| {
                cx.new(|cx| WorkspaceView::new(demo_after, window, cx))
            })
            .expect("the window opens");
        #[cfg(feature = "offscreen")]
        if let Some(scene) = scene {
            offscreen::render(scene, window, cx);
        }
        // Only a build that can render offscreen has a use for the handle.
        let _ = window;
        if !render {
            cx.activate(true);
        }
    });
}
