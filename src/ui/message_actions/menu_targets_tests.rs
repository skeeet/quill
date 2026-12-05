//! A context menu closes when its message or chat leaves the session.

use crate::ui::app::QuillApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::menu_states::{ChatMenuState, MessageMenuState};
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Focusable, TestAppContext, VisualTestContext, point, px, size};
use quill::ids::{ChatId, MessageId};

fn new_app(cx: &mut TestAppContext) -> (Entity<QuillApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(700.)), move |window, cx| {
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
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
    vcx.run_until_parked();
    (app, vcx)
}

fn frames(vcx: &mut VisualTestContext) {
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

#[gpui_kit::test]
fn message_menu_closes_when_its_message_is_removed(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let (chat, message) = app.read_with(vcx, |app, _| {
        let session = app.session().expect("demo session");
        let open = session.open_chat_id().expect("the demo opens a chat");
        let history = session.histories.get(&open.0).expect("history");
        let id = *history.messages.keys().next().expect("a message");
        (open, MessageId(id))
    });
    app.update(vcx, |app, cx| {
        app.message_ui.menu.open_at(MessageMenuState {
            chat_id: chat,
            message_id: message,
            position: point(px(400.), px(300.)),
        });
        cx.notify();
    });
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.message_ui.menu.is_open()));
    app.update(vcx, |app, cx| {
        if let Some(history) = app.session_mut().and_then(|s| s.histories.get_mut(&chat.0)) {
            history.messages.remove(&message.0);
        }
        cx.notify();
    });
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| !app.message_ui.menu.is_open()));
}

#[gpui_kit::test]
fn chat_menu_closes_when_its_chat_is_removed(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let chat = app.read_with(vcx, |app, _| {
        let session = app.session().expect("demo session");
        let open = session.open_chat_id().expect("the demo opens a chat");
        session
            .chats
            .keys()
            .find(|id| **id != open.0)
            .map(|id| ChatId(*id))
            .expect("another chat")
    });
    app.update(vcx, |app, cx| {
        app.message_ui
            .menu
            .open_row(ChatMenuState::at(chat, point(px(100.), px(200.))));
        cx.notify();
    });
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.message_ui.menu.row().is_some()));
    app.update(vcx, |app, cx| {
        if let Some(session) = app.session_mut() {
            session.chats.remove(&chat.0);
        }
        cx.notify();
    });
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.message_ui.menu.row().is_none()));
}

