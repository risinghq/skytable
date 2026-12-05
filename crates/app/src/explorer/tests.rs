use gpui::{
    InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    PlatformInput, Point, TestAppContext, VisualTestContext, point,
};
use skytable_core::sample;

use super::Explorer;

#[gpui::test]
fn a_lasso_drawn_between_frames_selects_rows(cx: &mut TestAppContext) {
    let file = tempfile::Builder::new()
        .suffix(".fits")
        .tempfile()
        .expect("a temporary file");
    std::fs::write(file.path(), sample::gaia_fits(5_000, 1)).expect("the sample file is written");

    let opened = file.path().to_path_buf();
    let (explorer, cx) = cx.add_window_view(|window, cx| Explorer::new(Some(opened), window, cx));
    cx.run_until_parked();

    let size = cx.update(|window, _| window.viewport_size());
    let at = |fx: f32, fy: f32| point(size.width * fx, size.height * fy);

    let corners = [(0.40, 0.30), (0.40, 0.80), (0.15, 0.80)];
    let gesture = std::iter::once(down(at(0.15, 0.30)))
        .chain(corners.map(|(fx, fy)| drag(at(fx, fy))))
        .chain([up(at(0.15, 0.80))]);
    dispatch_after_one_frame(cx, gesture);

    let selected = explorer.read_with(cx, |explorer, _| {
        assert!(
            explorer.lassos.iter().all(Vec::is_empty),
            "no lasso stays pending after the mouse is released"
        );

        explorer.selection.as_ref().clone()
    });
    assert!(selected.count() > 0, "the lasso selected no rows");

    let outside = at(0.5, 0.005);
    dispatch_after_one_frame(cx, [down(outside), up(outside)]);

    let after = explorer.read_with(cx, |explorer, _| explorer.selection.as_ref().clone());
    assert_eq!(
        after, selected,
        "a click outside the plots keeps the selection"
    );
}

fn dispatch_after_one_frame(
    cx: &mut VisualTestContext,
    events: impl IntoIterator<Item = PlatformInput>,
) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);

        for event in events {
            window.dispatch_event(event, cx);
        }
    });
    cx.run_until_parked();
}

fn down(position: Point<Pixels>) -> PlatformInput {
    MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    }
    .to_platform_input()
}

fn drag(position: Point<Pixels>) -> PlatformInput {
    MouseMoveEvent {
        position,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::none(),
    }
    .to_platform_input()
}

fn up(position: Point<Pixels>) -> PlatformInput {
    MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 1,
    }
    .to_platform_input()
}
