//! The settings window in the UI (needs the `demo-capture` feature for
//! gpui-kit's test support): it covers the chats, pages switch from the
//! sidebar, boxes open over it, Esc steps back, Log out (on the Account
//! page) asks first, and a narrow window shows the list and a page in turn.

use super::SubPage;
use crate::ui::app::QuillApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::{DialogKind, QuillShell};
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use quill::ids::ChatId;
use quill::settings_catalog::Page;

fn new_app(
    cx: &mut TestAppContext,
    width: f32,
) -> (Entity<QuillApp>, Entity<QuillShell>, VisualTestContext) {
    new_app_sized(cx, width, 800.)
}

fn new_app_sized(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
) -> (Entity<QuillApp>, Entity<QuillShell>, VisualTestContext) {
    let root = quill::scratch::process_dir("quill-settings-window");
    let _ = std::fs::create_dir_all(&root);
    quill::settings::use_isolated_app_root(root);
    cx.update(gpui_kit::init);
    cx.update(crate::ui::bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(width), px(height)), move |window, cx| {
        let view = cx.new(|cx| {
            QuillApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
        });
        let shell = cx.new(|_| QuillShell::new(view.clone()));
        *slot_in.borrow_mut() = Some((view, shell.clone()));
        Root::new(shell, window, cx)
    });
    let (app, shell) = slot.borrow().clone().expect("app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, shell, vcx)
}

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn shown(vcx: &mut VisualTestContext, selector: &'static str) -> bool {
    vcx.debug_bounds(selector).is_some()
}

fn open_dialog(shell: &Entity<QuillShell>, vcx: &mut VisualTestContext) -> Option<DialogKind> {
    vcx.run_until_parked();
    vcx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    vcx.update(|window, cx| window.render_frame(cx));
    shell.read_with(vcx, |shell, _| shell.open_dialog.kind())
}

#[gpui_kit::test]
fn settings_cover_the_chats_and_esc_brings_them_back(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    frames(vcx);
    assert!(!shown(vcx, "settings-window"));
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    assert!(shown(vcx, "settings-window"));
    // A wide window shows Account until a page is chosen.
    assert!(shown(vcx, "settings-page-account"));
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    app.read_with(vcx, |app, _| assert!(!app.settings.open()));
    assert!(!shown(vcx, "settings-window"));
}

#[gpui_kit::test]
fn pages_switch_and_esc_leaves_a_subpage_first(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    app.update(vcx, |app, cx| app.show_settings_page(Page::Privacy, cx));
    frames(vcx);
    assert!(shown(vcx, "settings-page-privacy"));
    app.update(vcx, |app, cx| {
        app.show_settings_sub(SubPage::AskQuestion, cx)
    });
    frames(vcx);
    assert!(shown(vcx, "settings-page-about"));
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    app.read_with(vcx, |app, _| {
        assert!(app.settings.open());
        assert_eq!(app.settings.page(), Some(Page::About));
        assert_eq!(app.settings.sub(), None);
    });
}

#[gpui_kit::test]
fn a_box_opens_over_settings_and_closing_it_comes_back(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Account), cx);
        cx.notify();
    });
    frames(vcx);
    vcx.update(|window, cx| window.click("settings-row-Accounts", cx));
    assert_eq!(open_dialog(&shell, vcx), Some(DialogKind::Accounts));
    app.update(vcx, |app, cx| {
        app.account.accounts.dialog = crate::ui::accounts::AccountsDialog::Closed;
        cx.notify();
    });
    assert_eq!(open_dialog(&shell, vcx), None);
    app.read_with(vcx, |app, _| assert!(app.settings.open()));
    assert!(shown(vcx, "settings-page-account"));
}

#[gpui_kit::test]
fn log_out_asks_before_signing_out(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = new_app_sized(cx, 1100., 1600.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.demo_settings(Page::Account, cx);
        cx.notify();
    });
    frames(vcx);
    vcx.update(|window, cx| window.click("settings-row-log-out", cx));
    assert_eq!(open_dialog(&shell, vcx), Some(DialogKind::LogOut));
    vcx.update(|window, cx| window.click("log-out-cancel", cx));
    assert_eq!(open_dialog(&shell, vcx), None);
    app.read_with(vcx, |app, _| {
        assert!(app.settings.open());
        assert!(
            !app.settings
                .box_open(crate::ui::settings_state::SettingsBox::LogOut)
        );
    });
}