fn other_chat(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> (ChatId, ChatId) {
    app.read_with(vcx, |app, _| {
        let session = app.session().expect("demo session");
        let open = session.open_chat_id().expect("the demo opens a chat");
        let other = session
            .chats
            .keys()
            .find(|id| **id != open.0)
            .map(|id| ChatId(*id))
            .expect("another chat");
        (open, other)
    })
}

#[gpui_kit::test]
fn a_pinned_list_open_for_a_chat_is_closed_when_another_chat_shows(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let (open, other) = other_chat(&app, vcx);
    app.update(vcx, |app, cx| {
        // The list was left open in the chat that is no longer shown.
        app.set_pinned_list_open(other, true);
        assert!(app.history.pinned_list_open.is_some());
        // Closing the list of a chat that is not the open one leaves a
        // list open elsewhere alone.
        app.set_pinned_list_open(open, false);
        assert!(app.history.pinned_list_open.is_some());
        cx.notify();
    });
    frames(vcx);
    assert!(
        app.read_with(vcx, |app, _| app.history.pinned_list_open.is_none()),
        "the panel does not follow the user into another chat"
    );
}

#[gpui_kit::test]
fn the_inline_bot_warning_stash_stays_with_the_chat_that_asked(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let (_, other) = other_chat(&app, vcx);
    app.update_in(vcx, |app, window, cx| {
        app.chat_ui.bot_alert = crate::ui::inline_mode::BotAlert::Switch("query".into());
        app.select_listed_chat(other, window, cx);
    });
    frames(vcx);
    assert_eq!(
        app.read_with(vcx, |app, _| app.chat_ui.bot_alert.clone()),
        crate::ui::inline_mode::BotAlert::None,
        "another chat's composer never receives it"
    );
}

#[gpui_kit::test]
fn an_open_html_picker_ends_with_the_chat_its_selection_was_in(cx: &mut TestAppContext) {
    use crate::ui::selection_html::HtmlSave;
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let (_, other) = other_chat(&app, vcx);
    app.update_in(vcx, |app, window, cx| {
        app.chat_ui.html_save = HtmlSave::Picking(gpui_kit::Task::ready(()));
        app.select_listed_chat(other, window, cx);
    });
    frames(vcx);
    assert!(
        app.read_with(vcx, |app, _| matches!(
            app.chat_ui.html_save,
            HtmlSave::Idle
        )),
        "the picker's stage went with the chat's value"
    );
}

#[gpui_kit::test]
fn pinned_list_is_bounded_and_keeps_bulk_unpin_outside_primary_actions(cx: &mut TestAppContext) {
    use quill::diagnostics::{DiagnosticSink, MemorySink};
    use std::sync::{Arc, atomic::AtomicU64};

    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-pinned-panel");
    let (app, mut vcx) = new_app(cx);
    let chat = ChatId(11);
    vcx.simulate_resize(size(px(720.), px(480.)));
    app.update(&mut vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
            let seq = AtomicU64::new(session.last_seq);
            for id in 701..=708 {
                let json = serde_json::json!({
                    "@type": "updateNewMessage",
                    "message": {
                        "id": id, "chat_id": chat.0, "date": 1790630000,
                        "is_pinned": true,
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
    frames(&mut vcx);
    let count = |vcx: &VisualTestContext| {
        app.read_with(vcx, |app, _| {
            app.session().map_or(0, |s| s.pinned_list(chat).len())
        })
    };
    assert_eq!(count(&vcx), 8);
    let limit = app.read_with(&vcx, |app, _| {
        app.history
            .viewport
            .get()
            .map_or(px(0.), |viewport| viewport.readable.size.height * 0.4)
    });
    assert!(limit > px(0.));
    let click = |vcx: &mut VisualTestContext, id| {
        vcx.update(|window, cx| window.click(id, cx));
        vcx.run_until_parked();
        frames(vcx);
    };
    click(&mut vcx, "pinned-bar-list");
    vcx.update(|window, _| {
        let panel = window.find("pinned-list-panel").bounds();
        assert!(panel.size.height <= limit, "{panel:?} exceeds {limit:?}");
        assert!(window.find("pinned-list-close").visible());
        assert!(window.try_find("pinned-message-preview").is_none());
        assert!(window.try_find("pinned-list-unpin-all").is_none());
        assert!(window.find(("pinned-list-row", 708u64)).visible());
        assert!(!window.find(("pinned-list-row", 701u64)).visible());
    });
    vcx.update(|window, cx| {
        window.scroll(
            "pinned-list-rows",
            gpui_kit::ScrollDelta::Pixels(point(px(0.), px(-800.))),
            cx,
        );
    });
    frames(&mut vcx);
    assert!(vcx.update(|window, _| window.find(("pinned-list-row", 701u64)).visible()));

    let unpin_action = |vcx: &mut VisualTestContext| {
        click(vcx, "pinned-list-more");
        let target = vcx.update(|window, _| {
            gpui_base::test_support::snapshots(window)
                .into_iter()
                .find(|node| {
                    node.visible()
                        && node.role() == Some(gpui_kit::Role::MenuItem)
                        && node.label() == Some("Unpin all 8 messages")
                })
                .map(|node| node.bounds().center())
        });
        assert!(target.is_some(), "bulk unpin is in the overflow menu");
        if let Some(target) = target {
            vcx.simulate_click(target, gpui_kit::Modifiers::none());
        }
        vcx.run_until_parked();
        frames(vcx);
    };
    unpin_action(&mut vcx);
    vcx.update(|window, cx| window.press("escape", cx));
    vcx.run_until_parked();
    frames(&mut vcx);
    assert_eq!(count(&vcx), 8, "cancelling leaves the pins");
    assert!(app.read_with(&vcx, |app, _| app.pinned_list_open_for(chat)));

    let change_kind = |vcx: &mut VisualTestContext, kind| {
        app.update(vcx, |app, cx| {
            if let Some(chat) = app.session_mut().and_then(|s| s.chats.get_mut(&chat.0)) {
                chat.kind = kind;
            }
            cx.notify();
        });
        frames(vcx);
    };
    use quill::telegram::envelope::ChatKind;
    change_kind(
        &mut vcx,
        ChatKind::Supergroup {
            supergroup_id: 11,
            is_channel: true,
        },
    );
    click(&mut vcx, "pinned-list-more");
    vcx.update(|window, _| {
        let labels: Vec<_> = gpui_base::test_support::snapshots(window)
            .into_iter()
            .filter(|node| node.visible() && node.role() == Some(gpui_kit::Role::MenuItem))
            .filter_map(|node| node.label().map(str::to_owned))
            .collect();
        assert!(
            labels
                .iter()
                .any(|label| label == "Don't show pinned messages")
        );
        assert!(!labels.iter().any(|label| label.starts_with("Unpin")));
    });
    // Close the menu on outside press, then close the panel from its header.
    let outside = vcx.update(|window, _| {
        window.find("pinned-list-panel").bounds().origin + point(px(8.), px(14.))
    });
    vcx.simulate_mouse_move(outside, None, gpui_kit::Modifiers::none());
    vcx.simulate_mouse_down(
        outside,
        gpui_kit::MouseButton::Left,
        gpui_kit::Modifiers::none(),
    );
    frames(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| app.pinned_list_open_for(chat)));
    click(&mut vcx, "pinned-list-close");
    change_kind(
        &mut vcx,
        ChatKind::Private {
            user_id: quill::ids::UserId(11),
        },
    );
    assert!(!app.read_with(&vcx, |app, _| app.pinned_list_open_for(chat)));
    assert_eq!(
        vcx.update(|window, _| window.find("pinned-bar-list").focused()),
        Some(true)
    );
    click(&mut vcx, "pinned-bar-list");
    vcx.update(|window, cx| window.press("escape", cx));
    vcx.run_until_parked();
    frames(&mut vcx);
    assert!(!app.read_with(&vcx, |app, _| app.pinned_list_open_for(chat)));

    click(&mut vcx, "pinned-bar-list");
    unpin_action(&mut vcx);
    click(&mut vcx, "ok");
    assert_eq!(count(&vcx), 0, "confirm unpins the eight demo messages");
    assert!(!app.read_with(&vcx, |app, _| app.pinned_list_open_for(chat)));
}
