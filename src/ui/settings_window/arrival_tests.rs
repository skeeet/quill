//! Landing on a setting from search, in the real settings window.

use crate::ui::app::QuillApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use quill::agent::access;
use quill::ids::AccountKey;
use quill::settings_catalog::{self, Page, Platforms, Target};

fn new_app(cx: &mut TestAppContext) -> (Entity<QuillApp>, VisualTestContext) {
    let root = quill::scratch::process_dir("quill-settings-arrival");
    let _ = std::fs::create_dir_all(&root);
    quill::settings::use_isolated_app_root(root);
    cx.update(gpui_kit::init);
    cx.update(crate::ui::bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QuillApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
        });
        let shell = cx.new(|_| QuillShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, vcx)
}

/// Opens the result for `id` and renders until the page has settled.
fn land(app: &Entity<QuillApp>, vcx: &mut VisualTestContext, id: &str) {
    let target = settings_catalog::target(id).expect("catalog id");
    app.update_in(vcx, |app, window, cx| {
        app.open_settings(None, cx);
        app.open_search_target(target, window, cx);
    });
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

#[gpui_kit::test]
fn a_result_centers_its_row_on_the_page(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    land(&app, vcx, "notifications.reset_all");
    app.read_with(vcx, |app, _| {
        let arrival = app.settings.arrival.as_ref().expect("arrival");
        let row = arrival.landed_row().expect("the row was found");
        let viewport = app.settings.page_scroll.bounds();
        assert!(app.settings.page_scroll.offset().y < px(0.));
        assert!(row.top() >= viewport.top() && row.bottom() <= viewport.bottom());
    });
}

#[gpui_kit::test]
fn a_page_result_opens_at_the_top_without_a_highlight(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    land(&app, vcx, "notifications.reset_all");
    land(&app, vcx, "privacy");
    app.read_with(vcx, |app, _| {
        assert!(app.settings.arrival.is_none());
        assert_eq!(app.settings.page_scroll.offset().y, px(0.));
    });
}

#[gpui_kit::test]
fn reopening_settings_starts_at_the_top(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    land(&app, vcx, "notifications.reset_all");
    app.update(vcx, |app, _| app.close_settings());
    app.read_with(vcx, |app, _| {
        assert_eq!(app.settings.page_scroll.offset().y, px(0.));
    });
}

#[gpui_kit::test]
fn every_setting_has_a_place_to_land(cx: &mut TestAppContext) {
    // Agent access is process-wide, and Advanced's switch for it shows only
    // while it is off: hold it off while the tests that turn it on wait.
    let _guard = quill::locks::lock_or_recover(&crate::ui::agent_state::TEST_LOCK);
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    crate::ui::agent_state::reset_for_test(&AccountKey::primary());
    access::set_enabled(false);
    let mut lost = Vec::new();
    for entry in settings_catalog::all() {
        if !entry.platforms.contains(Platforms::current()) || !Target::Entry(entry).shown(false) {
            continue;
        }
        land(&app, vcx, entry.id);
        let found = app.read_with(vcx, |app, _| {
            app.settings
                .arrival
                .as_ref()
                .is_some_and(|arrival| arrival.landed_row().is_some())
        });
        if !found {
            lost.push(entry.id);
        }
    }
    assert!(lost.is_empty(), "no spot for {lost:?}");
}

#[gpui_kit::test]
fn every_agent_access_setting_has_a_place_to_land(cx: &mut TestAppContext) {
    let _guard = quill::locks::lock_or_recover(&crate::ui::agent_state::TEST_LOCK);
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    crate::ui::agent_state::reset_for_test(&AccountKey::primary());
    access::set_enabled(true);
    let mut lost = Vec::new();
    let mut tried = 0;
    for entry in settings_catalog::all() {
        if entry.page != Page::AgentAccess || !Target::Entry(entry).shown(true) {
            continue;
        }
        tried += 1;
        land(&app, vcx, entry.id);
        let found = app.read_with(vcx, |app, _| {
            app.settings
                .arrival
                .as_ref()
                .is_some_and(|arrival| arrival.landed_row().is_some())
        });
        if !found {
            lost.push(entry.id);
        }
    }
    access::set_enabled(false);
    assert!(tried > 0);
    assert!(lost.is_empty(), "no spot for {lost:?}");
}

#[gpui_kit::test]
fn the_wash_ends_when_the_frame_clock_passes_its_length(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    land(&app, vcx, "notifications.reset_all");
    app.read_with(vcx, |app, _| assert!(app.settings.arrival.is_some()));
    vcx.executor()
        .advance_clock(std::time::Duration::from_millis(2100));
    vcx.update(|window, cx| window.render_frame(cx));
    app.read_with(vcx, |app, _| assert!(app.settings.arrival.is_none()));
}

fn render_settings(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

#[gpui_kit::test]
fn appearance_surfaces_layout_density_and_interface_scale_before_wallpapers(
    cx: &mut TestAppContext,
) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-appearance-order");
    let (app, mut vcx) = new_app(cx);
    app.update(&mut vcx, |app, cx| {
        app.set_appearance(cx, |appearance| {
            appearance.density = quill::density::Density::Standard
        });
        app.open_settings(Some(Page::Appearance), cx);
        cx.notify();
    });
    render_settings(&mut vcx);
    vcx.update(|window, _| {
        let layout = window.find("appearance-layout-section");
        let density = window.find("appearance-compact-mode");
        let scale = window.find("appearance-scale-controls");
        let wallpaper = window.find("appearance-wallpaper-controls");
        assert!(
            layout.bounds().bottom() <= density.bounds().top()
                && density.bounds().bottom() <= scale.bounds().top()
                && scale.bounds().bottom() <= wallpaper.bounds().top(),
            "Appearance starts with Layout, Density, and Interface scale"
        );
        assert!(layout.visible() && density.visible() && scale.visible());
    });
    vcx.update(|window, cx| {
        assert_eq!(
            window.find("appearance-density-value").label(),
            Some("Standard")
        );
        window.click("appearance-compact-mode", cx);
    });
    render_settings(&mut vcx);
    assert_eq!(
        vcx.update(|window, _| window
            .find("appearance-density-value")
            .label()
            .map(str::to_owned)),
        Some("Compact".into())
    );
}

#[gpui_kit::test]
fn appearance_search_still_reveals_compact_and_layout(cx: &mut TestAppContext) {
    use quill::lang::{self, PackValue, Snapshot};
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-appearance-search");
    let (app, mut vcx) = new_app(cx);
    for (width, scale, query, target) in [
        (1100., 100, "Compact mode", "appearance-compact-mode"),
        (570., 150, "Layout", "appearance-layout-section"),
    ] {
        if scale == 150 {
            lang::isolate_thread();
            let mut pack = Snapshot::new("de-appearance", "de", false);
            pack.layer([
                ("qll_prefs_layout_and_density", &PackValue::Ordinary("Anordnung und Abstände der Bedienelemente".into())),
                ("qll_prefs_layout_classic_about", &PackValue::Ordinary("Nebeneinander angeordnete Bereiche mit klaren Trennlinien zwischen der Chatliste und den Nachrichten.".into())),
            ]);
            lang::install(Some(pack));
        }
        vcx.simulate_resize(size(px(width), px(780.)));
        app.update_in(&mut vcx, |app, window, cx| {
            app.set_appearance(cx, |appearance| appearance.interface_scale_pct = scale);
            app.open_settings(None, cx);
            app.clear_settings_search(window, cx);
            cx.notify();
        });
        render_settings(&mut vcx);
        app.update_in(&mut vcx, |app, window, cx| {
            app.focus_settings_search(None, window, cx);
        });
        render_settings(&mut vcx);
        vcx.simulate_input(query);
        render_settings(&mut vcx);
        vcx.simulate_keystrokes("enter");
        render_settings(&mut vcx);
        let (highlight, page) = app.read_with(&vcx, |app, _| {
            assert_eq!(app.settings.page(), Some(Page::Appearance));
            let highlight = app
                .settings
                .arrival
                .as_ref()
                .and_then(|arrival| arrival.landed_row())
                .expect("the selected result highlights a control");
            (highlight, app.settings.page_scroll.bounds())
        });
        vcx.update(|window, _| {
            let control = window.find(target);
            assert!(control.visible());
            assert!(highlight.contains(&control.bounds().center()));
            assert!(control.bounds().right() <= page.right() + px(1.));
        });
    }
    lang::install(None);
    crate::ui::interface_zoom::set_initial_zoom(1.);
}
