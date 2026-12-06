//! The in-chat search hits list folds once the user jumps to a hit and the
//! "N of M" counter brings it back (tdesktop `ComposeSearch` hides its list
//! on every activation), over the `ready-chats` demo.
use crate::ui::app::QuillApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, Focusable, ScrollDelta, TestAppContext, VisualTestContext, point, px, size,
};
use quill::ids::MessageId;
use quill::layout_style::LayoutStyle;

fn new_app(cx: &mut TestAppContext) -> (Entity<QuillApp>, VisualTestContext) {
    open_at(cx, 1100., 700., None)
}

fn open_at(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
    layout: Option<LayoutStyle>,
) -> (Entity<QuillApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(width), px(height)), move |window, cx| {
        let view = cx.new(|cx| {
            QuillApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        let shell = cx.new(|_| QuillShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QuillApp> = slot.borrow().clone().unwrap();
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    if let Some(layout) = layout {
        app.update(&mut vcx, |app, cx| {
            app.frame.sidebar.pin();
            app.set_appearance(cx, |appearance| appearance.layout = layout);
        });
    }
    frames(&mut vcx);
    (app, vcx)
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.update(|window, cx| window.render_frame(cx));
    }
    cx.run_until_parked();
}

/// Open the bar and search the demo chat for "e" (three hits).
fn search(app: &Entity<QuillApp>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.open_chat_search_ui(window, cx);
            app.sync_chat_search_query("e", cx);
        });
    });
    frames(cx);
}

fn list_shown(app: &Entity<QuillApp>, cx: &mut VisualTestContext) -> bool {
    app.read_with(cx, |app, _| {
        app.session()
            .is_some_and(|session| session.search.chat_search.list_shown())
    })
}

fn search_open(app: &Entity<QuillApp>, cx: &mut VisualTestContext) -> bool {
    app.read_with(cx, |app, _| app.chat_search_is_open())
}

fn hit(app: &Entity<QuillApp>, cx: &mut VisualTestContext, index: usize) -> MessageId {
    app.read_with(cx, |app, _| {
        app.session()
            .and_then(|session| session.search.chat_search.hits().get(index))
            .map(|hit| hit.message_id)
    })
    .expect("the demo chat has hits for \"e\"")
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    cx.update(|window, cx| window.click(id, cx));
    frames(cx);
}

fn escape(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press("escape", cx));
    frames(cx);
}

#[gpui_kit::test]
fn a_new_search_lists_its_hits(cx: &mut TestAppContext) {
    let (app, mut cx) = new_app(cx);
    search(&app, &mut cx);
    assert!(app.read_with(&cx, |app, _| {
        app.session()
            .is_some_and(|session| session.search.chat_search.hits().len() > 1)
    }));
    // Landing on the first hit is the search's, not the user's pick.
    assert!(list_shown(&app, &mut cx));
}

#[gpui_kit::test]
fn picking_a_hit_folds_the_list_and_keeps_the_bar(cx: &mut TestAppContext) {
    let (app, mut cx) = new_app(cx);
    search(&app, &mut cx);
    let second = hit(&app, &mut cx, 1);
    app.update_in(&mut cx, |app, window, cx| {
        app.jump_chat_search_message(second, window, cx);
    });
    frames(&mut cx);
    assert!(!list_shown(&app, &mut cx));
    assert!(search_open(&app, &mut cx));
    let position = app.read_with(&cx, |app, _| {
        app.session()
            .map(|session| session.search.chat_search.position_label())
    });
    assert_eq!(position.as_deref(), Some("2 of 3"));
}

#[gpui_kit::test]
fn the_arrows_fold_the_list(cx: &mut TestAppContext) {
    let (app, mut cx) = new_app(cx);
    search(&app, &mut cx);
    click(&mut cx, "chat-search-older");
    assert!(!list_shown(&app, &mut cx));
    assert!(search_open(&app, &mut cx));
}

#[gpui_kit::test]
fn the_counter_brings_the_list_back(cx: &mut TestAppContext) {
    let (app, mut cx) = new_app(cx);
    search(&app, &mut cx);
    click(&mut cx, "chat-search-older");
    click(&mut cx, "chat-search-position");
    assert!(list_shown(&app, &mut cx));
    click(&mut cx, "chat-search-position");
    assert!(!list_shown(&app, &mut cx));
}

