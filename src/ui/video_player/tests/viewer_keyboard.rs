//! The real viewer buttons receive keyboard activation ahead of the
//! scripted clip transport. Clicking the canvas returns keyboard playback.

use super::Script;
use super::viewer::{open_scripted, settle};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{TestAppContext, VisualTestContext};
use std::cell::RefCell;
use std::rc::Rc;

#[gpui_kit::test]
fn a_focused_close_button_receives_enter_and_space_during_playback(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let script = Rc::new(RefCell::new(Script {
            ready: true,
            ..Script::default()
        }));
        let (app, mut vcx) = open_scripted(cx, &script);
        let previous = app.read_with(&vcx, gpui_kit::Focusable::focus_handle);
        let close = ("media-viewer-close", 204u64);
        focus_viewer_test_button(&mut vcx, close);
        vcx.update(|window, cx| window.press(key, cx));
        settle(&mut vcx);
        assert!(
            !app.read_with(&vcx, |app, _| app.viewer.state.is_open()),
            "{key} activates the focused Close button"
        );
        assert!(vcx.update(|window, _| previous.is_focused(window)));
    }
}

#[gpui_kit::test]
fn a_focused_toast_action_receives_enter_and_space_during_playback(cx: &mut TestAppContext) {
    crate::ui::app_render::pin_toasts_for_tests();
    for key in ["enter", "space"] {
        let script = Rc::new(RefCell::new(Script {
            ready: true,
            ..Script::default()
        }));
        let (app, mut vcx) = open_scripted(cx, &script);
        app.update(&mut vcx, |app, cx| {
            app.set_note(
                crate::ui::status_note::StatusNote::info("Changed emoji status").with_click(
                    crate::ui::status_note::NoteClick::UndoEmojiStatus(
                        quill::emoji_status_selector::StatusUndo::Remove,
                    ),
                ),
            );
            cx.notify();
        });
        settle(&mut vcx);
        focus_viewer_test_button(&mut vcx, "status-toast-action");
        vcx.update(|window, cx| window.press(key, cx));
        settle(&mut vcx);
        app.read_with(&vcx, |app, _| {
            assert!(
                app.connection.toasts.visible().is_none(),
                "{key} activates Undo"
            );
            assert!(app.viewer_video_playing(), "the clip keeps playing");
        });
    }
}