#[gpui_kit::test]
fn opening_a_chat_closes_settings(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Calls), cx);
        cx.notify();
    });
    frames(vcx);
    let chat = app.read_with(vcx, |app, _| {
        app.session()
            .and_then(|s| s.chats.keys().min().copied())
            .map(ChatId)
            .expect("a demo chat")
    });
    app.update_in(vcx, |app, window, cx| {
        app.select_listed_chat(chat, window, cx)
    });
    frames(vcx);
    app.read_with(vcx, |app, _| assert!(!app.settings.open()));
    assert!(!shown(vcx, "settings-window"));
}

#[gpui_kit::test]
fn a_narrow_window_shows_the_list_then_a_page_with_a_way_back(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 600.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    assert!(shown(vcx, "settings-sidebar"));
    assert!(!shown(vcx, "settings-page-account"));
    app.update(vcx, |app, cx| app.show_settings_page(Page::Calls, cx));
    frames(vcx);
    assert!(!shown(vcx, "settings-sidebar"));
    assert!(shown(vcx, "settings-page-calls"));
    vcx.update(|window, cx| window.click("settings-page-back", cx));
    frames(vcx);
    assert!(shown(vcx, "settings-sidebar"));
    app.read_with(vcx, |app, _| {
        assert!(app.settings.open());
        assert_eq!(app.settings.page(), None);
    });
}

