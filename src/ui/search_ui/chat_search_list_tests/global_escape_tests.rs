use super::*;
use quill::ids::ChatId;

const CHAT: ChatId = ChatId(11);
const DRAFT: &str = "Draft for Dispatch";
const FIND_QUERY: &str = "Dispatch note";
const GLOBAL_QUERY: &str = "workspace";

fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.update(|window, cx| window.input(text, cx));
    frames(cx);
}

fn open_find(app: &Entity<QuillApp>, cx: &mut VisualTestContext) {
    click(cx, "chat-find");
    type_text(cx, FIND_QUERY);
    assert_find_preserved(app, cx);
}

fn assert_find_preserved(app: &Entity<QuillApp>, cx: &mut VisualTestContext) {
    app.read_with(cx, |app, cx| {
        let search = app.session().map(|session| &session.search.chat_search);
        assert_eq!(search.map(|search| search.query()), Some(FIND_QUERY));
        assert!(search.is_some_and(|search| search.list_shown()));
        assert_eq!(
            app.search_ui.chat_input.read(cx).value().as_ref(),
            FIND_QUERY
        );
    });
}

fn assert_global_search(app: &Entity<QuillApp>, cx: &mut VisualTestContext, query: &str) {
    cx.update(|window, cx| {
        let app = app.read(cx);
        assert!(app.search_is_open());
        let input = app.search_ui.input.read(cx);
        assert_eq!(input.value().as_ref(), query);
        assert!(input.focus_handle(cx).is_focused(window));
    });
}

fn assert_chat_draft(app: &Entity<QuillApp>, cx: &mut VisualTestContext) {
    app.read_with(cx, |app, cx| {
        assert_eq!(app.open_chat_id(), Some(CHAT));
        assert_eq!(app.composer.read(cx).value().as_ref(), DRAFT);
    });
}

#[gpui_kit::test]
fn overlaid_global_search_takes_escape_before_find_and_pins(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-global-search-foreground");
    for width in [500., 785.] {
        let (app, mut cx) = open_at(cx, width, 700., Some(LayoutStyle::Floating));
        seed_pin_history(&app, &mut cx, CHAT, 739..=740);
        frames(&mut cx);
        app.update_in(&mut cx, |app, window, cx| app.focus_opened_chat(window, cx));
        type_text(&mut cx, DRAFT);
        assert_chat_draft(&app, &mut cx);

        open_find(&app, &mut cx);
        click(&mut cx, "search");
        type_text(&mut cx, GLOBAL_QUERY);
        assert_global_search(&app, &mut cx, GLOBAL_QUERY);
        escape(&mut cx);
        assert_global_search(&app, &mut cx, "");
        assert_find_preserved(&app, &mut cx);
        assert_chat_draft(&app, &mut cx);
        escape(&mut cx);
        assert!(!app.read_with(&cx, |app, _| app.search_is_open()));
        assert_find_preserved(&app, &mut cx);
        assert_chat_draft(&app, &mut cx);
        click(&mut cx, "chat-search-close");

        click(&mut cx, "pinned-bar-list");
        assert!(app.read_with(&cx, |app, _| app.pinned_list_open_for(CHAT)));
        click(&mut cx, "search");
        type_text(&mut cx, GLOBAL_QUERY);
        assert_global_search(&app, &mut cx, GLOBAL_QUERY);
        cx.update(|window, cx| {
            window.blur(cx);
            assert_eq!(
                app.read(cx)
                    .topmost_esc_layer(window, cx)
                    .map(|layer| layer.name),
                Some("foreground-search")
            );
        });
        app.update_in(&mut cx, |app, window, cx| {
            app.search_ui
                .input
                .update(cx, |input, cx| input.focus(window, cx));
        });
        frames(&mut cx);
        escape(&mut cx);
        assert_global_search(&app, &mut cx, "");
        assert!(app.read_with(&cx, |app, _| app.pinned_list_open_for(CHAT)));
        assert_chat_draft(&app, &mut cx);
        escape(&mut cx);
        assert!(!app.read_with(&cx, |app, _| app.search_is_open()));
        assert!(app.read_with(&cx, |app, _| app.pinned_list_open_for(CHAT)));
        assert_chat_draft(&app, &mut cx);
    }
}

#[gpui_kit::test]
fn docked_search_and_find_take_escape_from_their_focused_pane(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-global-search-docked");
    for layout in [LayoutStyle::Classic, LayoutStyle::Floating] {
        let (app, mut cx) = open_at(cx, 1200., 700., Some(layout));
        seed_pin_history(&app, &mut cx, CHAT, 739..=740);
        frames(&mut cx);
        open_find(&app, &mut cx);
        click(&mut cx, "sidebar-search-field");
        type_text(&mut cx, GLOBAL_QUERY);
        assert_global_search(&app, &mut cx, GLOBAL_QUERY);
        escape(&mut cx);
        assert_global_search(&app, &mut cx, "");
        assert_find_preserved(&app, &mut cx);
        type_text(&mut cx, GLOBAL_QUERY);

        click(&mut cx, "chat-search-field");
        assert!(cx.update(|window, cx| {
            app.read(cx)
                .search_ui
                .chat_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        }));
        escape(&mut cx);
        assert!(search_open(&app, &mut cx));
        assert!(!list_shown(&app, &mut cx));
        assert!(app.read_with(&cx, |app, cx| {
            app.search_is_open() && app.search_ui.input.read(cx).value().as_ref() == GLOBAL_QUERY
        }));
        escape(&mut cx);
        assert!(!search_open(&app, &mut cx));
        assert!(app.read_with(&cx, |app, _| app.search_is_open()));
    }
}

