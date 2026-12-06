use super::*;
use crate::ui::sidebar_reveal::{Peek, SLIDE_DURATION};
use quill::ids::ChatId;
use std::time::Duration;

#[gpui_kit::test]
fn selecting_search_results_leaves_the_held_drawer(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-search-drawer-results");
    for by_keyboard in [false, true] {
        let (app, mut vcx) = open_at(cx, 800., 700., Some(LayoutStyle::Floating));
        app.update(&mut vcx, |app, cx| {
            let session = app.demo_session.as_mut().expect("the ready demo is local");
            session.chats.get_mut(&12).expect("target chat").title = "Canal Workshop".into();
            cx.notify();
        });
        click(&mut vcx, "sidebar-toggle");
        app.update(&mut vcx, |app, _| {
            app.frame
                .sidebar
                .advance(SLIDE_DURATION + Duration::from_millis(60));
        });
        frames(&mut vcx);
        click(&mut vcx, "sidebar-search-field");
        assert!(app.read_with(&vcx, |app, _| app.search_is_open()));
        escape(&mut vcx);
        assert!(app.read_with(&vcx, |app, _| {
            !app.search_is_open() && app.frame.sidebar.pointer() == Peek::Held
        }));

        click(&mut vcx, "sidebar-search-field");
        vcx.update(|window, cx| window.input("Canal Workshop", cx));
        frames(&mut vcx);
        if by_keyboard {
            vcx.update(|window, cx| window.press("enter", cx));
        } else {
            vcx.update(|window, cx| window.click(("search-chat", 12u64), cx));
        }
        app.update(&mut vcx, |app, _| {
            app.frame
                .sidebar
                .advance(SLIDE_DURATION + Duration::from_millis(60));
        });
        frames(&mut vcx);

        assert_eq!(
            app.read_with(&vcx, |app, _| app.open_chat_id()),
            Some(ChatId(12))
        );
        assert!(
            app.read_with(&vcx, |app, _| {
                !app.search_is_open() && app.frame.sidebar.pointer() != Peek::Held
            }),
            "successful search activation releases the held drawer"
        );
        assert!(vcx.update(|window, cx| {
            let app = app.read(cx);
            app.composer.read(cx).focus_handle(cx).is_focused(window)
        }));
    }
}

#[gpui_kit::test]
fn a_detached_destination_dismisses_search_without_changing_the_main_chat(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-search-detached-result");
    let (app, mut vcx) = open_at(cx, 800., 700., Some(LayoutStyle::Floating));
    let target = ChatId(12);
    app.update_in(&mut vcx, |app, window, cx| {
        let session = app.demo_session.as_mut().expect("demo session");
        session.chats.get_mut(&target.0).expect("target chat").title = "Canal Workshop".into();
        app.open_chat_in_new_window(target, window, cx);
    });
    frames(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| app.windows.has(target)));

    for message_result in [false, true] {
        click(&mut vcx, "sidebar-toggle");
        app.update(&mut vcx, |app, _| {
            app.frame
                .sidebar
                .advance(SLIDE_DURATION + Duration::from_millis(60))
        });
        frames(&mut vcx);
        click(&mut vcx, "sidebar-search-field");
        vcx.update(|window, cx| window.input("Canal Workshop", cx));
        frames(&mut vcx);
        assert!(app.read_with(&vcx, |app, _| app.search_is_open()));
        if message_result {
            app.update_in(&mut vcx, |app, window, cx| {
                app.select_search_message(target, MessageId(40), window, cx);
            });
        } else {
            vcx.update(|window, cx| window.click(("search-chat", 12u64), cx));
        }
        app.update(&mut vcx, |app, _| {
            app.frame
                .sidebar
                .advance(SLIDE_DURATION + Duration::from_millis(60))
        });
        frames(&mut vcx);
        app.read_with(&vcx, |app, cx| {
            assert!(app.windows.has(target));
            assert_eq!(app.open_chat_id(), Some(ChatId(11)));
            assert!(!app.search_is_open());
            assert!(app.search_ui.input.read(cx).value().is_empty());
            assert_ne!(app.frame.sidebar.pointer(), Peek::Held);
        });
    }
}