#[gpui_kit::test]
fn escape_folds_the_list_before_closing_the_search(cx: &mut TestAppContext) {
    let (app, mut cx) = new_app(cx);
    search(&app, &mut cx);
    escape(&mut cx);
    assert!(!list_shown(&app, &mut cx));
    assert!(search_open(&app, &mut cx));
    escape(&mut cx);
    assert!(!search_open(&app, &mut cx));
}

fn seed_pin_history(
    app: &Entity<QuillApp>,
    cx: &mut VisualTestContext,
    chat: quill::ids::ChatId,
    messages: std::ops::RangeInclusive<i64>,
) {
    use quill::diagnostics::{DiagnosticSink, MemorySink};
    use quill::telegram::envelope::ChatKind;
    use std::sync::{Arc, atomic::AtomicU64};

    app.update(cx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            if let Some(chat) = session.chats.get_mut(&chat.0) {
                chat.kind = ChatKind::BasicGroup { basic_group_id: 11 };
            }
            let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
            let seq = AtomicU64::new(session.last_seq);
            for id in messages {
                let json = serde_json::json!({
                    "@type": "updateNewMessage",
                    "message": {
                        "id": id, "chat_id": chat.0, "date": 1790630000,
                        "is_pinned": id >= 739,
                        "content": {
                            "@type": "messageText",
                            "text": { "@type": "formattedText", "text": format!("Dispatch note {id}"), "entities": [] }
                        }
                    }
                });
                if let Some(owned) = quill::telegram::client::copy_and_parse(&json.to_string(), &seq, &sink) {
                    session.apply(owned);
                }
            }
        }
        cx.notify();
    });
}

#[gpui_kit::test]
fn many_find_hits_scroll_without_covering_history(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-find-hit-viewport");
    for layout in [LayoutStyle::Classic, LayoutStyle::Floating] {
        let (app, mut cx) = open_at(cx, 800., 600., Some(layout));
        let chat = quill::ids::ChatId(11);
        seed_pin_history(&app, &mut cx, chat, 701..=740);
        frames(&mut cx);
        click(&mut cx, "chat-find");
        cx.update(|window, cx| window.input("Dispatch note", cx));
        frames(&mut cx);

        assert_eq!(
            app.read_with(&cx, |app, _| app
                .session()
                .map(|session| { session.search.chat_search.hits().len() })),
            Some(40)
        );
        let readable = app
            .read_with(&cx, |app, _| {
                app.history.viewport.get().map(|view| view.readable)
            })
            .expect("the conversation has a history viewport");
        let pane = cx
            .debug_bounds("conversation-slot")
            .expect("conversation pane");
        let hits = cx.update(|window, _| window.find("chat-search-hits").bounds());
        assert!(hits.size.height > px(0.));
        assert!(
            hits.size.height <= pane.size.height * 0.2 + px(1.),
            "{layout:?}: {hits:?}"
        );
        assert!(readable.size.height >= px(120.), "{layout:?}: {readable:?}");
        assert!(
            hits.bottom() <= readable.top(),
            "{layout:?}: {hits:?}, {readable:?}"
        );

        let history_top = |cx: &VisualTestContext| {
            app.read_with(cx, |app, cx| {
                app.history.scroller.read(cx).logical_scroll_top()
            })
        };
        let before = history_top(&cx);
        let late_id = ("chat-search-hit", 701u64);
        assert!(!cx.update(|window, _| window.find(late_id).visible()));
        cx.update(|window, cx| {
            window.scroll(
                "chat-search-hits",
                ScrollDelta::Pixels(point(px(0.), px(-2400.))),
                cx,
            );
        });
        frames(&mut cx);
        assert_eq!(history_top(&cx), before, "{layout:?}: Find owns its scroll");
        cx.update(|window, cx| {
            assert!(window.find("chat-search-field").visible());
            assert!(window.find("chat-search-position").visible());
            assert!(window.find("chat-search-from").visible());
            assert!(window.find("chat-search-close").visible());
            let late_hit = window.find(late_id);
            assert!(late_hit.visible(), "{layout:?}: {late_hit:?}");

            window.click(late_id, cx);
        });
        frames(&mut cx);
        assert!(!list_shown(&app, &mut cx));
        assert!(cx.update(|window, cx| {
            app.read(cx)
                .search_ui
                .chat_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        }));
        assert_eq!(
            app.read_with(&cx, |app, _| app
                .session()
                .map(|session| { session.search.chat_search.position_label() }))
                .as_deref(),
            Some("40 of 40")
        );

        click(&mut cx, "chat-search-position");
        cx.simulate_resize(size(px(800.), px(480.)));
        frames(&mut cx);
        let smaller_hits = cx.update(|window, _| window.find("chat-search-hits").bounds());
        assert!(smaller_hits.size.height < hits.size.height);
        click(&mut cx, "chat-search-field");
        escape(&mut cx);
        assert!(!list_shown(&app, &mut cx));
        assert!(search_open(&app, &mut cx));
        escape(&mut cx);
        assert!(!search_open(&app, &mut cx));
        assert_eq!(
            cx.update(|window, _| window.find("chat-find").focused()),
            Some(true)
        );
    }
}

