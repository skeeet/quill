#![cfg(test)]
#![cfg(feature = "demo-capture")]
//! The window's shortcuts keep working after the element that had the
//! keyboard goes away, in both layouts (`keyboard_home.rs`). GPUI runs a
//! key's action along the focused element's path; a focus left on Settings
//! after it closed cut every root shortcut off, ⌘, included.

use crate::ui::app::QuillApp;
use crate::ui::appearance::own_appearance_prefs;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Action, AppContext, Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, point, px,
    size,
};
use quill::layout_style::LayoutStyle;

/// ⌘, on macOS, Ctrl+, elsewhere.
const SETTINGS_CHORD: &str = if cfg!(target_os = "macos") {
    "cmd-,"
} else {
    "ctrl-,"
};

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

/// The main window over the chat-list fixture, focused as `main.rs` does.
fn new_app(cx: &mut TestAppContext, layout: LayoutStyle) -> (Entity<QuillApp>, VisualTestContext) {
    new_app_with_fixture(cx, layout, "ready-chats")
}

fn new_app_with_fixture(
    cx: &mut TestAppContext,
    layout: LayoutStyle,
    fixture: &'static str,
) -> (Entity<QuillApp>, VisualTestContext) {
    quill::settings::use_isolated_app_root(quill::scratch::process_dir("quill-app-shortcuts"));
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    crate::ui::interface_zoom::set_initial_zoom(1.);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named(fixture);
    let handle = cx.open_window(size(px(1200.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| QuillApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        let shell = cx.new(|_| QuillShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QuillApp> = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    app.update(&mut vcx, |app, cx| {
        app.set_appearance(cx, |appearance| appearance.layout = layout);
    });
    frames(&mut vcx);
    (app, vcx)
}

/// The app-wide shortcuts: Quill's bindings with no key context.
fn app_wide_actions(vcx: &mut VisualTestContext) -> Vec<Box<dyn Action>> {
    vcx.update(|_, cx| {
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        let mut actions: Vec<Box<dyn Action>> = Vec::new();
        for binding in keymap.bindings() {
            let name = binding.action().name();
            if binding.predicate().is_none()
                && name.starts_with("quill_ui::")
                && !actions.iter().any(|action| action.name() == name)
            {
                actions.push(binding.action().boxed_clone());
            }
        }
        actions
    })
}

/// The app-wide actions the focused element's path reaches.
fn reachable(vcx: &mut VisualTestContext, actions: &[Box<dyn Action>]) -> Vec<&'static str> {
    vcx.update(|window, cx| {
        actions
            .iter()
            .filter(|action| window.is_action_available(action.as_ref(), cx))
            .map(|action| action.name())
            .collect()
    })
}

fn settings_open(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> bool {
    app.read_with(vcx, |app, _| app.settings.open())
}

fn first_chat(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> quill::ids::ChatId {
    app.update_in(vcx, |app, _, _| {
        let session = app.demo_session.as_ref().expect("demo session");
        quill::ids::ChatId(*session.chats.keys().min().expect("a chat"))
    })
}

/// ⌘, opens Settings, a click lands inside it (its page takes the
/// keyboard), the back arrow closes it: every shortcut still reaches its
/// action, and ⌘, opens Settings again. Returns the shortcuts reached.
fn settings_closed_after_a_click(
    layout: LayoutStyle,
    cx: &mut TestAppContext,
) -> Vec<&'static str> {
    let (app, mut vcx) = new_app(cx, layout);
    let vcx = &mut vcx;
    let actions = app_wide_actions(vcx);
    let before = reachable(vcx, &actions);
    assert!(before.contains(&"quill_ui::OpenSettings"), "{before:?}");

    vcx.simulate_keystrokes(SETTINGS_CHORD);
    frames(vcx);
    assert!(settings_open(&app, vcx));
    let page = vcx.debug_bounds("settings-window").expect("settings drawn");
    vcx.simulate_click(
        point(page.right() - px(40.), page.bottom() - px(20.)),
        Modifiers::default(),
    );
    frames(vcx);
    app.update(vcx, |app, _| app.close_settings());
    frames(vcx);

    assert_eq!(reachable(vcx, &actions), before);
    vcx.simulate_keystrokes(SETTINGS_CHORD);
    frames(vcx);
    assert!(settings_open(&app, vcx), "⌘, after Settings closed");
    before
}

#[gpui_kit::test]
fn shortcuts_survive_settings_closing_in_classic(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-shortcuts-classic");
    settings_closed_after_a_click(LayoutStyle::Classic, cx);
}

/// Every app-wide shortcut a window reaches in Classic it reaches in
/// Floating too, through the same Settings round trip.
#[gpui_kit::test]
fn floating_reaches_the_shortcuts_classic_does(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-shortcuts-floating");
    let classic = settings_closed_after_a_click(LayoutStyle::Classic, cx);
    let floating = settings_closed_after_a_click(LayoutStyle::Floating, cx);
    assert_eq!(floating, classic);
}

/// The composer has the keyboard and Settings opens from a menu, covering
/// it: Escape closes Settings, and the composer has the keyboard again.
#[gpui_kit::test]
fn settings_over_the_composer_takes_the_keyboard(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-shortcuts-composer");
    let (app, mut vcx) = new_app(cx, LayoutStyle::Floating);
    let vcx = &mut vcx;
    let chat = first_chat(&app, vcx);
    app.update_in(vcx, |app, window, cx| {
        app.select_chat_with(chat, false, window, cx);
        app.composer.update(cx, |input, cx| input.focus(window, cx));
    });
    frames(vcx);
    app.update_in(vcx, |app, window, cx| {
        app.navigate(
            crate::ui::navigation::NavigationAction::Settings,
            window,
            cx,
        );
    });
    frames(vcx);

    vcx.simulate_keystrokes("escape");
    frames(vcx);
    assert!(!settings_open(&app, vcx), "Escape closes Settings");
    let composer_focused = vcx.update(|window, cx| {
        app.read(cx)
            .composer
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    });
    assert!(composer_focused);
}

#[gpui_kit::test]
fn conversation_header_exposes_one_primary_info_disclosure(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-header-info-disclosure");
    for (fixture, profile_entry) in [
        ("ready-info-group", "View group info"),
        ("ready-chats", "View profile"),
    ] {
        let (app, mut vcx) = new_app_with_fixture(cx, LayoutStyle::Classic, fixture);
        app.update(&mut vcx, |app, cx| app.close_info_panel(cx));
        frames(&mut vcx);
        let chat = app.read_with(&vcx, |app, _| app.open_chat_id());
        let info = app.read_with(&vcx, |app, _| {
            chat.and_then(|chat| app.session()?.chat_info_target(chat))
        });
        assert!(info.is_some(), "{fixture} has an inspector");
        let click = |vcx: &mut VisualTestContext, id: &'static str| {
            vcx.update(|window, cx| window.click(id, cx));
            frames(vcx);
        };

        click(&mut vcx, "chat-more-menu");
        let entries = vcx.update(|window, _| {
            gpui_base::test_support::snapshots(window)
                .into_iter()
                .filter(|node| node.visible() && node.role() == Some(gpui_kit::Role::MenuItem))
                .filter_map(|node| node.label().map(str::to_owned))
                .collect::<Vec<_>>()
        });
        assert!(!entries.is_empty(), "the More menu opened in {fixture}");
        assert!(
            !entries.iter().any(|label| label == profile_entry),
            "the More menu repeats the visible Info button in {fixture}"
        );
        let outside = vcx.update(|window, _| {
            let size = window.viewport_size();
            point(size.width - px(8.), size.height - px(14.))
        });
        vcx.simulate_click(outside, Modifiers::none());
        frames(&mut vcx);
        assert_eq!(app.read_with(&vcx, |app, _| app.open_chat_id()), chat);

        assert!(vcx.update(|window, _| {
            let info = window.find("chat-info-toggle");
            info.label() == Some("Show info") && info.expanded() == Some(false)
        }));
        let windows = vcx.windows();
        click(&mut vcx, "chat-info-toggle");
        assert_eq!(app.read_with(&vcx, |app, _| app.shown_info_target()), info);
        assert!(vcx.update(|window, _| {
            let info = window.find("chat-info-toggle");
            info.label() == Some("Hide info") && info.expanded() == Some(true)
        }));
        vcx.update(|window, cx| window.press("escape", cx));
        frames(&mut vcx);
        assert!(!app.read_with(&vcx, |app, _| app.info_panel_open()));
        assert_eq!(
            vcx.update(|window, _| window.find("chat-info-toggle").focused()),
            Some(true)
        );
        assert_eq!(app.read_with(&vcx, |app, _| app.open_chat_id()), chat);
        assert_eq!(vcx.windows(), windows);
        click(&mut vcx, "conversation-identity");
        assert!(app.read_with(&vcx, |app, _| app.info_panel_open()));
        click(&mut vcx, "chat-info-toggle");

        vcx.simulate_resize(size(px(540.), px(640.)));
        frames(&mut vcx);
        vcx.update(|window, _| {
            let find = window.find("chat-find");
            let info = window.find("chat-info-toggle");
            let more = window.find("chat-more-menu");
            assert!(
                find.visible() && info.visible() && more.visible(),
                "{fixture}"
            );
            assert!(find.bounds().right() <= info.bounds().left());
            assert!(info.bounds().right() <= more.bounds().left());
            for id in ["chat-call", "chat-voice-chat"] {
                if let Some(call) = window.try_find(id) {
                    assert!(call.visible() && call.label().is_some());
                    assert!(find.bounds().right() <= call.bounds().left());
                    assert!(call.bounds().right() <= info.bounds().left());
                }
            }
        });

        let before = vcx.windows();
        app.update_in(&mut vcx, |app, window, cx| {
            if let Some(chat) = chat {
                app.open_chat_window_at(chat, None, window, cx);
            }
        });
        vcx.run_until_parked();
        let separate = vcx
            .windows()
            .into_iter()
            .find(|window| !before.contains(window));
        assert!(separate.is_some(), "the chat has a separate window");
        if let Some(separate) = separate {
            let mut other = VisualTestContext::from_window(separate, cx);
            frames(&mut other);
            assert!(other.update(|window, _| window.try_find("chat-info-toggle").is_none()));
            click(&mut other, "chat-more-menu");
            assert!(
                other.update(|window, _| {
                    gpui_base::test_support::snapshots(window)
                        .into_iter()
                        .any(|node| {
                            node.visible()
                                && node.role() == Some(gpui_kit::Role::MenuItem)
                                && node.label() == Some(profile_entry)
                        })
                }),
                "More offers the inspector when the toolbar has no Info button"
            );
        }
    }
}

fn open_group_more(cx: &mut TestAppContext) -> (Entity<QuillApp>, VisualTestContext) {
    let (app, mut vcx) = new_app_with_fixture(cx, LayoutStyle::Classic, "ready-info-group");
    app.update(&mut vcx, |app, cx| app.close_info_panel(cx));
    frames(&mut vcx);
    vcx.update(|window, cx| window.click("chat-more-menu", cx));
    frames(&mut vcx);
    assert!(vcx.update(|window, _| window.find("popup-menu").visible()));
    (app, vcx)
}

#[gpui_kit::test]
fn chat_actions_menu_is_grouped_and_preserves_keyboard_order(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-chat-action-groups");
    use quill::lang::{self, PackValue, Snapshot};
    let poll_label = "Опрос для всех участников с предварительным просмотром вариантов ответов и выбором нескольких вариантов голосования";
    lang::isolate_thread();
    let mut pack = Snapshot::new("ru-menu-fit", "ru", false);
    pack.layer([(
        "qll_chat_create_poll",
        &PackValue::Ordinary(poll_label.into()),
    )]);
    lang::install(Some(pack));
    let (_app, mut vcx) = open_group_more(cx);
    let items = |vcx: &mut VisualTestContext| {
        vcx.update(|window, _| {
            let mut items: Vec<_> = gpui_base::test_support::snapshots(window)
                .into_iter()
                .filter(|row| row.visible() && row.role() == Some(gpui_kit::Role::MenuItem))
                .filter_map(|row| Some((row.bounds(), row.label()?.to_owned(), row.selected())))
                .collect();
            items.sort_by(|a, b| f32::from(a.0.top()).total_cmp(&f32::from(b.0.top())));
            items
        })
    };
    let visible = items(&mut vcx);
    let labels = visible
        .iter()
        .map(|(_, label, _)| label.as_str())
        .collect::<Vec<_>>();
    let position = |label: &str| {
        labels
            .iter()
            .position(|item| item.trim_end_matches('…') == label)
            .unwrap_or_else(|| panic!("missing {label}: {labels:?}"))
    };
    let poll = position(poll_label);
    let archive = position("Archive chat");
    let boost = position("Boost group");
    assert!(poll < archive && archive < boost, "{labels:?}");
    for first in [archive, boost] {
        let previous = &visible[first - 1].0;
        let next = &visible[first].0;
        assert!(
            next.top() - previous.bottom() > px(4.),
            "visible section divider"
        );
    }
    for expected in labels {
        vcx.simulate_keystrokes("down");
        frames(&mut vcx);
        let selected = items(&mut vcx)
            .into_iter()
            .find_map(|(_, label, selected)| (selected == Some(true)).then_some(label));
        assert_eq!(selected.as_deref(), Some(expected));
    }
    lang::install(None);
}

#[gpui_kit::test]
fn chat_actions_menu_is_grouped_escape_keeps_the_chat_open(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-chat-menu-escape");
    let (app, mut vcx) = open_group_more(cx);
    let chat = app.read_with(&vcx, |app, _| app.open_chat_id());
    assert!(chat.is_some());

    vcx.simulate_keystrokes("escape");
    frames(&mut vcx);
    assert_eq!(app.read_with(&vcx, |app, _| app.open_chat_id()), chat);
    vcx.update(|window, _| {
        assert!(window.try_find("popup-menu").is_none());
        assert_eq!(window.find("chat-more-menu").focused(), Some(true));
    });

    vcx.simulate_keystrokes("enter");
    frames(&mut vcx);
    assert!(vcx.update(|window, _| window.find("popup-menu").visible()));
}

#[gpui_kit::test]
fn dense_review_keeps_the_draft_and_focus_from_pins_through_find(cx: &mut TestAppContext) {
    use quill::density::Density;
    use quill::ids::ChatId;

    let _prefs = own_appearance_prefs("quill-dense-design-review");
    let fixture = "ready-design-review";
    for layout in [LayoutStyle::Classic, LayoutStyle::Floating] {
        for density in [Density::Standard, Density::Compact] {
            let (app, mut vcx) = new_app_with_fixture(cx, layout, fixture);
            app.update(&mut vcx, |app, cx| {
                app.set_appearance(cx, |appearance| appearance.density = density);
            });
            frames(&mut vcx);
            let chat = ChatId(11);
            app.read_with(&vcx, |app, cx| {
                assert_eq!(app.open_chat_id(), Some(chat));
                assert!(
                    app.session().is_some_and(|session| {
                        session.pinned_list(chat).len() == 8
                            && session.chat_owner_or_admin(chat)
                            && session.chats.len() >= 14
                            && session.chats.get(&12).is_some_and(|channel| {
                                channel.unread_count == 31_000 && session.effective_muted(channel)
                            })
                    }),
                    "{fixture} has the pinned admin chat, dense rows and the muted channel"
                );
                assert_eq!(
                    app.composer.read(cx).value(),
                    "Draft for the next dispatch shift"
                );
            });

            vcx.update(|window, cx| window.click("pinned-bar-list", cx));
            frames(&mut vcx);
            assert!(app.read_with(&vcx, |app, _| app.pinned_list_open_for(chat)));
            vcx.update(|window, cx| window.click("chat-find", cx));
            frames(&mut vcx);
            assert!(app.read_with(&vcx, |app, _| app.chat_search_is_open()));
            assert!(!app.read_with(&vcx, |app, _| app.pinned_list_open_for(chat)));
            vcx.simulate_input("dispatch");
            frames(&mut vcx);
            assert_eq!(
                app.read_with(&vcx, |app, cx| app.search_ui.chat_input.read(cx).value()),
                "dispatch"
            );
            let results_open = |vcx: &VisualTestContext| {
                app.read_with(vcx, |app, _| {
                    app.session()
                        .is_some_and(|session| session.search.chat_search.list_shown())
                })
            };
            assert!(results_open(&vcx));
            vcx.simulate_keystrokes("escape");
            frames(&mut vcx);
            assert!(!results_open(&vcx));
            assert!(app.read_with(&vcx, |app, _| app.chat_search_is_open()));
            assert!(vcx.update(|window, cx| {
                app.read(cx)
                    .search_ui
                    .chat_input
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window)
            }));
            vcx.simulate_keystrokes("escape");
            frames(&mut vcx);
            assert!(!app.read_with(&vcx, |app, _| app.chat_search_is_open()));
            assert_eq!(
                vcx.update(|window, _| window.find("chat-find").focused()),
                Some(true)
            );
            assert_eq!(app.read_with(&vcx, |app, _| app.open_chat_id()), Some(chat));
            assert_eq!(
                app.read_with(&vcx, |app, cx| app.composer.read(cx).value()),
                "Draft for the next dispatch shift"
            );
        }
    }
}

#[gpui_kit::test]
fn scaled_dense_workspace_exports_names_and_returns_focus(cx: &mut TestAppContext) {
    use quill::density::Density;
    use quill::ids::ChatId;

    let _prefs = own_appearance_prefs("quill-dense-a11y");
    let chat = ChatId(11);
    let full_name = "Open information for North Pier / Operations and Dispatch";
    for layout in [LayoutStyle::Classic, LayoutStyle::Floating] {
        for density in [Density::Standard, Density::Compact] {
            let (app, mut vcx) = new_app_with_fixture(cx, layout, "ready-design-review");
            app.update(&mut vcx, |app, cx| {
                app.set_appearance(cx, |appearance| {
                    appearance.interface_scale_pct = 200;
                    appearance.density = density;
                });
            });
            vcx.update(|window, _| window.set_a11y_forced(true));
            // GPUI Kit's headless window takes logical space directly.
            // At 200%, these widths are the 1520 and 880 point native widths.
            vcx.simulate_resize(size(px(760.), px(720.)));
            frames(&mut vcx);
            if layout == LayoutStyle::Floating {
                vcx.update(|window, cx| {
                    let chats = window.find("sidebar-toggle");
                    assert_eq!(chats.label(), Some("Chats"));
                    assert_eq!(chats.expanded(), Some(false));
                    window.click("sidebar-toggle", cx);
                });
                app.update(&mut vcx, |app, _| {
                    app.frame
                        .sidebar
                        .advance(crate::ui::sidebar_reveal::SLIDE_DURATION);
                });
                frames(&mut vcx);
                assert!(vcx.update(|window, _| window.find("sidebar-drawer-close").visible()));
                vcx.simulate_keystrokes("escape");
                app.update(&mut vcx, |app, _| {
                    app.frame
                        .sidebar
                        .advance(crate::ui::sidebar_reveal::SLIDE_DURATION);
                });
                frames(&mut vcx);
                assert_eq!(
                    vcx.update(|window, _| window.find("sidebar-toggle").focused()),
                    Some(true)
                );
            }

            vcx.simulate_resize(size(px(440.), px(720.)));
            frames(&mut vcx);
            vcx.update(|window, cx| {
                let context = (layout, density);
                assert!(window.find("chat-back").visible(), "{context:?}");
                let identity = window.find("conversation-identity");
                assert_eq!(identity.label(), Some(full_name), "{context:?}");
                let find = window.find("chat-find");
                let more = window.find("chat-more-menu");
                assert!(find.visible() && more.visible(), "{context:?}");
                assert!(identity.bounds().right() <= find.bounds().left());
                assert!(find.bounds().right() <= more.bounds().left());
                assert!(more.bounds().right() <= window.viewport_size().width);
                let composer = window.find("composer-input-row").bounds();
                assert!(
                    composer.size.width >= px(230.)
                        && composer.right() <= window.viewport_size().width
                );
                assert!(window.a11y_tree_snapshot().is_some_and(|tree| {
                    tree.nodes.iter().any(|node| {
                        node.role == gpui_kit::Role::Button
                            && node.label.as_deref() == Some(full_name)
                            && !node.hidden
                    })
                }));
                window.click("pinned-bar-list", cx);
            });
            frames(&mut vcx);
            assert!(app.read_with(&vcx, |app, _| app.pinned_list_open_for(chat)));
            vcx.update(|window, cx| {
                assert_eq!(window.find("pinned-bar-list").expanded(), Some(true));
                window.click("chat-find", cx);
            });
            frames(&mut vcx);
            assert!(!app.read_with(&vcx, |app, _| app.pinned_list_open_for(chat)));
            vcx.update(|window, _| {
                assert_eq!(window.find("chat-find").expanded(), Some(true));
                let close = window.find("chat-search-close");
                assert!(close.visible() && close.bounds().right() <= window.viewport_size().width);
            });
            vcx.simulate_input("dispatch");
            frames(&mut vcx);
            assert_eq!(
                app.read_with(&vcx, |app, cx| app.search_ui.chat_input.read(cx).value()),
                "dispatch"
            );
            vcx.simulate_keystrokes("escape escape");
            frames(&mut vcx);
            vcx.update(|window, _| {
                assert_eq!(window.find("chat-find").focused(), Some(true));
                assert!(window.a11y_tree_snapshot().is_some_and(|tree| {
                    tree.nodes.iter().any(|node| {
                        Some(node.id) == tree.focus
                            && node.label.as_deref() == Some("Find in chat")
                            && node.expanded == Some(false)
                    })
                }));
            });
            assert_eq!(app.read_with(&vcx, |app, _| app.open_chat_id()), Some(chat));
            assert_eq!(
                app.read_with(&vcx, |app, cx| app.composer.read(cx).value()),
                "Draft for the next dispatch shift"
            );
        }
    }
    crate::ui::interface_zoom::set_initial_zoom(1.);
}