fn focus_viewer_test_button(vcx: &mut VisualTestContext, id: impl Into<gpui_kit::ElementId>) {
    let id = id.into();
    vcx.update(|window, cx| {
        window.set_a11y_forced(true);
        window.render_frame(cx);
        for _ in 0..64 {
            if window.find(id.clone()).focused() == Some(true) {
                return;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        panic!("button {id:?} is reachable by keyboard");
    });
}

#[gpui_kit::test]
fn clicking_the_picture_returns_playback_keys_to_the_canvas(cx: &mut TestAppContext) {
    let script = Rc::new(RefCell::new(Script {
        ready: true,
        ..Script::default()
    }));
    let (app, mut vcx) = open_scripted(cx, &script);
    focus_viewer_test_button(&mut vcx, ("media-viewer-close", 204u64));
    let (picture, _) = app
        .update_in(&mut vcx, |app, window, cx| {
            app.viewer_media_bounds(window, cx)
        })
        .expect("the viewer picture");
    vcx.simulate_click(picture.center(), Default::default());
    settle(&mut vcx);
    vcx.simulate_keystrokes("enter");
    settle(&mut vcx);
    app.read_with(&vcx, |app, _| {
        assert!(app.viewer.state.is_open());
        assert!(!app.viewer_video_playing(), "Enter pauses the clip");
    });
}

#[gpui_kit::test]
fn tab_reveals_idle_controls_and_keyboard_focus_keeps_them_visible(cx: &mut TestAppContext) {
    use std::time::Duration;

    for key in ["tab", "shift-tab"] {
        let script = Rc::new(RefCell::new(Script {
            ready: true,
            ..Script::default()
        }));
        let (app, mut vcx) = open_scripted(cx, &script);
        let previous = app.read_with(&vcx, gpui_kit::Focusable::focus_handle);
        app.update(&mut vcx, |app, cx| app.viewer_note_pointer(false, cx));
        for _ in 0..2 {
            vcx.executor().advance_clock(Duration::from_secs(2));
            settle(&mut vcx);
        }
        assert!(app.read_with(&vcx, |app, _| app.viewer.visibility.is_gone()));

        vcx.update(|window, cx| window.press(key, cx));
        settle(&mut vcx);
        vcx.update(|window, cx| {
            window.render_frame(cx);
            window.simulate_next_frame(cx);
        });
        settle(&mut vcx);
        assert!(
            vcx.update(|window, cx| {
                app.read(cx)
                    .viewer
                    .controls
                    .focus
                    .as_ref()
                    .is_some_and(|focus| {
                        focus.controls_focused(window, cx)
                            && focus.foreground.contains_focused(window, cx)
                    })
            }),
            "{key} reveals and advances into the foreground toolbar"
        );
        let close = ("media-viewer-close", 204u64);
        focus_viewer_test_button(&mut vcx, close);
        for _ in 0..2 {
            vcx.executor().advance_clock(Duration::from_secs(2));
            settle(&mut vcx);
        }
        assert!(vcx.update(|window, _| {
            let button = window.find(close);
            button.visible() && button.focused() == Some(true)
        }));
        vcx.update(|window, cx| window.press("enter", cx));
        settle(&mut vcx);
        assert!(!app.read_with(&vcx, |app, _| app.viewer.state.is_open()));
        assert!(vcx.update(|window, _| previous.is_focused(window)));
    }
}

#[gpui_kit::test]
fn saved_viewer_toast_pauses_for_keyboard_and_reveals_the_expected_file(cx: &mut TestAppContext) {
    use std::path::PathBuf;
    use std::time::Duration;

    let script = Rc::new(RefCell::new(Script {
        ready: true,
        ..Script::default()
    }));
    let (app, mut vcx) = open_scripted(cx, &script);
    let dest = PathBuf::from("/example/Downloads/dispatch-recording.mp4");
    app.update(&mut vcx, |app, cx| {
        app.show_saved_toast(dest.clone(), true, cx)
    });
    settle(&mut vcx);
    let id = "media-viewer-saved-folder";
    focus_viewer_test_button(&mut vcx, id);
    vcx.executor().advance_clock(Duration::from_secs(12));
    settle(&mut vcx);
    assert!(vcx.update(|window, _| {
        let action = window.find(id);
        action.focused() == Some(true)
            && action.label() == Some(quill::lang::tr(quill::lang::keys::Q_MISC_SHOW_IN_FOLDER))
    }));
    quill::platform::script_next_os_open(quill::platform::OsOpen::Answered(true));
    vcx.update(|window, cx| window.press("enter", cx));
    settle(&mut vcx);
    assert_eq!(quill::platform::os_opened_last().as_deref(), dest.to_str());
    assert!(app.read_with(&vcx, |app, _| {
        app.viewer.extra.saved_toast.toast().is_none()
    }));
}

#[gpui_kit::test]
fn saved_viewer_toast_resumes_when_the_window_deactivates(cx: &mut TestAppContext) {
    use std::time::Duration;

    let script = Rc::new(RefCell::new(Script {
        ready: true,
        ..Script::default()
    }));
    let (app, mut vcx) = open_scripted(cx, &script);
    app.update(&mut vcx, |app, cx| {
        app.show_saved_toast("/example/Downloads/field-recording.mp4".into(), true, cx)
    });
    settle(&mut vcx);
    focus_viewer_test_button(&mut vcx, "media-viewer-saved-folder");
    vcx.deactivate_window();
    settle(&mut vcx);
    vcx.executor().advance_clock(Duration::from_secs(5));
    settle(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| {
        app.viewer.extra.saved_toast.toast().is_none()
    }));
}

#[gpui_kit::test]
fn hovering_saved_viewer_toast_preserves_its_remaining_time(cx: &mut TestAppContext) {
    use gpui_kit::{Modifiers, point, px};
    use std::time::Duration;

    let script = Rc::new(RefCell::new(Script {
        ready: true,
        ..Script::default()
    }));
    let (app, mut vcx) = open_scripted(cx, &script);
    app.update(&mut vcx, |app, cx| {
        app.show_saved_toast("/example/Downloads/weather.mp4".into(), true, cx)
    });
    settle(&mut vcx);
    vcx.executor().advance_clock(Duration::from_secs(1));
    let center = vcx.update(|window, _| window.find("media-viewer-saved-toast").bounds().center());
    vcx.simulate_mouse_move(center, None, Modifiers::default());
    settle(&mut vcx);
    vcx.executor().advance_clock(Duration::from_secs(8));
    settle(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| {
        app.viewer.extra.saved_toast.toast().is_some()
    }));
    vcx.simulate_mouse_move(point(px(12.), px(12.)), None, Modifiers::default());
    settle(&mut vcx);
    vcx.executor().advance_clock(Duration::from_secs(2));
    settle(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| {
        app.viewer.extra.saved_toast.toast().is_some()
    }));
    vcx.executor().advance_clock(Duration::from_secs(2));
    settle(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| {
        app.viewer.extra.saved_toast.toast().is_none()
    }));
}