#[gpui_kit::test]
fn opening_chat_search_dismisses_pin_list_and_focuses_input(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-search-pinned-panel");
    let (app, mut cx) = new_app(cx);
    let chat = quill::ids::ChatId(11);
    seed_pin_history(&app, &mut cx, chat, 701..=740);
    app.update(&mut cx, |app, cx| {
        if let Some(key) = app.pinned_key(chat) {
            app.history.pinned_cursor.insert(key, 1);
        }
        cx.notify();
    });
    frames(&mut cx);
    app.update(&mut cx, |app, cx| {
        app.history.scroller.update(cx, |scroller, cx| {
            scroller.scroll_to_item(10, cx);
        });
    });
    frames(&mut cx);

    let anchor = |cx: &VisualTestContext| {
        app.read_with(cx, |app, cx| {
            let (index, _) = app.history.scroller.read(cx).top_anchor()?;
            app.history.rows.get(index)?.first_id()
        })
    };
    let before = anchor(&cx);
    assert!(before.is_some());

    for via_shortcut in [false, true] {
        click(&mut cx, "pinned-bar-list");
        assert!(app.read_with(&cx, |app, _| app.pinned_list_open_for(chat)));
        if via_shortcut {
            let keys = if cfg!(target_os = "macos") {
                "cmd-f"
            } else {
                "ctrl-f"
            };
            cx.update(|window, cx| window.press(keys, cx));
            frames(&mut cx);
        } else {
            click(&mut cx, "chat-find");
        }
        assert!(search_open(&app, &mut cx));
        assert!(
            !app.read_with(&cx, |app, _| app.pinned_list_open_for(chat)),
            "search and the expanded pins must not stack"
        );
        assert_eq!(anchor(&cx), before);
        assert_eq!(
            cx.update(|window, _| window.find("chat-find").expanded()),
            Some(true)
        );
        assert!(app.update_in(&mut cx, |app, window, cx| {
            app.search_ui
                .chat_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        }));
        cx.update(|window, cx| window.input("zqx", cx));
        frames(&mut cx);
        assert!(app.read_with(
            &cx,
            |app, cx| app.search_ui.chat_input.read(cx).value().as_ref() == "zqx"
        ));
        click(&mut cx, "chat-search-from");
        assert!(app.read_with(&cx, |app, _| {
            app.session()
                .is_some_and(|s| s.search.chat_search.from_picker().is_some())
        }));
        escape(&mut cx);
        assert!(search_open(&app, &mut cx));
        assert!(app.update_in(&mut cx, |app, window, cx| {
            app.search_ui
                .chat_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        }));
        escape(&mut cx);
        assert!(!search_open(&app, &mut cx));
        assert!(!app.read_with(&cx, |app, _| app.pinned_list_open_for(chat)));
        if via_shortcut {
            assert!(app.update_in(&mut cx, |app, window, cx| {
                app.composer.read(cx).focus_handle(cx).is_focused(window)
            }));
        } else {
            assert_eq!(
                cx.update(|window, _| window.find("chat-find").focused()),
                Some(true)
            );
        }
        assert_eq!(anchor(&cx), before);
        assert!(app.read_with(&cx, |app, _| {
            app.pinned_key(chat)
                .is_some_and(|key| app.history.pinned_cursor.get(&key).copied() == Some(1))
        }));
    }
}