#[gpui_kit::test]
fn title_search_returns_to_its_button_over_a_read_only_channel(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-title-search-return");
    for width in [500., 785.] {
        let (app, mut vcx) = open_at(cx, width, 700., Some(LayoutStyle::Floating));
        app.update(&mut vcx, |app, cx| {
            let session = app.demo_session.as_mut().expect("the ready demo is local");
            session.chats.get_mut(&CHAT.0).expect("demo chat").kind =
                quill::telegram::envelope::ChatKind::Supergroup {
                    supergroup_id: CHAT.0,
                    is_channel: true,
                };
            cx.notify();
        });
        frames(&mut vcx);
        assert!(!app.read_with(&vcx, |app, _| app.composer_available(app.pane_mode())));
        for pointer_close in [false, true] {
            click(&mut vcx, "search");
            type_text(&mut vcx, GLOBAL_QUERY);
            if pointer_close {
                click(&mut vcx, "search-clear");
            } else {
                escape(&mut vcx);
                assert_global_search(&app, &mut vcx, "");
                escape(&mut vcx);
            }
            assert!(!app.read_with(&vcx, |app, _| app.search_is_open()));
            assert_eq!(app.read_with(&vcx, |app, _| app.open_chat_id()), Some(CHAT));
            assert!(vcx.update(|window, _| window.find("search").focused() == Some(true)));
        }
    }
}

#[gpui_kit::test]
fn search_shortcut_returns_to_the_editable_composer(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-search-composer-return");
    let (app, mut vcx) = open_at(cx, 785., 700., Some(LayoutStyle::Floating));
    app.update_in(&mut vcx, |app, window, cx| {
        app.focus_opened_chat(window, cx)
    });
    type_text(&mut vcx, DRAFT);
    let key = if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    };
    vcx.update(|window, cx| window.press(key, cx));
    frames(&mut vcx);
    assert_global_search(&app, &mut vcx, "");
    escape(&mut vcx);
    assert_chat_draft(&app, &mut vcx);
    assert!(vcx.update(|window, cx| {
        app.read(cx)
            .composer
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }));
}

#[gpui_kit::test]
fn channels_search_status_follows_the_visible_results(cx: &mut TestAppContext) {
    use quill::lang::{keys, tr_with};
    use quill::search_tabs::SearchTab;
    use quill::state::{RequestPurpose, SearchStateView};
    use quill::telegram::envelope::ChatKind;

    const PRIVATE: ChatId = ChatId(12);
    const PUBLIC: ChatId = ChatId(13);
    const QUERY: &str = "Canal Workshop";
    const ABSENT: &str = "No such canal";
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-channels-empty");
    let (app, mut vcx) = open_at(cx, 1200., 700., Some(LayoutStyle::Classic));
    app.update(&mut vcx, |app, cx| {
        let session = app.demo_session.as_mut().expect("local workspace");
        session
            .chats
            .get_mut(&PRIVATE.0)
            .expect("private chat")
            .title = QUERY.into();
        let channel = session.chats.get_mut(&PUBLIC.0).expect("public chat");
        channel.kind = ChatKind::Supergroup {
            supergroup_id: PUBLIC.0,
            is_channel: true,
        };
        channel.title = "Waterfront announcements".into();
        cx.notify();
    });
    frames(&mut vcx);
    click(&mut vcx, "sidebar-search-field");
    vcx.update(|window, cx| window.click(("search-tab", SearchTab::Channels as u64), cx));
    frames(&mut vcx);
    click(&mut vcx, "sidebar-search-field");
    type_text(&mut vcx, ABSENT);
    let assert_hint = |vcx: &mut VisualTestContext, copy: String| {
        assert!(vcx.update(|window, _| window.find("search-status-hint").label() == Some(copy.as_str())));
    };
    assert_hint(
        &mut vcx,
        tr_with(keys::Q_CHAT_NO_CHANNELS_MATCH, &[("query", ABSENT)]),
    );
    let all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    vcx.update(|window, cx| window.press(all, cx));
    type_text(&mut vcx, QUERY);
    assert!(app.read_with(&vcx, |app, _| app.session().is_some_and(|s| {
        s.search.search.status() == SearchStateView::Ready
            && s.search.search.merged_chat_ids() == [PRIVATE]
    })));
    assert_hint(
        &mut vcx,
        tr_with(keys::Q_CHAT_NO_CHANNELS_MATCH, &[("query", QUERY)]),
    );
    vcx.update(|window, cx| window.press("enter", cx));
    frames(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| app.search_is_open()
        && app.open_chat_id() == Some(CHAT)));

    app.update(&mut vcx, |app, cx| {
        let session = app.demo_session.as_mut().expect("local workspace");
        let _ = session.request_search(RequestPurpose::SearchPublicChats);
        cx.notify();
    });
    frames(&mut vcx);
    assert_hint(
        &mut vcx,
        tr_with(keys::Q_CHAT_SEARCHING_3, &[("query", QUERY)]),
    );
    app.update(&mut vcx, |app, cx| {
        let session = app.demo_session.as_mut().expect("local workspace");
        session
            .search
            .search
            .accept_public_chats(vec![PUBLIC], false);
        cx.notify();
    });
    frames(&mut vcx);
    assert!(vcx.update(|window, _| {
        window
            .try_find("search-status-hint")
            .is_none_or(|row| !row.visible())
    }));
    vcx.update(|window, cx| window.press("enter", cx));
    frames(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| !app.search_is_open()
        && app.open_chat_id() == Some(PUBLIC)));
}