fn query(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> String {
    app.read_with(vcx, |app, cx| app.settings.search.query(cx))
}

fn focus_toast_action(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) {
    crate::ui::app_render::pin_toasts_for_tests();
    app.update(vcx, |app, cx| {
        app.set_note(
            crate::ui::status_note::StatusNote::info("Saved to Downloads")
                .with_reveal(std::path::PathBuf::from("clip.mp4")),
        );
        cx.notify();
    });
    frames(vcx);
    vcx.update(|window, cx| {
        for _ in 0..64 {
            if window.find("status-toast-action").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find("status-toast-action").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn settings_search_shortcut_works_from_the_toast_action(cx: &mut TestAppContext) {
    let shortcuts = if cfg!(target_os = "macos") {
        ["cmd-k", "cmd-f"]
    } else {
        ["ctrl-k", "ctrl-f"]
    };
    for shortcut in shortcuts {
        let (app, _, mut vcx) = new_app(cx, 1100.);
        app.update(&mut vcx, |app, cx| app.open_settings(Some(Page::Calls), cx));
        frames(&mut vcx);
        focus_toast_action(&app, &mut vcx);

        vcx.simulate_keystrokes(shortcut);
        vcx.simulate_input("proxy");
        frames(&mut vcx);

        assert_eq!(query(&app, &mut vcx), "proxy", "{shortcut}");
        assert!(shown(&mut vcx, "settings-search-results"));
        assert!(!app.read_with(&vcx, |app, _| app.search_is_open()
            || app.chat_search_is_open()));
    }
}

#[gpui_kit::test]
fn settings_search_escape_clears_the_query_from_the_toast_action(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    app.update_in(&mut vcx, |app, window, cx| {
        app.open_settings(Some(Page::Calls), cx);
        app.focus_settings_search(None, window, cx);
    });
    frames(&mut vcx);
    vcx.simulate_input("proxy");
    frames(&mut vcx);
    focus_toast_action(&app, &mut vcx);
    assert_eq!(query(&app, &mut vcx), "proxy");
    assert!(shown(&mut vcx, "settings-search-results"));

    vcx.simulate_keystrokes("escape");
    frames(&mut vcx);
    assert_eq!(query(&app, &mut vcx), "");
    assert!(shown(&mut vcx, "settings-page-calls"));
    assert!(app.read_with(&vcx, |app, _| app.settings.open()));
}

#[gpui_kit::test]
fn settings_search_escape_preserves_the_chat_search_behind_it(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    app.update_in(&mut vcx, |app, window, cx| app.open_search_ui(window, cx));
    frames(&mut vcx);
    vcx.simulate_input("demo");
    frames(&mut vcx);
    let chat_query = |app: &QuillApp, _: &gpui_kit::App| {
        app.session()
            .filter(|s| s.search.search.is_open())
            .map(|s| s.search.search.query.clone())
    };
    assert_eq!(app.read_with(&vcx, chat_query).as_deref(), Some("demo"));
    app.update_in(&mut vcx, |app, window, cx| {
        app.open_settings(Some(Page::Calls), cx);
        app.focus_settings_search(None, window, cx);
    });
    frames(&mut vcx);
    vcx.simulate_input("proxy");
    frames(&mut vcx);
    assert_eq!(query(&app, &mut vcx), "proxy");

    vcx.simulate_keystrokes("escape");
    frames(&mut vcx);
    assert_eq!(query(&app, &mut vcx), "");
    assert!(shown(&mut vcx, "settings-page-calls"));
    assert_eq!(app.read_with(&vcx, chat_query).as_deref(), Some("demo"));

    vcx.simulate_keystrokes("escape");
    frames(&mut vcx);
    assert!(!app.read_with(&vcx, |app, _| app.settings.open()));
    assert_eq!(app.read_with(&vcx, chat_query).as_deref(), Some("demo"));
}

#[gpui_kit::test]
fn typing_searches_and_enter_opens_the_best_match(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    vcx.update(|window, cx| {
        let focus = app.read(cx).settings.focus.clone();
        window.focus(&focus, cx);
    });
    vcx.simulate_keystrokes("p");
    vcx.simulate_input("roxy");
    frames(vcx);
    assert_eq!(query(&app, vcx), "proxy");
    assert!(shown(vcx, "settings-search-results"));
    assert!(!shown(vcx, "settings-page-account"));
    vcx.simulate_keystrokes("enter");
    frames(vcx);
    assert_eq!(query(&app, vcx), "");
    assert!(shown(vcx, "settings-page-connection"));
    app.read_with(vcx, |app, _| {
        let recent = app.settings.search.recent_ids();
        assert!(
            recent
                .first()
                .is_some_and(|id| id.starts_with("connection")),
            "{recent:?}"
        );
    });
}

#[gpui_kit::test]
fn explicit_sidebar_navigation_exits_settings_search(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    app.update(&mut vcx, |app, cx| app.open_settings(None, cx));
    vcx.update(|window, _| window.set_a11y_forced(true));
    frames(&mut vcx);
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    });
    vcx.simulate_input("proxy");
    frames(&mut vcx);
    assert!(shown(&mut vcx, "settings-search-results"));

    let appearance = vcx.update(|window, _| {
        gpui_base::test_support::snapshots(window)
            .into_iter()
            .find(|item| {
                item.visible()
                    && item.role() == Some(gpui_kit::Role::TreeItem)
                    && item.label() == Some(quill::lang::tr(Page::Appearance.title()))
            })
            .map(|item| item.bounds().center())
    });
    vcx.simulate_click(
        appearance.expect("visible Appearance destination"),
        gpui_kit::Modifiers::default(),
    );
    frames(&mut vcx);
    assert_eq!(query(&app, &mut vcx), "");
    assert!(shown(&mut vcx, "settings-page-appearance"));
    assert!(!shown(&mut vcx, "settings-search-results"));
}

#[gpui_kit::test]
fn automatic_updates_are_off_until_enabled_in_system_settings(cx: &mut TestAppContext) {
    let _forced = quill::update_install::force_answers();
    quill::updater::force_check_failure(Some("automatic check fixture"));
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 1050.);
    app.update(&mut vcx, |app, cx| {
        app.start_update_checks(cx);
        assert!(!app.preferences.automatic_updates);
        assert!(app.preferences.update_recheck.is_none());
        assert_eq!(
            app.preferences.update_state,
            quill::updater::UpdateState::Idle
        );
        app.open_settings(Some(Page::System), cx);
    });
    frames(&mut vcx);
    vcx.update(|window, cx| {
        window.click("quill-automatic-updates", cx);
    });
    frames(&mut vcx);
    app.read_with(&vcx, |app, _| {
        assert!(app.preferences.automatic_updates);
        assert!(app.preferences.update_recheck.is_some());
        assert_eq!(
            app.preferences.update_state,
            quill::updater::UpdateState::Failed("automatic check fixture")
        );
    });
    vcx.update(|window, cx| {
        window.click("quill-automatic-updates", cx);
    });
    frames(&mut vcx);
    app.read_with(&vcx, |app, _| {
        assert!(!app.preferences.automatic_updates);
        assert!(app.preferences.update_recheck.is_none());
    });
    quill::updater::force_check_failure(Some("offline fixture"));
    vcx.update(|window, cx| {
        window.click("quill-update-button", cx);
    });
    frames(&mut vcx);
    app.read_with(&vcx, |app, _| {
        assert_eq!(
            app.preferences.update_state,
            quill::updater::UpdateState::Failed("offline fixture")
        );
    });
}

#[gpui_kit::test]
fn narrow_settings_search_has_a_visible_cancel(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app_sized(cx, 600., 480.);
    app.update(&mut vcx, |app, cx| app.open_settings(Some(Page::Calls), cx));
    frames(&mut vcx);
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    });
    vcx.simulate_input("proxy");
    frames(&mut vcx);
    assert!(shown(&mut vcx, "settings-search-results"));

    vcx.update(|window, cx| {
        assert!(window.try_find("search").is_none());
        window.click("settings-search-cancel", cx);
    });
    frames(&mut vcx);
    assert_eq!(query(&app, &mut vcx), "");
    assert!(shown(&mut vcx, "settings-page-calls"));
    assert!(!shown(&mut vcx, "settings-search-results"));
}

