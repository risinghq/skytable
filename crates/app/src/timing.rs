use std::cell::Cell;
use std::fmt::Arguments;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

thread_local! {
    static PENDING: Cell<Option<(Instant, &'static str)>> = const { Cell::new(None) };
    static LAST_DRAG_FRAME: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();

    *ENABLED.get_or_init(|| std::env::var_os("SKYTABLE_TIMING").is_some_and(|v| v != "0"))
}

pub fn report(message: Arguments) {
    if enabled() {
        eprintln!("timing: {message}");
    }
}

pub fn start(label: &'static str) {
    PENDING.set(Some((Instant::now(), label)));
}

pub fn frame_started() {
    if let Some((start, label)) = PENDING.take() {
        report(format_args!(
            "{label}: {:.1} ms until the frame that shows it starts drawing",
            ms(start.elapsed())
        ));
    }
}

pub fn drag_frame() {
    let now = Instant::now();

    if let Some(last) = LAST_DRAG_FRAME.replace(Some(now)) {
        report(format_args!("drag frame interval {:.1} ms", ms(now - last)));
    }
}

pub fn drag_ended() {
    LAST_DRAG_FRAME.set(None);
}

pub fn painted(pane: &str, took: Duration) {
    report(format_args!("{pane} painted in {:.1} ms", ms(took)));
}

pub fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1e3
}