#[gpui_kit::test]
fn cancelling_search_restores_calls_and_contacts(cx: &mut TestAppContext) {
    use crate::ui::chat_list_state::SidebarTab;

    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-search-return-tab");
    let (app, mut vcx) = open_at(cx, 1200., 700., Some(LayoutStyle::Classic));
    let shortcut = if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    };
    for tab in [SidebarTab::Calls, SidebarTab::Contacts] {
        app.update(&mut vcx, |app, cx| match tab {
            SidebarTab::Calls => app.open_calls_tab(cx),
            SidebarTab::Contacts => app.open_contacts_tab(cx),
            SidebarTab::Chats => app.open_chats_tab(cx),
        });
        frames(&mut vcx);
        vcx.simulate_keystrokes(shortcut);
        frames(&mut vcx);
        assert_global_search(&app, &mut vcx, "");
        // Opening Search again must preserve the original tab.
        vcx.simulate_keystrokes(shortcut);
        type_text(&mut vcx, GLOBAL_QUERY);
        escape(&mut vcx);
        escape(&mut vcx);
        app.read_with(&vcx, |app, _| {
            assert!(!app.search_is_open());
            assert_eq!(app.chat_list.tab, tab);
            assert_eq!(app.open_chat_id(), Some(CHAT));
        });
    }
}

#[gpui_kit::test]
fn keyboard_close_returns_to_read_only_history(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-find-history-return");
    let (app, mut vcx) = open_at(cx, 1200., 700., Some(LayoutStyle::Classic));
    app.update(&mut vcx, |app, cx| {
        app.demo_session
            .as_mut()
            .expect("demo session")
            .chats
            .get_mut(&CHAT.0)
            .expect("demo chat")
            .kind = quill::telegram::envelope::ChatKind::Supergroup {
            supergroup_id: CHAT.0,
            is_channel: true,
        };
        cx.notify();
    });
    frames(&mut vcx);
    vcx.update(|window, cx| {
        let history = app.read(cx).message_ui.history_focus.clone();
        window.focus(&history, cx);
    });
    let shortcut = if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    };
    vcx.simulate_keystrokes(shortcut);
    frames(&mut vcx);
    assert!(search_open(&app, &mut vcx));
    escape(&mut vcx);
    assert!(!search_open(&app, &mut vcx));
    assert!(vcx.update(|window, cx| app.read(cx).message_ui.history_focus.is_focused(window)));
}

#[gpui_kit::test]
fn cancelling_search_after_resize_returns_to_a_visible_conversation(cx: &mut TestAppContext) {
    use crate::ui::chat_list_state::SidebarTab;

    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-search-narrow-return");
    let (app, mut vcx) = open_at(cx, 1200., 700., Some(LayoutStyle::Classic));
    app.update(&mut vcx, |app, cx| {
        app.demo_session
            .as_mut()
            .expect("local session")
            .chats
            .get_mut(&CHAT.0)
            .expect("open channel")
            .kind = quill::telegram::envelope::ChatKind::Supergroup {
            supergroup_id: CHAT.0,
            is_channel: true,
        };
        app.open_calls_tab(cx);
    });
    frames(&mut vcx);
    let shortcut = if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    };
    vcx.update(|window, cx| window.press(shortcut, cx));
    frames(&mut vcx);
    assert_global_search(&app, &mut vcx, "");
    vcx.simulate_resize(size(px(500.), px(700.)));
    frames(&mut vcx);
    assert_global_search(&app, &mut vcx, "");
    escape(&mut vcx);
    assert!(vcx.update(|window, cx| {
        let app = app.read(cx);
        assert_eq!(app.chat_list.tab, SidebarTab::Calls);
        assert!(app.shell_layout().list.is_none());
        assert!(!app.search_is_open());
        app.message_ui.history_focus.is_focused(window)
    }));
}
