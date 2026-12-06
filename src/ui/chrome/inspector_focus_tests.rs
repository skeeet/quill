use super::{frames, held, open_fixture, slide};
use crate::ui::app::QuillApp;
use crate::ui::appearance::own_appearance_prefs;
use crate::ui::demos::shared_media::tab_messages;
use crate::ui::keybindings::SIDEBAR_CHORD;
use crate::ui::navigation::NavigationAction;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext, px, size};
use quill::layout_style::LayoutStyle;
use quill::state::SharedMediaTab;

fn workspace(cx: &mut TestAppContext, width: f32) -> (Entity<QuillApp>, VisualTestContext) {
    open_fixture(cx, width, LayoutStyle::Floating, "ready-design-review")
}

fn click(vcx: &mut VisualTestContext, id: &'static str) {
    vcx.update(|window, cx| window.click(id, cx));
    frames(vcx);
}

fn press(vcx: &mut VisualTestContext, key: &str) {
    vcx.simulate_keystrokes(key);
    frames(vcx);
}

fn focused(vcx: &mut VisualTestContext, id: &'static str) -> bool {
    vcx.update(|window, _| window.find(id).focused() == Some(true))
}

fn assert_trapped_tabs(vcx: &mut VisualTestContext) {
    let trap = vcx.update(|window, cx| {
        gpui_kit::base::active_focus_trap(window, cx).expect("overlay owns focus")
    });
    let mut visited = Vec::new();
    for key in ["tab", "shift-tab"] {
        for _ in 0..16 {
            press(vcx, key);
            let focus = vcx.update(|window, cx| {
                assert!(
                    trap.contains_focused(window, cx),
                    "{key} escaped the inspector"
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
        "more than one inspector control is reachable"
    );
}

fn assert_docked(vcx: &mut VisualTestContext, close: &'static str) {
    assert!(vcx.debug_bounds("side-panels-over").is_none());
    let conversation = vcx.debug_bounds("conversation-slot").expect("conversation");
    let close = vcx.update(|window, _| window.find(close).bounds());
    assert!(conversation.size.width >= px(412.));
    assert!(conversation.right() < close.left());
    assert!(vcx.update(|window, cx| gpui_kit::base::active_focus_trap(window, cx).is_none()));
}

fn open_files(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) {
    app.update_in(vcx, |app, window, cx| {
        app.navigate(NavigationAction::SharedMedia, window, cx);
        app.demo_fill_shared_media(
            SharedMediaTab::Files,
            tab_messages(SharedMediaTab::Files),
            cx,
        );
    });
    frames(vcx);
    assert_eq!(
        app.read_with(&*vcx, |app, _| app.session().and_then(|session| {
            let media = &session.media.shared_media;
            Some((
                media.active_tab,
                media.tab_at(SharedMediaTab::Files)?.items.len(),
            ))
        })),
        Some((SharedMediaTab::Files, 4))
    );
    assert!(vcx.debug_bounds("shared-media-item-210").is_some());
}

#[gpui_kit::test]
fn group_info_only_covers_the_conversation_when_it_cannot_dock(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-floating-info-focus");
    let (app, mut vcx) = workspace(cx, 700.);
    assert!(!app.read_with(&vcx, |app, _| app.info_panel_open()));
    let draft = app.read_with(&vcx, |app, cx| app.composer.read(cx).value());
    click(&mut vcx, "chat-info-toggle");
    assert!(vcx.debug_bounds("side-panels-over").is_some());
    assert!(focused(&mut vcx, "info-panel-close"));
    assert_trapped_tabs(&mut vcx);

    // A click over Chats dismisses the inspector without activating Chats.
    let chats = vcx.update(|window, _| window.find("sidebar-toggle").bounds().center());
    vcx.simulate_click(chats, Modifiers::default());
    frames(&mut vcx);
    assert!(!held(&app, &mut vcx));
    assert!(!app.read_with(&vcx, |app, _| app.info_panel_open()));
    assert!(focused(&mut vcx, "chat-info-toggle"));

    // An inspector above Find receives Escape before the covered search.
    click(&mut vcx, "chat-find");
    click(&mut vcx, "chat-info-toggle");
    press(&mut vcx, "escape");
    assert!(app.read_with(&vcx, |app, _| app.chat_search_is_open()));
    assert!(!app.read_with(&vcx, |app, _| app.info_panel_open()));
    assert!(focused(&mut vcx, "chat-info-toggle"));
    press(&mut vcx, "escape");

    for width in [800., 1200.] {
        vcx.simulate_resize(size(px(width), px(800.)));
        frames(&mut vcx);
        click(&mut vcx, "chat-info-toggle");
        assert_docked(&mut vcx, "info-panel-close");
        click(&mut vcx, "chat-find");
        assert!(app.read_with(&vcx, |app, _| app.chat_search_is_open()));
        press(&mut vcx, "escape");
        click(&mut vcx, "info-panel-close");
    }
    assert_eq!(
        app.read_with(&vcx, |app, cx| app.composer.read(cx).value()),
        draft
    );
}

#[gpui_kit::test]
fn shared_files_keep_focus_when_resized_from_overlay_to_docked(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-floating-files-focus");
    let (app, mut vcx) = workspace(cx, 700.);
    let find = vcx.update(|window, _| window.find("chat-find").bounds().center());
    app.update_in(&mut vcx, |app, window, cx| {
        app.focus_opened_chat(window, cx)
    });
    frames(&mut vcx);
    open_files(&app, &mut vcx);
    assert!(focused(&mut vcx, "shared-media-close"));
    let card = vcx.debug_bounds("side-panels-over").expect("overlay");
    assert!(find.x > card.left() && find.x < card.right());
    vcx.simulate_click(find, Modifiers::default());
    frames(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| app.shared_media_panel_open()));
    assert!(!app.read_with(&vcx, |app, _| app.chat_search_is_open()));
    assert_trapped_tabs(&mut vcx);
    press(&mut vcx, "escape");
    assert!(!app.read_with(&vcx, |app, _| app.shared_media_panel_open()));
    assert!(vcx.update(|window, cx| {
        app.read(cx)
            .composer
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }));

    open_files(&app, &mut vcx);
    for width in [800., 1200.] {
        vcx.simulate_resize(size(px(width), px(800.)));
        frames(&mut vcx);
        assert_docked(&mut vcx, "shared-media-close");
        assert!(focused(&mut vcx, "shared-media-close"));
    }
    let mut found_header = false;
    for _ in 0..32 {
        press(&mut vcx, "tab");
        if focused(&mut vcx, "chat-find") {
            found_header = true;
            break;
        }
    }
    assert!(found_header, "Tab reaches the docked conversation header");
    click(&mut vcx, "shared-media-close");
    assert!(!app.read_with(&vcx, |app, _| app.shared_media_panel_open()));
}

#[gpui_kit::test]
fn newest_floating_overlay_owns_tab_and_escape(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-floating-inspector-over-drawer");
    let (app, mut vcx) = workspace(cx, 700.);
    click(&mut vcx, "sidebar-toggle");
    slide(&app, &mut vcx);
    assert!(held(&app, &mut vcx));
    open_files(&app, &mut vcx);
    assert!(focused(&mut vcx, "shared-media-close"));
    assert_trapped_tabs(&mut vcx);
    press(&mut vcx, "escape");
    assert!(!app.read_with(&vcx, |app, _| app.shared_media_panel_open()));
    assert!(held(&app, &mut vcx));
    assert!(vcx.update(|window, cx| app.read(cx).focus_sidebar.contains_focused(window, cx)));
    press(&mut vcx, "escape");
    slide(&app, &mut vcx);

    open_files(&app, &mut vcx);
    vcx.simulate_keystrokes(SIDEBAR_CHORD);
    slide(&app, &mut vcx);
    assert!(held(&app, &mut vcx));
    press(&mut vcx, "tab");
    assert!(vcx.update(|window, cx| app.read(cx).focus_sidebar.contains_focused(window, cx)));
    press(&mut vcx, "escape");
    slide(&app, &mut vcx);
    assert!(!held(&app, &mut vcx));
    assert!(app.read_with(&vcx, |app, _| app.shared_media_panel_open()));
    assert!(focused(&mut vcx, "shared-media-close"));
}

#[gpui_kit::test]
fn global_search_takes_escape_before_an_overlaid_inspector(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-floating-search-above-info");
    let (app, mut vcx) = workspace(cx, 700.);
    click(&mut vcx, "chat-info-toggle");
    assert!(focused(&mut vcx, "info-panel-close"));
    click(&mut vcx, "search");
    vcx.update(|window, cx| window.input("North Pier", cx));
    frames(&mut vcx);
    app.read_with(&vcx, |app, cx| {
        assert!(app.search_is_open());
        assert_eq!(app.search_ui.input.read(cx).value().as_ref(), "North Pier");
    });

    press(&mut vcx, "escape");
    app.read_with(&vcx, |app, cx| {
        assert!(app.info_panel_open());
        assert!(app.search_is_open());
        assert!(app.search_ui.input.read(cx).value().is_empty());
    });
    press(&mut vcx, "escape");
    assert!(!app.read_with(&vcx, |app, _| app.search_is_open()));
    assert!(app.read_with(&vcx, |app, _| app.info_panel_open()));
    assert!(focused(&mut vcx, "info-panel-close"));
    press(&mut vcx, "escape");
    assert!(!app.read_with(&vcx, |app, _| app.info_panel_open()));
    assert!(focused(&mut vcx, "chat-info-toggle"));
}
