#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod dataset;
mod explorer;
mod plot;
mod theme;
mod timing;

use std::borrow::Cow;
use std::path::PathBuf;

use gpui::{
    App, AppContext, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

use explorer::{ClearSelection, Explorer, Open, Quit};

const FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf"),
];

fn main() {
    let path = std::env::args_os().nth(1).map(PathBuf::from);

    gpui_platform::application().run(move |cx: &mut App| {
        cx.text_system()
            .add_fonts(FONTS.iter().map(|&font| Cow::Borrowed(font)).collect())
            .expect("the bundled fonts load");

        cx.bind_keys([
            KeyBinding::new("ctrl-o", Open, None),
            KeyBinding::new("escape", ClearSelection, None),
            KeyBinding::new("ctrl-q", Quit, None),
        ]);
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
                size(px(1440.0), px(860.0)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some("skytable".into()),
                ..Default::default()
            }),
            app_id: Some("skytable".into()),
            ..Default::default()
        };

        cx.open_window(options, |window, cx| {
            cx.new(|cx| Explorer::new(path, window, cx))
        })
        .expect("the main window opens");
        cx.activate(true);
    });
}
