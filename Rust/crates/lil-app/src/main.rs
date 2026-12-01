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
    // `--render` plays it without a screen, and writes the frames to standard output.
    let render =
        cfg!(feature = "offscreen") && std::env::args().any(|argument| argument == "--render");
    let window_size = if demo || render {
        size(px(820.), px(560.))
    } else {
        size(px(1040.), px(680.))
    };
    let demo_after = if render {
        Some(0.5)
    } else {
        demo.then_some(4.0)
    };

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
        if render {
            #[cfg(feature = "offscreen")]
            offscreen::render(window, cx);
        } else {
            cx.activate(true);
        }
        // Only a build that can render offscreen has a use for the handle.
        let _ = window;
    });
}