#[gpui_kit::test]
fn settings_search_reveals_keyboard_selection_at_both_scales(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-settings-search-scroll");
    let _access = quill::locks::lock_or_recover(&crate::ui::agent_state::TEST_LOCK);
    for scale in [100, 200] {
        let (app, _, mut vcx) = new_app_sized(cx, 600., 480.);
        app.update(&mut vcx, |app, cx| {
            app.set_appearance(cx, |appearance| appearance.interface_scale_pct = scale);
            app.open_settings(Some(Page::Calls), cx);
        });
        frames(&mut vcx);
        vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-f"
        } else {
            "ctrl-f"
        });
        vcx.simulate_input("a");
        frames(&mut vcx);
        let hits = app.update(&mut vcx, |app, cx| app.settings_search_ids(cx));
        let last = hits.len().checked_sub(1).expect("search hits");
        let bounds = |vcx: &mut VisualTestContext, index| {
            vcx.update(|window, _| window.find(("settings-search-hit", index)).bounds())
        };
        let viewport = vcx
            .debug_bounds("settings-search-results")
            .expect("results viewport");
        assert!(bounds(&mut vcx, last).bottom() > viewport.bottom());

        let assert_revealed = |vcx: &mut VisualTestContext, index| {
            frames(vcx);
            vcx.update(|window, cx| window.simulate_next_frame(cx));
            frames(vcx);
            app.read_with(vcx, |app, _| {
                assert_eq!(app.settings.search.selected(), index)
            });
            let row = bounds(vcx, index);
            assert!(
                row.top() >= viewport.top() && row.bottom() <= viewport.bottom(),
                "row {index} at {scale}%: {row:?} outside {viewport:?}"
            );
        };

        let below_fold = (1..=last)
            .find(|&index| bounds(&mut vcx, index).bottom() > viewport.bottom())
            .expect("a result below the fold");
        for index in 1..=below_fold {
            vcx.simulate_keystrokes("down");
            assert_revealed(&mut vcx, index);
        }
        for index in (0..below_fold).rev() {
            vcx.simulate_keystrokes("up");
            assert_revealed(&mut vcx, index);
        }
        vcx.simulate_keystrokes("up");
        assert_revealed(&mut vcx, last);
        let picked = app.update(&mut vcx, |app, cx| {
            app.settings_search_ids(cx).get(last).copied()
        });
        vcx.simulate_keystrokes("enter");
        frames(&mut vcx);
        assert!(!shown(&mut vcx, "settings-search-results"));
        app.read_with(&vcx, |app, _| {
            assert_eq!(
                app.settings.search.recent_ids().first().map(String::as_str),
                picked
            );
        });
    }
}

