#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod document;
mod plot;
mod table;
mod text;
mod theme;
mod timing;
mod widgets;
mod workspace;

use std::borrow::Cow;
use std::path::PathBuf;

use gpui::{
    App, AppContext, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

use workspace::{Escape, FocusNext, FocusPrevious, Open, Quit, Workspace};

const FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf"),
];

fn main() {
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();

    gpui_platform::application().run(move |cx: &mut App| {
        cx.text_system()
            .add_fonts(FONTS.iter().map(|&font| Cow::Borrowed(font)).collect())
            .expect("the bundled fonts load");

        bind_keys(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1440.0), px(900.0)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some("skytable".into()),
                ..Default::default()
            }),
            app_id: Some("skytable".into()),
            window_min_size: Some(workspace::smallest_window()),
            ..Default::default()
        };

        cx.open_window(options, |window, cx| {
            cx.new(|cx| Workspace::new(paths, window, cx))
        })
        .expect("the main window opens");
        cx.activate(true);
    });
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-o", Open, None),
        KeyBinding::new("escape", Escape, None),
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    cx.bind_keys(widgets::bindings());
    cx.bind_keys(table::bindings());
    cx.bind_keys(workspace::bindings());
}
