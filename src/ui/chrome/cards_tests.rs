//! The Floating cards and the drawer through GPUI: where the list card
//! sits, and every way the drawer opens and closes in an 800 px window.

use crate::ui::app::QuillApp;
use crate::ui::appearance::own_appearance_prefs;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use crate::ui::sidebar_reveal::{Peek, SLIDE_DURATION};
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext, point, px, size};
use quill::ids::ChatId;
use quill::layout_style::LayoutStyle;
use std::time::Duration;

#[path = "inspector_focus_tests.rs"]
mod inspector_focus_tests;

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn slide(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) {
    app.update(vcx, |app, _| {
        app.frame
            .sidebar
            .advance(SLIDE_DURATION + Duration::from_millis(60));
    });
    frames(vcx);
}

fn open(
    cx: &mut TestAppContext,
    width: f32,
    layout: LayoutStyle,
) -> (Entity<QuillApp>, VisualTestContext) {
    open_fixture(cx, width, layout, "ready-chats")
}

fn open_fixture(
    cx: &mut TestAppContext,
    width: f32,
    layout: LayoutStyle,
    fixture: &'static str,
) -> (Entity<QuillApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    crate::ui::interface_zoom::set_initial_zoom(1.);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named(fixture);
    let handle = cx.open_window(size(px(width), px(800.)), move |window, cx| {
        let view = cx.new(|cx| QuillApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QuillShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QuillApp> = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    app.update(&mut vcx, |app, cx| {
        app.frame.sidebar.pin();
        app.set_appearance(cx, |a| a.layout = layout);
    });
    frames(&mut vcx);
    (app, vcx)
}

fn held(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> bool {
    app.read_with(vcx, |app, _| app.frame.sidebar.pointer() == Peek::Held)
}

fn click_at(vcx: &mut VisualTestContext, x: f32, y: f32) {
    vcx.simulate_click(point(px(x), px(y)), Modifiers::default());
    frames(vcx);
}

#[gpui_kit::test]
fn the_list_card_sits_inside_its_gutter(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-cards-gutter");
    let (_app, mut vcx) = open(cx, 1440., LayoutStyle::Floating);
    let title = vcx.debug_bounds("conversation-slot").expect("chat").top();
    let card = vcx.debug_bounds("sidebar-card").expect("card");
    assert_eq!(card.left(), px(16.));
    assert_eq!(card.top(), title + px(16.));
}

#[gpui_kit::test]
fn the_classic_list_fills_its_column(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-cards-classic");
    let (_app, mut vcx) = open(cx, 1440., LayoutStyle::Classic);
    let title = vcx.debug_bounds("conversation-slot").expect("chat").top();
    let card = vcx.debug_bounds("sidebar-card").expect("card");
    assert_eq!(card.left(), px(0.));
    assert_eq!(card.top(), title);
}

#[gpui_kit::test]
fn the_drawer_opens_from_the_button_and_closes_every_way(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-cards-drawer");
    let (app, mut vcx) = open(cx, 800., LayoutStyle::Floating);
    let vcx = &mut vcx;
    assert!(app.read_with(vcx, |app, _| app.shell_layout().drawer()));
    assert!(!held(&app, vcx));

    // The header's button opens it; again closes it.
    app.update_in(vcx, |app, window, cx| app.toggle_sidebar(window, cx));
    slide(&app, vcx);
    assert!(held(&app, vcx));
    let drawer = vcx.debug_bounds("sidebar-card").expect("drawer drawn");
    assert_eq!(drawer.left(), px(16.), "the drawer lands at its gutter");
    app.update_in(vcx, |app, window, cx| app.toggle_sidebar(window, cx));
    slide(&app, vcx);
    assert!(!held(&app, vcx));

    // A click on the chat beside it closes it.
    app.update_in(vcx, |app, window, cx| app.toggle_sidebar(window, cx));
    slide(&app, vcx);
    click_at(vcx, 780., 400.);
    assert!(!held(&app, vcx));

    // Escape closes it.
    app.update_in(vcx, |app, window, cx| app.toggle_sidebar(window, cx));
    slide(&app, vcx);
    let dismissed = app.update_in(vcx, |app, window, cx| app.dismiss_topmost_layer(window, cx));
    assert!(dismissed);
    assert!(!held(&app, vcx));

    // Opening a chat closes it.
    app.update_in(vcx, |app, window, cx| app.toggle_sidebar(window, cx));
    slide(&app, vcx);
    let open_now = app.read_with(vcx, |app, _| app.open_chat_id());
    let chat = [ChatId(11), ChatId(12)]
        .into_iter()
        .find(|chat| Some(*chat) != open_now)
        .expect("another chat");
    app.update_in(vcx, |app, window, cx| {
        app.select_listed_chat(chat, window, cx)
    });
    frames(vcx);
    assert!(!held(&app, vcx));

    // The preference was never written.
    assert!(app.read_with(vcx, |app, _| !app.frame.sidebar.hidden()));
}

#[gpui_kit::test]
fn leaving_the_band_drops_the_drawer(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-cards-band");
    let (app, mut vcx) = open(cx, 800., LayoutStyle::Floating);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| app.toggle_sidebar(window, cx));
    slide(&app, vcx);
    assert!(held(&app, vcx));
    vcx.simulate_resize(size(px(1200.), px(800.)));
    frames(vcx);
    assert!(!held(&app, vcx));
    assert!(app.read_with(vcx, |app, _| !app.shell_layout().drawer()));
}

#[gpui_kit::test]
fn held_drawer_contains_tab_and_restores_chats_on_dismissal(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-drawer-tab");
    let (app, mut vcx) = open(cx, 800., LayoutStyle::Floating);
    for dismiss in ["escape", "backdrop", "close"] {
        vcx.update(|window, cx| window.click("sidebar-toggle", cx));
        slide(&app, &mut vcx);
        let mut visited = Vec::new();
        for key in ["tab", "shift-tab"] {
            for _ in 0..16 {
                vcx.simulate_keystrokes(key);
                frames(&mut vcx);
                let focus = vcx.update(|window, cx| {
                    assert!(
                        app.read(cx).focus_sidebar.contains_focused(window, cx),
                        "{key} escaped the drawer"
                    );
                    window.focused(cx)
                });
                if !visited.contains(&focus) {
                    visited.push(focus);
                }
            }
        }
        assert!(
            visited.len() > 1,
            "Tab reaches more than one drawer control"
        );
        match dismiss {
            "escape" => vcx.simulate_keystrokes("escape"),
            "backdrop" => click_at(&mut vcx, 780., 400.),
            _ => vcx.update(|window, cx| window.click("sidebar-drawer-close", cx)),
        }
        slide(&app, &mut vcx);
        assert!(!held(&app, &mut vcx));
        assert_eq!(
            vcx.update(|window, _| window.find("sidebar-toggle").focused()),
            Some(true)
        );
    }
}

#[gpui_kit::test]
fn resize_moves_focus_from_disappearing_drawer_controls(cx: &mut TestAppContext) {
    use gpui_kit::Focusable as _;
    let _prefs = own_appearance_prefs("quill-drawer-resize-focus");
    let (app, mut vcx) = open(cx, 800., LayoutStyle::Floating);
    for width in [600., 926.] {
        vcx.update(|window, cx| window.click("sidebar-toggle", cx));
        slide(&app, &mut vcx);
        let mut close_focused = false;
        for _ in 0..16 {
            vcx.simulate_keystrokes("tab");
            frames(&mut vcx);
            close_focused =
                vcx.update(|window, _| window.find("sidebar-drawer-close").focused() == Some(true));
            if close_focused {
                break;
            }
        }
        assert!(close_focused, "Tab can reach Close");
        vcx.simulate_resize(size(px(width), px(800.)));
        frames(&mut vcx);
        assert!(!held(&app, &mut vcx));
        vcx.update(|window, cx| {
            let app = app.read(cx);
            let expected = if width == 600. {
                app.composer.read(cx).focus_handle(cx)
            } else {
                app.focus_sidebar.clone()
            };
            assert!(expected.is_focused(window), "focus at {width} points");
        });
        vcx.simulate_resize(size(px(800.), px(800.)));
        frames(&mut vcx);
    }
    assert_eq!(
        vcx.update(|window, _| window.find("sidebar-toggle").focused()),
        Some(true)
    );
}

#[gpui_kit::test]
fn passive_peek_and_docked_sidebar_leave_tab_unrestricted(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-sidebar-unrestricted-tab");
    let (app, mut vcx) = open(cx, 800., LayoutStyle::Floating);
    app.update(&mut vcx, |app, cx| {
        app.frame
            .sidebar
            .set_hidden(true, false, app.frame.sidebar.now());
        cx.notify();
    });
    frames(&mut vcx);
    vcx.simulate_mouse_move(point(px(1.), px(300.)), None, Modifiers::default());
    slide(&app, &mut vcx);
    assert_eq!(
        app.read_with(&vcx, |app, _| app.frame.sidebar.pointer()),
        Peek::Hovering
    );
    assert!(vcx.debug_bounds("sidebar-peek").is_some());

    for width in [800., 926.] {
        if width > 800. {
            vcx.simulate_resize(size(px(width), px(800.)));
            app.update(&mut vcx, |app, cx| {
                app.frame
                    .sidebar
                    .set_hidden(false, false, app.frame.sidebar.now());
                cx.notify();
            });
            frames(&mut vcx);
            assert!(vcx.debug_bounds("sidebar-card").is_some());
        }
        app.update_in(&mut vcx, |app, window, cx| {
            window.focus(&app.focus_sidebar, cx)
        });
        frames(&mut vcx);
        assert!(vcx.update(|window, cx| gpui_kit::base::active_focus_trap(window, cx).is_none()));
        let mut reached_conversation = false;
        for _ in 0..24 {
            vcx.simulate_keystrokes("tab");
            frames(&mut vcx);
            reached_conversation =
                vcx.update(|window, _| window.find("sidebar-toggle").focused() == Some(true));
            if reached_conversation {
                break;
            }
        }
        assert!(
            reached_conversation,
            "Tab can return to the conversation at {width} points"
        );
    }
}

/// Whether one render of the (active) window asks the frame clock to
/// redraw the whole app, which is how the shell's slides tick (a slice's
/// own animations ask for their slice only).
fn asks_app_frames(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> bool {
    app.update(vcx, |app, cx| {
        app.frame.animation_targets.take();
        cx.notify();
    });
    vcx.update(|window, cx| window.render_frame(cx));
    app.read_with(vcx, |app, _| {
        app.frame.animation_targets.take().contains(&None)
    })
}

/// The drawer asks the frame clock for every frame of its slide on its
/// own, with no pointer moving, and lets it go once it lands. (A demo
/// window launched from a terminal is never active, so the clock gate
/// holds its slide still: captures need `QUILL_ASSUME_ACTIVE=1`.)
#[gpui_kit::test]
fn the_drawer_slides_on_the_frame_clock(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-cards-drawer-clock");
    let (app, mut vcx) = open(cx, 800., LayoutStyle::Floating);
    let vcx = &mut vcx;
    vcx.update(|window, _| window.activate_window());
    frames(vcx);
    assert!(!asks_app_frames(&app, vcx), "idle: no app frames");
    app.update_in(vcx, |app, window, cx| app.toggle_sidebar(window, cx));
    for _ in 0..4 {
        app.update(vcx, |app, _| {
            app.frame.sidebar.advance(SLIDE_DURATION / 5);
        });
        assert!(asks_app_frames(&app, vcx), "mid-slide frames");
    }
    slide(&app, vcx);
    assert!(held(&app, vcx));
    assert!(!asks_app_frames(&app, vcx), "landed: no app frames");
}

#[gpui_kit::test]
fn floating_drawer_exposes_chats_and_returns_focus(cx: &mut TestAppContext) {
    use gpui_kit::Focusable;
    let _prefs = own_appearance_prefs("quill-floating-drawer-access");
    let (app, mut vcx) = open(cx, 800., LayoutStyle::Floating);
    app.update_in(&mut vcx, |app, window, cx| {
        app.composer.update(cx, |input, cx| input.focus(window, cx));
    });
    frames(&mut vcx);
    vcx.simulate_input("draft in floating");
    frames(&mut vcx);

    let original = app
        .read_with(&vcx, |app, _| app.open_chat_id())
        .expect("open chat");
    let snapshot = |vcx: &VisualTestContext| {
        app.read_with(vcx, |app, cx| {
            (app.open_chat_id(), app.composer.read(cx).value())
        })
    };
    let initial = snapshot(&vcx);
    assert_eq!(initial.1, "draft in floating");

    for width in [601., 800., 925.] {
        vcx.simulate_resize(size(px(width), px(800.)));
        frames(&mut vcx);
        assert!(app.read_with(&vcx, |app, _| app.shell_layout().drawer()));
        vcx.update(|window, cx| {
            let chats = window.find("sidebar-toggle");
            assert!(chats.visible());
            assert_eq!(chats.label(), Some("Chats"));
            assert_eq!(chats.expanded(), Some(false));
            window.click("sidebar-toggle", cx);
        });
        slide(&app, &mut vcx);
        assert!(held(&app, &mut vcx));
        assert!(vcx.update(|window, _| window.find("sidebar-drawer-close").visible()));
        assert!(vcx.update(|window, cx| app.read(cx).focus_sidebar.contains_focused(window, cx)));

        vcx.simulate_keystrokes("escape");
        slide(&app, &mut vcx);
        assert!(!held(&app, &mut vcx));
        assert_eq!(
            vcx.update(|window, _| window.find("sidebar-toggle").focused()),
            Some(true)
        );
        assert_eq!(snapshot(&vcx), initial);
    }

    vcx.simulate_keystrokes(crate::ui::keybindings::SIDEBAR_CHORD);
    slide(&app, &mut vcx);
    assert!(held(&app, &mut vcx));
    vcx.update(|window, cx| window.click("sidebar-drawer-close", cx));
    slide(&app, &mut vcx);
    assert!(!held(&app, &mut vcx));

    vcx.update(|window, cx| window.click("sidebar-toggle", cx));
    slide(&app, &mut vcx);
    click_at(&mut vcx, 880., 400.);
    slide(&app, &mut vcx);
    assert!(!held(&app, &mut vcx));
    assert_eq!(snapshot(&vcx), initial);

    for width in [600., 926.] {
        vcx.simulate_resize(size(px(width), px(800.)));
        frames(&mut vcx);
        assert!(!app.read_with(&vcx, |app, _| app.shell_layout().drawer()));
        if width == 600. {
            assert!(vcx.update(|window, _| window.find("chat-back").visible()));
        } else {
            assert!(vcx.debug_bounds("sidebar-card").is_some());
        }
        assert!(vcx.update(|window, _| window.try_find("sidebar-drawer-close").is_none()));
        assert_eq!(snapshot(&vcx), initial);
    }

    vcx.simulate_resize(size(px(800.), px(800.)));
    frames(&mut vcx);
    vcx.update(|window, cx| window.click("sidebar-toggle", cx));
    slide(&app, &mut vcx);
    let other: u64 = if original == ChatId(11) { 12 } else { 11 };
    vcx.update(|window, cx| window.click(("chat-row", other), cx));
    slide(&app, &mut vcx);
    assert!(!held(&app, &mut vcx));
    assert_eq!(
        app.read_with(&vcx, |app, _| app.open_chat_id()),
        Some(ChatId(other as i64))
    );
    assert!(vcx.update(|window, cx| {
        app.read(cx)
            .composer
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }));
    assert!(app.read_with(&vcx, |app, _| !app.frame.sidebar.hidden()));

    app.update(&mut vcx, |app, cx| {
        app.set_appearance(cx, |appearance| appearance.interface_scale_pct = 150);
    });
    for (width, drawer) in [(600., false), (601., true), (925., true), (926., false)] {
        vcx.simulate_resize(size(px(width), px(800.)));
        frames(&mut vcx);
        assert_eq!(
            app.read_with(&vcx, |app, _| app.shell_layout().drawer()),
            drawer
        );
    }
    crate::ui::interface_zoom::set_initial_zoom(1.);
}

#[gpui_kit::test]
fn floating_chrome_respects_system_solid_material(cx: &mut TestAppContext) {
    use crate::ui::glass::{self, probe::SystemGlass};
    use quill::glass::{GlassLook, Material, SolidReason};

    let _prefs = own_appearance_prefs("quill-floating-solid-material");
    let (app, mut vcx) = open(cx, 1200., LayoutStyle::Floating);
    for (settings, reason) in [
        (
            SystemGlass {
                reduce_transparency: true,
                ..Default::default()
            },
            SolidReason::ReduceTransparency,
        ),
        (
            SystemGlass {
                increase_contrast: true,
                ..Default::default()
            },
            SolidReason::HighContrast,
        ),
    ] {
        vcx.update(|_, cx| {
            glass::set_choice(Material::Glass, Default::default(), false, cx);
            glass::set_system(settings, cx);
            assert_eq!(glass::look(cx), GlassLook::Solid(reason));
            assert!(app.read(cx).card_glass(cx).is_none());
        });
        frames(&mut vcx);
        assert!(vcx.debug_bounds("sidebar-card").is_some());
        assert!(vcx.debug_bounds("conversation-slot").is_some());
    }
}