#[gpui_kit::test]
fn pin_and_search_handoff_stays_with_its_window_and_account(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-search-pins-scope");
    let (app, mut main) = new_app(cx);
    let main_chat = quill::ids::ChatId(11);
    let other_chat = quill::ids::ChatId(12);
    seed_pin_history(&app, &mut main, main_chat, 739..=740);
    seed_pin_history(&app, &mut main, other_chat, 741..=742);
    frames(&mut main);

    let before = main.windows();
    app.update_in(&mut main, |app, window, cx| {
        app.open_chat_window_at(other_chat, None, window, cx);
    });
    main.run_until_parked();
    let other_window = main
        .windows()
        .into_iter()
        .find(|window| !before.contains(window));
    assert!(other_window.is_some(), "a chat window opened");
    let Some(other_window) = other_window else {
        return;
    };
    let mut other = VisualTestContext::from_window(other_window, cx);
    frames(&mut other);
    frames(&mut main);
    click(&mut main, "pinned-bar-list");
    click(&mut other, "pinned-bar-list");
    let pins_visible = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            window
                .try_find("pinned-list-panel")
                .is_some_and(|panel| panel.visible())
        })
    };
    assert!(pins_visible(&mut main));
    assert!(pins_visible(&mut other));
    click(&mut other, "chat-find");
    frames(&mut main);
    assert!(!pins_visible(&mut other));
    assert!(
        pins_visible(&mut main),
        "the other window's search leaves the main pin list alone"
    );

    app.update_in(&mut main, |app, window, cx| {
        app.end_account_surfaces(window, cx);
    });
    frames(&mut main);
    assert!(!main.windows().contains(&other_window));
    assert!(!pins_visible(&mut main));
    assert!(!search_open(&app, &mut main));
}

#[path = "chat_search_list_tests/sidebar_search_geometry_tests.rs"]
mod sidebar_search_geometry;

#[path = "chat_search_list_tests/global_escape_tests.rs"]
mod global_escape_tests;

#[path = "chat_search_list_tests/drawer_results_tests.rs"]
mod drawer_results;

#[gpui_kit::test]
fn a_failed_first_find_retry_keeps_the_typed_query(cx: &mut TestAppContext) {
    use quill::state::{ChatSearchPhase, SearchStateView};

    let (app, mut vcx) = new_app(cx);
    click(&mut vcx, "chat-find");
    vcx.update(|window, cx| window.input("injected", cx));
    frames(&mut vcx);
    app.update(&mut vcx, |app, cx| {
        let session = app.demo_session.as_mut().expect("local conversation");
        let query = session.search.chat_search.query().to_owned();
        session.search.chat_search.begin_query(&query);
        let search = session.search.chat_search.open_mut().expect("Find is open");
        search.phase = ChatSearchPhase::Failed;
        cx.notify();
    });
    frames(&mut vcx);
    click(&mut vcx, "chat-search-retry");
    assert!(app.read_with(&vcx, |app, cx| {
        let session = app.session().expect("local conversation");
        let search = &session.search.chat_search;
        search.status() == SearchStateView::Ready
            && search.query() == "injected"
            && app.search_ui.chat_input.read(cx).value() == "injected"
    }));
    assert!(vcx.update(|window, cx| {
        app.read(cx)
            .search_ui
            .chat_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }));
}

#[gpui_kit::test]
fn a_failed_from_query_shows_retry_without_previous_members(cx: &mut TestAppContext) {
    use quill::state::{FromPicker, fetch::Fetch};
    use quill::telegram::envelope::MessageSender;

    let (app, mut vcx) = new_app(cx);
    click(&mut vcx, "chat-find");
    app.update(&mut vcx, |app, cx| {
        let session = app.demo_session.as_mut().expect("local conversation");
        session.search.chat_search.set_from_picker(Some(FromPicker {
            query: "ada".into(),
            members: Fetch::Ready(vec![MessageSender::User { user_id: 5 }]),
        }));
        cx.notify();
    });
    frames(&mut vcx);
    let old_row = ("chat-search-from", 5u64);
    assert!(vcx.update(|window, _| window.find(old_row).visible()));
    app.update(&mut vcx, |app, cx| {
        let session = app.demo_session.as_mut().expect("local conversation");
        session.search.chat_search.set_from_picker(Some(FromPicker {
            query: "ada".into(),
            members: Fetch::Failed {
                error: "test refusal".into(),
                stale: Some(vec![MessageSender::User { user_id: 5 }]),
            },
        }));
        cx.notify();
    });
    frames(&mut vcx);
    assert!(vcx.update(|window, _| {
        window.find("chat-search-from-retry").visible()
            && window.try_find(old_row).is_none_or(|row| !row.visible())
    }));
}