#[gpui_kit::test]
fn esc_clears_the_search_before_leaving_settings(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Calls), cx);
        cx.notify();
    });
    frames(vcx);
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    });
    vcx.simulate_input("notif");
    frames(vcx);
    assert!(shown(vcx, "settings-search-results"));
    vcx.simulate_keystrokes("down up down");
    app.read_with(vcx, |app, _| assert_eq!(app.settings.search.selected(), 1));
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    assert_eq!(query(&app, vcx), "");
    assert!(shown(vcx, "settings-page-calls"));
    app.read_with(vcx, |app, _| assert!(app.settings.open()));
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    app.read_with(vcx, |app, _| assert!(!app.settings.open()));
}

#[gpui_kit::test]
fn closing_settings_drops_the_search_text_for_the_next_open(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Calls), cx);
        cx.notify();
    });
    frames(vcx);
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    });
    vcx.simulate_input("notif");
    frames(vcx);
    assert_eq!(query(&app, vcx), "notif");
    app.update(vcx, |app, cx| {
        app.close_settings();
        cx.notify();
    });
    frames(vcx);
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    assert_eq!(query(&app, vcx), "");
    assert!(shown(vcx, "settings-sidebar"));
}

#[gpui_kit::test]
fn a_narrow_window_shows_results_in_place_of_the_list(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 600.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    });
    vcx.simulate_input("language");
    frames(vcx);
    assert!(shown(vcx, "settings-search-results"));
    assert!(!shown(vcx, "settings-sidebar"));
    vcx.simulate_keystrokes("enter");
    frames(vcx);
    assert!(shown(vcx, "settings-page-language"));
}

#[gpui_kit::test]
fn account_rows_open_their_editors(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = new_app_sized(cx, 1100., 1600.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.demo_settings(Page::Account, cx);
        cx.notify();
    });
    frames(vcx);
    vcx.update(|window, cx| window.click("settings-row-name", cx));
    assert_eq!(open_dialog(&shell, vcx), Some(DialogKind::EditProfile));
    app.update(vcx, |app, cx| app.close_edit_profile_dialog(cx));
    assert_eq!(open_dialog(&shell, vcx), None);
    vcx.update(|window, cx| window.click("settings-row-name-color", cx));
    assert!(open_dialog(&shell, vcx).is_some());
    app.read_with(vcx, |app, _| assert!(app.settings.open()));
}

#[gpui_kit::test]
fn notifications_live_on_their_page_and_reset_asks_first(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = new_app_sized(cx, 1100., 3000.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.demo_settings(Page::Account, cx);
        cx.notify();
    });
    frames(vcx);
    app.update(vcx, |app, cx| {
        app.show_settings_page(Page::Notifications, cx)
    });
    frames(vcx);
    assert!(shown(vcx, "settings-page-notifications"));
    assert_eq!(open_dialog(&shell, vcx), None, "no box opens over the page");

    vcx.update(|window, cx| window.click("settings-row-reset-notifications", cx));
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.notify.notifications_confirm.is_some()));

    // Leaving the page drops the pending reset.
    app.update(vcx, |app, cx| app.show_settings_page(Page::Account, cx));
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.notify.notifications_confirm.is_none()));
}

#[gpui_kit::test]
fn privacy_rules_open_over_the_page_and_esc_closes_them_first(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.demo_settings(Page::Account, cx);
        app.show_settings_page(Page::Privacy, cx);
    });
    frames(vcx);
    assert!(shown(vcx, "settings-page-privacy"));
    vcx.update(|window, cx| window.click("privacy-rule-userPrivacySettingShowStatus", cx));
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.privacy.layer.editor().is_some()));

    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-k cmd-f"
    } else {
        "ctrl-k ctrl-f"
    });
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.privacy.layer.editor().is_some()));
    assert!(!shown(vcx, "settings-search-results"));
    assert!(!app.read_with(vcx, |app, _| app.search_is_open()
        || app.chat_search_is_open()));

    vcx.simulate_keystrokes("escape");
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.privacy.layer.editor().is_none()));
    assert!(shown(vcx, "settings-page-privacy"), "the page stays");
}

#[gpui_kit::test]
fn auto_download_box_opens_in_the_page_and_leaving_drops_it(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        app.demo_ready_storage_usage(window, cx)
    });
    frames(vcx);
    assert!(shown(vcx, "settings-page-data"));
    let open = |app: &Entity<QuillApp>, vcx: &mut VisualTestContext| {
        app.read_with(vcx, |app, _| app.settings.auto_download_editor.is_open())
    };
    vcx.update(|window, cx| window.click("auto-download-open-private", cx));
    frames(vcx);
    assert!(open(&app, vcx));
    vcx.update(|window, cx| window.click("auto-download-cancel", cx));
    frames(vcx);
    assert!(!open(&app, vcx), "cancel returns to the overview");

    vcx.update(|window, cx| window.click("auto-download-open-channels", cx));
    frames(vcx);
    assert!(open(&app, vcx));
    app.update(vcx, |app, cx| app.show_settings_page(Page::Connection, cx));
    frames(vcx);
    assert!(!open(&app, vcx), "leaving the page closes the box");
    assert!(shown(vcx, "settings-page-connection"));
}

#[gpui_kit::test]
fn devices_page_esc_leaves_session_details_before_the_page(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| app.demo_ready_sessions(window, cx));
    frames(vcx);
    assert!(shown(vcx, "settings-page-devices"));
    app.update(vcx, |app, cx| {
        let first = app
            .session()
            .and_then(|s| s.settings.sessions.data())
            .and_then(|list| list.first().map(|s| s.id));
        if let Some(id) = first {
            app.privacy.devices.open_details(id);
        }
        cx.notify();
    });
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.privacy.devices.details().is_some()));

    vcx.simulate_keystrokes("escape");
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.privacy.devices.details().is_none()));
    assert!(shown(vcx, "settings-page-devices"), "the page stays");
}

/// Round 8, 2i: an armed "Press a key" goes with the Calls page. Left
/// armed, the next key typed anywhere became the push-to-talk key.
#[gpui_kit::test]
fn leaving_the_calls_page_disarms_the_push_to_talk_capture(cx: &mut TestAppContext) {
    let (app, _shell, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    let armed = |app: &Entity<QuillApp>, vcx: &mut VisualTestContext| {
        app.read_with(vcx, |app, _| app.preferences.keybinding.ptt_armed())
    };
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Calls), cx);
        app.preferences.keybinding.toggle_ptt_capture();
        app.switch_settings_page(Page::Privacy, cx);
    });
    assert!(!armed(&app, vcx), "another page");
    app.update(vcx, |app, cx| {
        app.switch_settings_page(Page::Calls, cx);
        app.preferences.keybinding.toggle_ptt_capture();
        app.close_settings();
    });
    assert!(!armed(&app, vcx), "Settings closed");
}

#[gpui_kit::test]
fn the_reset_statistics_confirm_does_not_come_back_with_the_page(cx: &mut TestAppContext) {
    use crate::ui::dialogs::data_extra::NetworkReset;
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        app.demo_ready_storage_usage(window, cx)
    });
    frames(vcx);
    app.update(vcx, |app, _| {
        app.privacy.extra.network_reset = NetworkReset::Confirming;
    });
    app.update(vcx, |app, cx| app.show_settings_page(Page::Connection, cx));
    frames(vcx);
    app.update(vcx, |app, cx| app.show_settings_page(Page::DataStorage, cx));
    frames(vcx);
    assert_eq!(
        app.read_with(vcx, |app, _| app.privacy.extra.network_reset.clone()),
        NetworkReset::Idle,
        "Reset is not armed again"
    );
}

#[gpui_kit::test]
fn clear_selected_keeps_the_ticks_until_the_clear_went_out(cx: &mut TestAppContext) {
    use crate::ui::dialogs::local_storage::StorageClear;
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        app.demo_ready_storage_usage(window, cx)
    });
    frames(vcx);
    app.update(vcx, |app, cx| {
        app.settings.storage_selected.insert("fileTypePhoto");
        app.settings.storage_confirm = Some(StorageClear::Selected);
        app.run_storage_clear(cx);
    });
    // The demo "sends" it: the ticks go with a clear that went out.
    assert!(app.read_with(vcx, |app, _| app.settings.storage_selected.is_empty()));
}

#[gpui_kit::test]
fn a_session_box_whose_session_left_the_list_is_not_a_layer(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    frames(vcx);
    app.update(vcx, |app, _| {
        app.privacy.devices.open_details(i64::MAX);
    });
    assert!(
        !app.read_with(vcx, |app, _| app.sessions_layer_open()),
        "Esc is not spent on an invisible layer"
    );
}
