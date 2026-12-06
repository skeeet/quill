#![cfg(test)]
#![cfg(feature = "demo-capture")]
//! Chat list keyboard navigation through GPUI's real key dispatch: the
//! arrows, page keys, Home, End, Enter and Escape, in the list and in the
//! search results.

use crate::ui::app::QuillApp;
use crate::ui::chat_list_keys::{ListRow, SearchRow};
use crate::ui::chat_row::ChatListItem;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Focusable, TestAppContext, VisualTestContext, px, size};
use quill::ids::ChatId;

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn open(cx: &mut TestAppContext, demo: &str, height: f32) -> (Entity<QuillApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named(demo);
    let handle = cx.open_window(size(px(1100.), px(height)), move |window, cx| {
        let view = cx.new(|cx| QuillApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QuillShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QuillApp> = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    frames(&mut vcx);
    (app, vcx)
}

/// The ready-chats demo plus `extra` stress chats, so the list scrolls.
fn open_long(
    cx: &mut TestAppContext,
    height: f32,
    extra: usize,
) -> (Entity<QuillApp>, VisualTestContext) {
    let (app, mut vcx) = open(cx, "ready-chats", height);
    app.update(&mut vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            crate::ui::demo::add_stress_chats(session, extra);
        }
        app.notify_sidebar(cx);
        cx.notify();
    });
    frames(&mut vcx);
    (app, vcx)
}

fn focus_list(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) {
    app.update_in(vcx, |app, window, cx| window.focus(&app.focus_sidebar, cx));
    frames(vcx);
}

fn press(vcx: &mut VisualTestContext, keys: &str) {
    vcx.simulate_keystrokes(keys);
    frames(vcx);
}

/// The chat rows as listed, top to bottom.
fn listed(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> Vec<ChatId> {
    app.update(vcx, |app, _| {
        app.chat_list
            .items
            .iter()
            .filter_map(|item| match item {
                ChatListItem::Chat { id, .. } => Some(*id),
                _ => None,
            })
            .collect()
    })
}

fn highlighted(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> Option<ChatId> {
    let ids = listed(app, vcx);
    app.update(vcx, |app, _| {
        ids.into_iter()
            .find(|id| app.chat_list.keys.list_highlighted(ListRow::Chat(*id)))
    })
}

fn open_chat(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> Option<ChatId> {
    app.update(vcx, |app, _| app.session().and_then(|s| s.open_chat_id()))
}

fn list_focused(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> bool {
    app.update_in(vcx, |app, window, _| app.focus_sidebar.is_focused(window))
}

fn composer_focused(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> bool {
    app.update_in(vcx, |app, window, cx| {
        app.composer.read(cx).focus_handle(cx).is_focused(window)
    })
}

#[gpui_kit::test]
fn down_and_up_move_the_highlight(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    let ids = listed(&app, vcx);
    assert!(ids.len() >= 3, "fixture lists {} chats", ids.len());
    focus_list(&app, vcx);
    assert_eq!(highlighted(&app, vcx), None);
    press(vcx, "down");
    assert_eq!(highlighted(&app, vcx), ids.first().copied());
    press(vcx, "down");
    press(vcx, "down");
    assert_eq!(highlighted(&app, vcx), ids.get(2).copied());
    press(vcx, "up");
    assert_eq!(highlighted(&app, vcx), ids.get(1).copied());
    // The keys only move the highlight: nothing opened.
    assert!(list_focused(&app, vcx));
}

#[gpui_kit::test]
fn up_from_nothing_selects_the_first_row(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    let ids = listed(&app, vcx);
    focus_list(&app, vcx);
    press(vcx, "up");
    assert_eq!(highlighted(&app, vcx), ids.first().copied());
    press(vcx, "up");
    assert_eq!(highlighted(&app, vcx), ids.first().copied());
}

#[gpui_kit::test]
fn home_and_end_jump_to_the_ends(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    let ids = listed(&app, vcx);
    focus_list(&app, vcx);
    press(vcx, "down");
    press(vcx, "end");
    assert_eq!(highlighted(&app, vcx), ids.last().copied());
    press(vcx, "home");
    assert_eq!(highlighted(&app, vcx), ids.first().copied());
}

#[gpui_kit::test]
fn end_scrolls_the_virtual_list_to_the_row(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_long(cx, 420., 40);
    let vcx = &mut vcx;
    focus_list(&app, vcx);
    press(vcx, "down");
    let top = app.update(vcx, |app, _| app.chat_list.scroll.offset().y);
    assert_eq!(top, px(0.));
    press(vcx, "end");
    let bottom = app.update(vcx, |app, _| app.chat_list.scroll.offset().y);
    assert!(bottom < px(0.), "End did not scroll the list ({bottom:?})");
    press(vcx, "home");
    let back = app.update(vcx, |app, _| app.chat_list.scroll.offset().y);
    assert_eq!(back, px(0.));
}

#[gpui_kit::test]
fn page_keys_move_by_a_page(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_long(cx, 420., 40);
    let vcx = &mut vcx;
    let ids = listed(&app, vcx);
    focus_list(&app, vcx);
    let page = app.update(vcx, |app, _| {
        crate::ui::chat_list_keys::rows_per_page(
            app.chat_list.scroll.bounds().size.height,
            crate::ui::chat_row::chat_row_height(
                false,
                app.appearance.preview_lines,
                app.density(),
            ),
        )
    });
    assert!(page >= 2, "page of {page} rows");
    // Nothing selected: Page Down selects the first row and walks on.
    press(vcx, "pagedown");
    let expected = ids.get((page - 1).min(ids.len() - 1)).copied();
    assert_eq!(highlighted(&app, vcx), expected);
    press(vcx, "pageup");
    assert_eq!(highlighted(&app, vcx), ids.first().copied());
    let scrolled = app.update(vcx, |app, _| app.chat_list.scroll.offset().y);
    assert_eq!(scrolled, px(0.));
}

#[gpui_kit::test]
fn enter_opens_the_highlighted_chat_and_focuses_the_composer(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    let ids = listed(&app, vcx);
    focus_list(&app, vcx);
    press(vcx, "down");
    press(vcx, "down");
    let target = ids.get(1).copied();
    assert_ne!(open_chat(&app, vcx), target);
    press(vcx, "enter");
    assert_eq!(open_chat(&app, vcx), target);
    assert!(composer_focused(&app, vcx));
    // tdesktop keeps the selection on the row it opened.
    assert_eq!(highlighted(&app, vcx), target);
}

#[gpui_kit::test]
fn enter_with_nothing_highlighted_opens_the_first_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    let ids = listed(&app, vcx);
    focus_list(&app, vcx);
    press(vcx, "enter");
    assert_eq!(open_chat(&app, vcx), ids.first().copied());
    assert_eq!(highlighted(&app, vcx), ids.first().copied());
}

#[gpui_kit::test]
fn escape_from_the_composer_closes_the_chat_and_focuses_the_list(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    let ids = listed(&app, vcx);
    focus_list(&app, vcx);
    press(vcx, "down");
    press(vcx, "down");
    press(vcx, "enter");
    let opened = ids.get(1).copied();
    assert_eq!(open_chat(&app, vcx), opened);
    assert!(composer_focused(&app, vcx));
    press(vcx, "escape");
    assert_eq!(open_chat(&app, vcx), None);
    assert!(list_focused(&app, vcx));
    // The chat it came from stays highlighted, so Down continues from it.
    assert_eq!(highlighted(&app, vcx), opened);
    press(vcx, "down");
    assert_eq!(highlighted(&app, vcx), ids.get(2).copied());
}

#[gpui_kit::test]
fn escape_then_down_then_enter_from_a_mouse_opened_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats-composer", 800.);
    let vcx = &mut vcx;
    let ids = listed(&app, vcx);
    let opened = open_chat(&app, vcx);
    assert!(opened.is_some(), "the demo opens a chat");
    app.update_in(vcx, |app, window, cx| {
        app.composer.update(cx, |input, cx| input.focus(window, cx));
    });
    frames(vcx);
    press(vcx, "escape");
    assert_eq!(open_chat(&app, vcx), None);
    assert!(list_focused(&app, vcx));
    // The closed chat's row is the selection: drawn, and stepped from.
    assert_eq!(highlighted(&app, vcx), opened);
    let at = ids.iter().position(|id| Some(*id) == opened);
    let next = at.and_then(|at| ids.get(at + 1)).copied();
    press(vcx, "down");
    assert_eq!(highlighted(&app, vcx), next);
    press(vcx, "enter");
    assert_eq!(open_chat(&app, vcx), next);
}

#[gpui_kit::test]
fn escape_in_the_list_goes_back_to_the_open_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    focus_list(&app, vcx);
    press(vcx, "enter");
    let opened = open_chat(&app, vcx);
    assert!(opened.is_some());
    focus_list(&app, vcx);
    press(vcx, "escape");
    assert_eq!(open_chat(&app, vcx), opened);
    assert!(composer_focused(&app, vcx));
}

#[gpui_kit::test]
fn arrows_in_the_composer_leave_the_list_alone(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats-composer", 800.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        app.composer.update(cx, |input, cx| input.focus(window, cx));
    });
    frames(vcx);
    press(vcx, "down");
    press(vcx, "end");
    assert_eq!(highlighted(&app, vcx), None);
    assert!(composer_focused(&app, vcx));
}

#[gpui_kit::test]
fn a_mouse_move_over_the_list_hands_the_selection_back(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    focus_list(&app, vcx);
    press(vcx, "down");
    assert!(highlighted(&app, vcx).is_some());
    let bounds = app.update(vcx, |app, _| app.chat_list.scroll.bounds());
    vcx.simulate_mouse_move(bounds.center(), None, gpui_kit::Modifiers::default());
    frames(vcx);
    assert_eq!(highlighted(&app, vcx), None);
}

#[gpui_kit::test]
fn the_list_shows_focus_only_from_the_keyboard(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    focus_list(&app, vcx);
    let pointer = app.update_in(vcx, |app, window, _| app.chat_list_focus_visible(window));
    assert!(!pointer);
    press(vcx, "down");
    let keyboard = app.update_in(vcx, |app, window, _| app.chat_list_focus_visible(window));
    assert!(keyboard);
}

fn search_highlight(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> Option<SearchRow> {
    app.update(vcx, |app, _| app.chat_list.keys.search_highlight())
}

#[gpui_kit::test]
fn arrows_in_the_search_field_walk_the_results_and_enter_opens_one(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| app.open_search_ui(window, cx));
    frames(vcx);
    // The demo filters its chats by title locally.
    vcx.simulate_input("a");
    frames(vcx);
    let order = app.update(vcx, |app, _| app.chat_list.keys.search_rows());
    assert!(order.len() >= 2, "{} search rows", order.len());
    press(vcx, "down");
    assert_eq!(search_highlight(&app, vcx), order.first().copied());
    press(vcx, "down");
    assert_eq!(search_highlight(&app, vcx), order.get(1).copied());
    press(vcx, "up");
    assert_eq!(search_highlight(&app, vcx), order.first().copied());
    press(vcx, "down");
    let second = order.get(1).copied().expect("second result");
    assert_eq!(search_highlight(&app, vcx), Some(second));
    let target = match second {
        SearchRow::Chat(id)
        | SearchRow::PublicChat(id)
        | SearchRow::Message(id, _)
        | SearchRow::Top(id) => id,
    };
    press(vcx, "enter");
    assert_eq!(open_chat(&app, vcx), Some(target));
    assert!(!app.update(vcx, |app, _| app.search_is_open()));
}

#[gpui_kit::test]
fn enter_in_channel_search_uses_the_first_visible_result(cx: &mut TestAppContext) {
    use quill::search_tabs::SearchTab;

    let private = ChatId(12);
    let channel = ChatId(13);
    for (known, public, expected) in [
        (
            vec![private, channel],
            Vec::new(),
            Some(SearchRow::Chat(channel)),
        ),
        (
            vec![private],
            vec![channel],
            Some(SearchRow::PublicChat(channel)),
        ),
        (vec![private], Vec::new(), None),
    ] {
        let (app, mut vcx) = open(cx, "ready-chats", 800.);
        let initial = open_chat(&app, &mut vcx);
        assert_ne!(initial, Some(private));
        assert_ne!(initial, Some(channel));
        app.update_in(&mut vcx, |app, window, cx| app.open_search_ui(window, cx));
        frames(&mut vcx);
        vcx.simulate_input("Demo");
        frames(&mut vcx);
        vcx.update(|window, cx| window.click(("search-tab", SearchTab::Channels as u64), cx));
        app.update_in(&mut vcx, |app, window, cx| {
            let session = app.demo_session.as_mut().expect("seeded session");
            let search = &mut session.search.search;
            assert_eq!(SearchTab::of(&search.filters), SearchTab::Channels);
            search.accept_chats(known, false);
            search.accept_public_chats(public, false);
            app.search_ui
                .input
                .update(cx, |input, cx| input.focus(window, cx));
            app.notify_sidebar(cx);
            cx.notify();
        });
        frames(&mut vcx);
        assert_eq!(search_highlight(&app, &mut vcx), None);
        assert_eq!(
            app.read_with(&vcx, |app, _| app.chat_list.keys.search_rows()),
            expected.into_iter().collect::<Vec<_>>()
        );
        press(&mut vcx, "enter");
        assert_eq!(
            open_chat(&app, &mut vcx),
            if expected.is_some() {
                Some(channel)
            } else {
                initial
            },
            "{expected:?}"
        );
        assert_eq!(
            app.read_with(&vcx, |app, _| app.search_is_open()),
            expected.is_none()
        );
    }
}

#[gpui_kit::test]
fn enter_cannot_open_results_from_before_a_category_or_query_change(cx: &mut TestAppContext) {
    for new_query in [None, Some("nothing matches this")] {
        let (app, mut vcx) = open(cx, "ready-chats", 800.);
        app.update_in(&mut vcx, |app, window, cx| app.open_search_ui(window, cx));
        frames(&mut vcx);
        vcx.simulate_input("Demo chat B");
        frames(&mut vcx);
        press(&mut vcx, "down");
        assert_eq!(
            search_highlight(&app, &mut vcx),
            Some(SearchRow::Chat(ChatId(12)))
        );
        let initial = open_chat(&app, &mut vcx);
        assert_ne!(initial, Some(ChatId(12)));

        // Keep both actions in one update so no new results can be drawn between them.
        app.update_in(&mut vcx, |app, window, cx| {
            if let Some(query) = new_query {
                app.sync_search_query(query, cx);
            } else {
                app.pick_search_tab(quill::search_tabs::SearchTab::Channels, cx);
            }
            app.activate_first_search_result(window, cx);
        });
        assert_eq!(open_chat(&app, &mut vcx), initial);
        assert!(app.read_with(&vcx, |app, _| app.search_is_open()));
    }
}

#[gpui_kit::test]
fn enter_opens_a_joined_channel_when_browsing_with_no_query(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-chats", 800.);
    let channel = ChatId(13);
    assert_ne!(open_chat(&app, &mut vcx), Some(channel));
    app.update_in(&mut vcx, |app, window, cx| app.open_search_ui(window, cx));
    frames(&mut vcx);
    vcx.update(|window, cx| {
        window.click(
            ("search-tab", quill::search_tabs::SearchTab::Channels as u64),
            cx,
        );
    });
    frames(&mut vcx);
    vcx.update(|window, cx| window.click("sidebar-search-field", cx));
    frames(&mut vcx);
    assert_eq!(
        app.read_with(&vcx, |app, _| app.chat_list.keys.search_rows()),
        [SearchRow::Chat(channel)]
    );
    press(&mut vcx, "enter");
    assert_eq!(open_chat(&app, &mut vcx), Some(channel));
}

fn open_folder_navigation(cx: &mut TestAppContext) -> (Entity<QuillApp>, VisualTestContext) {
    let (app, mut vcx) = crate::ui::history::demo_chat::open(cx, 120);
    vcx.update(|_, cx| bind_keys(cx));
    app.update_in(&mut vcx, |app, window, cx| {
        app.appearance.folder_tabs_view = quill::folder_icons::FolderTabsView::Left;
        if let Some(session) = app.demo_session.as_mut() {
            use quill::diagnostics::{DiagnosticSink, MemorySink};
            use std::sync::{Arc, atomic::AtomicU64};

            let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
            let seq = AtomicU64::new(session.last_seq);
            for json in [
                r#"{"@type":"updateChatReadInbox","chat_id":11,"last_read_inbox_message_id":2119,"unread_count":0}"#,
                r#"{"@type":"updateChatReadInbox","chat_id":12,"last_read_inbox_message_id":40,"unread_count":1}"#,
                r#"{"@type":"updateChatPosition","chat_id":13,"position":{"list":{"@type":"chatListMain"},"order":"0"}}"#,
                r#"{"@type":"updateChatPosition","chat_id":13,"position":{"list":{"@type":"chatListArchive"},"order":"10"}}"#,
                r#"{"@type":"updateChatPosition","chat_id":12,"position":{"list":{"@type":"chatListFolder","chat_folder_id":7},"order":"20"}}"#,
            ] {
                if let Some(update) = quill::telegram::client::copy_and_parse(json, &seq, &sink) {
                    session.apply(update);
                }
            }
            session.chat_list.chat_folders.push(quill::telegram::envelope::ChatFolderInfo {
                id: 7,
                name: "Work".into(),
                icon_name: String::new(),
                color_id: -1,
                is_shareable: false,
                has_my_invite_links: false,
            });
        }
        app.composer.update(cx, |input, cx| input.focus(window, cx));
        app.notify_sidebar(cx);
        cx.notify();
    });
    frames(&mut vcx);
    vcx.simulate_input("draft while browsing");
    frames(&mut vcx);
    app.update(&mut vcx, |app, cx| {
        app.history.scroller.update(cx, |state, cx| {
            assert!(state.scroll_to_offset(
                gpui_kit::ListOffset {
                    item_ix: 40,
                    offset_in_item: px(12.),
                },
                cx,
            ));
        });
    });
    frames(&mut vcx);
    assert!(!app.read_with(&vcx, |app, cx| {
        app.history.scroller.read(cx).is_following_tail()
    }));
    assert_eq!(open_chat(&app, &mut vcx), Some(ChatId(11)));
    assert_eq!(
        app.read_with(&vcx, |app, cx| app.composer.read(cx).value()),
        "draft while browsing"
    );
    (app, vcx)
}

fn check_folder_navigation(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) {
    use crate::ui::app::ChatListFilter;

    let snapshot = |vcx: &VisualTestContext| {
        app.read_with(vcx, |app, cx| {
            let top = app.history.scroller.read(cx).logical_scroll_top();
            (
                app.session().map(|session| session.view_generation),
                app.composer.read(cx).value(),
                top.item_ix,
                top.offset_in_item,
            )
        })
    };
    let before = snapshot(vcx);
    for (slot, filter, folder, other_chat) in [
        (2usize, ChatListFilter::Unread, None, ChatId(12)),
        (1, ChatListFilter::All, Some(7), ChatId(12)),
        (3, ChatListFilter::Archived, None, ChatId(13)),
        (0, ChatListFilter::All, None, ChatId(12)),
    ] {
        vcx.update(|window, cx| window.click(("folder-rail-item", slot), cx));
        frames(vcx);
        assert_eq!(
            app.read_with(vcx, |app, _| (
                app.chat_list.view.filter(),
                app.chat_list.view.folder()
            )),
            (filter, folder)
        );
        let rows = listed(app, vcx);
        assert!(
            rows.contains(&other_chat),
            "fixture chat is listed in {filter:?}"
        );
        assert_eq!(rows.contains(&ChatId(11)), slot == 0, "{filter:?}");
        assert_eq!(open_chat(app, vcx), Some(ChatId(11)), "{filter:?}");
        assert_eq!(highlighted(app, vcx), None, "{filter:?}");
        assert_eq!(snapshot(vcx), before, "{filter:?}");
    }

    vcx.update(|window, cx| window.click(("chat-row", 12u64), cx));
    frames(vcx);
    assert_eq!(open_chat(app, vcx), Some(ChatId(12)));
}

#[gpui_kit::test]
fn folder_filter_preserves_open_chat_and_draft(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_folder_navigation(cx);
    check_folder_navigation(&app, &mut vcx);
}

#[gpui_kit::test]
fn folder_filter_preserves_open_chat_with_menu_escape(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_folder_navigation(cx);
    let position = vcx.update(|window, _| window.find(("chat-row", 11u64)).bounds().center());
    vcx.simulate_mouse_down(
        position,
        gpui_kit::MouseButton::Right,
        gpui_kit::Modifiers::none(),
    );
    vcx.simulate_mouse_up(
        position,
        gpui_kit::MouseButton::Right,
        gpui_kit::Modifiers::none(),
    );
    frames(&mut vcx);
    assert_eq!(
        app.read_with(&vcx, |app, _| app
            .message_ui
            .menu
            .row()
            .map(|row| row.chat_id)),
        Some(ChatId(11))
    );
    press(&mut vcx, "down");
    assert!(vcx.update(|window, cx| app.read(cx).frame.menu.focus.contains_focused(window, cx)));
    press(&mut vcx, "escape");
    assert!(app.read_with(&vcx, |app, _| !app.context_menu_open()));
    assert_eq!(
        app.read_with(&vcx, |app, cx| app.composer.read(cx).value()),
        "draft while browsing"
    );
    assert_eq!(open_chat(&app, &mut vcx), Some(ChatId(11)));
    check_folder_navigation(&app, &mut vcx);
}

#[gpui_kit::test]
fn archive_entry_is_reachable_with_and_without_the_folder_rail(cx: &mut TestAppContext) {
    use crate::ui::app::ChatListFilter;
    use quill::folder_icons::FolderTabsMode;
    use quill::layout_style::LayoutStyle;
    use quill::state::UnreadPair;

    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-archive-destination");
    let (app, mut vcx) = open_folder_navigation(cx);
    app.update(&mut vcx, |app, cx| {
        app.frame.sidebar.pin();
        app.set_appearance(cx, |a| a.layout = LayoutStyle::Floating);
        if let Some(session) = app.demo_session.as_mut() {
            if let Some(chat) = session.chats.get_mut(&13) {
                chat.unread_count = 3;
            }
            session.chat_list.unread_totals.archive.chats = Some(UnreadPair { all: 1, unmuted: 0 });
        }
        app.notify_sidebar(cx);
        cx.notify();
    });
    frames(&mut vcx);

    let list_archive = |vcx: &VisualTestContext| {
        app.read_with(vcx, |app, _| {
            app.chat_list.items.iter().find_map(|item| match item {
                ChatListItem::ArchiveRow { .. } => Some("row"),
                ChatListItem::ArchiveBar => Some("bar"),
                _ => None,
            })
        })
    };
    let filter = |vcx: &VisualTestContext| app.read_with(vcx, |app, _| app.chat_list.view.filter());
    let choose_all = |vcx: &mut VisualTestContext| {
        // The selected Archive tab can scroll All out of the narrow strip.
        vcx.update(|window, cx| window.click("folder-tabs-more", cx));
        frames(vcx);
        let target = vcx.update(|window, _| {
            gpui_base::test_support::snapshots(window)
                .into_iter()
                .find(|node| {
                    node.visible()
                        && node.role() == Some(gpui_kit::Role::MenuItem)
                        && node.label() == Some("All")
                })
                .map(|node| node.bounds().center())
        });
        assert!(target.is_some(), "All is available in folder overflow");
        if let Some(position) = target {
            vcx.simulate_click(position, gpui_kit::Modifiers::none());
        }
        frames(vcx);
        assert_eq!(filter(vcx), ChatListFilter::All);
    };
    let archive = ("folder-rail-item", 3usize);
    assert_eq!(list_archive(&vcx), None, "the rail owns the Archive entry");
    for mode in [
        FolderTabsMode::IconsOnly,
        FolderTabsMode::TextOnly,
        FolderTabsMode::TextAndIcons,
    ] {
        app.update(&mut vcx, |app, cx| {
            app.appearance.folder_tabs_mode = mode;
            cx.notify();
        });
        frames(&mut vcx);
        vcx.update(|window, _| {
            let destination = window.find(archive);
            assert!(destination.visible(), "{mode:?}");
            assert_eq!(destination.label(), Some("Archive"), "{mode:?}");
            assert_eq!(destination.description(), Some("1 unread chat"), "{mode:?}");
        });
    }

    vcx.update(|window, cx| window.click(("folder-rail-item", 2usize), cx));
    frames(&mut vcx);
    press(&mut vcx, "tab");
    press(&mut vcx, "enter");
    if let Ok(keystroke) = gpui_kit::Keystroke::parse("enter") {
        vcx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
    }
    frames(&mut vcx);
    assert_eq!(filter(&vcx), ChatListFilter::Archived);
    assert_eq!(listed(&app, &mut vcx), [ChatId(13)]);
    assert_eq!(
        vcx.update(|window, _| window.find(archive).selected()),
        Some(true)
    );

    vcx.simulate_resize(size(px(800.), px(700.)));
    frames(&mut vcx);
    assert_eq!(filter(&vcx), ChatListFilter::Archived);
    assert!(!app.read_with(&vcx, |app, _| app.folder_rail_active()));
    vcx.update(|window, cx| window.click("sidebar-toggle", cx));
    app.update(&mut vcx, |app, _| {
        app.frame.sidebar.advance(
            crate::ui::sidebar_reveal::SLIDE_DURATION + std::time::Duration::from_millis(60),
        );
    });
    frames(&mut vcx);
    assert_eq!(
        vcx.update(|window, _| window.within("folder-tabs").find(3usize).selected()),
        Some(true)
    );

    choose_all(&mut vcx);
    frames(&mut vcx);
    assert_eq!(list_archive(&vcx), Some("row"));
    focus_list(&app, &mut vcx);
    press(&mut vcx, "home");
    press(&mut vcx, "enter");
    assert_eq!(filter(&vcx), ChatListFilter::Archived);

    choose_all(&mut vcx);
    app.update(&mut vcx, |app, cx| {
        app.appearance.archive_collapsed = true;
        app.notify_sidebar(cx);
        cx.notify();
    });
    frames(&mut vcx);
    assert_eq!(list_archive(&vcx), Some("bar"));
    app.update(&mut vcx, |app, cx| {
        app.appearance.archive_in_main_menu = true;
        app.notify_sidebar(cx);
        cx.notify();
    });
    frames(&mut vcx);
    assert_eq!(list_archive(&vcx), None);

    vcx.simulate_resize(size(px(1100.), px(700.)));
    frames(&mut vcx);
    app.update(&mut vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            session.archive_order.clear();
            session.chat_list.unread_totals.archive.chats = None;
        }
        app.notify_sidebar(cx);
        cx.notify();
    });
    frames(&mut vcx);
    vcx.update(|window, cx| window.click(archive, cx));
    frames(&mut vcx);
    assert_eq!(filter(&vcx), ChatListFilter::Archived);
    assert!(listed(&app, &mut vcx).is_empty());
    assert!(vcx.update(|window, _| window.find(archive).description().is_none()));
    assert_eq!(open_chat(&app, &mut vcx), Some(ChatId(11)));
}

#[gpui_kit::test]
fn global_search_scope_and_overflow_are_reachable_by_keyboard(cx: &mut TestAppContext) {
    use quill::search_tabs::SearchTab;
    use quill::telegram::envelope::ParsedCommunity;

    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-global-search-scope");
    let (app, mut vcx) = open(cx, "ready-chats", 680.);
    let initial = open_chat(&app, &mut vcx);
    assert!(initial.is_some());
    app.update(&mut vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            session.groups.communities.insert(
                41,
                ParsedCommunity {
                    id: 41,
                    have_access: true,
                    name: "Dispatch and operations".into(),
                    photo: None,
                    date: 0,
                    is_owner: false,
                    can_change_info: false,
                    can_ban_members: false,
                    members_can_edit_chat_list: false,
                    can_edit_chat_list: false,
                    are_chats_collapsed: false,
                },
            );
        }
        app.frame.sidebar_width = px(240.);
        let now = app.frame.sidebar.now();
        app.frame.sidebar.set_hidden(true, false, now);
        app.notify_sidebar(cx);
        cx.notify();
    });
    frames(&mut vcx);

    let click = |vcx: &mut VisualTestContext, id: &'static str| {
        vcx.update(|window, cx| window.click(id, cx));
        frames(vcx);
    };
    let key = |vcx: &mut VisualTestContext, keys: &'static str| {
        vcx.update(|window, cx| window.press(keys, cx));
        frames(vcx);
    };
    let menu_labels = |vcx: &mut VisualTestContext| {
        vcx.update(|window, _| {
            gpui_base::test_support::snapshots(window)
                .into_iter()
                .filter(|node| node.visible() && node.role() == Some(gpui_kit::Role::MenuItem))
                .filter_map(|node| node.label().map(str::to_owned))
                .collect::<Vec<_>>()
        })
    };

    click(&mut vcx, "search");
    assert!(app.read_with(&vcx, |app, _| app.search_is_open()));
    assert!(
        vcx.update(|window, _| {
            window
                .try_find("sidebar-search-field")
                .is_some_and(|field| field.visible())
        }),
        "opening global search reveals its field when the list is hidden"
    );
    assert!(app.update_in(&mut vcx, |app, window, cx| {
        app.search_ui
            .input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }));
    click(&mut vcx, "search-categories");
    let options = menu_labels(&mut vcx);
    for option in SearchTab::strip(false)
        .into_iter()
        .filter(|tab| !matches!(tab, SearchTab::Chats | SearchTab::Channels))
    {
        assert!(
            options.iter().any(|label| label == option.label()),
            "{option:?}"
        );
    }
    key(&mut vcx, "down");
    key(&mut vcx, "enter");
    assert_eq!(
        app.read_with(&vcx, |app, _| {
            app.session()
                .map(|session| SearchTab::of(&session.search.search.filters))
        }),
        Some(SearchTab::Apps)
    );
    vcx.update(|window, cx| window.click(("search-tab", SearchTab::Chats as u64), cx));
    frames(&mut vcx);
    click(&mut vcx, "search-community-filter");
    assert!(
        menu_labels(&mut vcx)
            .iter()
            .any(|label| label == "Dispatch and operations")
    );
    key(&mut vcx, "down");
    key(&mut vcx, "down");
    key(&mut vcx, "enter");
    assert_eq!(
        app.read_with(&vcx, |app, _| {
            app.session().and_then(|s| s.search.search.community_filter)
        }),
        Some(41)
    );

    click(&mut vcx, "sidebar-search-field");
    vcx.update(|window, cx| window.input("qzxnomatch", cx));
    frames(&mut vcx);
    assert!(app.read_with(&vcx, |app, _| {
        app.session()
            .is_some_and(|s| s.search.search.query == "qzxnomatch")
    }));
    assert!(vcx.update(|window, _| window.find("search-status-hint").visible()));
    click(&mut vcx, "search-clear");
    assert!(!app.read_with(&vcx, |app, _| app.search_is_open()));
    assert_eq!(open_chat(&app, &mut vcx), initial);
    app.update(&mut vcx, |app, cx| {
        let now = app.frame.sidebar.now();
        app.frame.sidebar.set_hidden(false, false, now);
        cx.notify();
    });
    frames(&mut vcx);
    assert!(vcx.update(|window, _| window.try_find("search").is_none()));
    click(&mut vcx, "sidebar-search-field");
    assert!(app.read_with(&vcx, |app, _| app.search_is_open()));
    click(&mut vcx, "search-clear");
    assert_eq!(open_chat(&app, &mut vcx), initial);
    click(&mut vcx, "chat-find");
    assert!(app.read_with(&vcx, |app, _| app.chat_search_is_open()
        && !app.search_is_open()));
}

#[gpui_kit::test]
fn global_search_fallback_preserves_chat_in_drawer_and_single_column(cx: &mut TestAppContext) {
    use quill::density::Density;
    use quill::layout_style::LayoutStyle;

    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-global-search-width");
    for (layout, density, width) in [
        (LayoutStyle::Classic, Density::Compact, 500.),
        (LayoutStyle::Floating, Density::Standard, 785.),
        (LayoutStyle::Floating, Density::Compact, 785.),
    ] {
        let (app, mut vcx) = open(cx, "ready-chats", 680.);
        app.update(&mut vcx, |app, cx| {
            app.set_appearance(cx, |settings| {
                settings.layout = layout;
                settings.density = density;
            });
        });
        vcx.update(|window, _| window.set_a11y_forced(true));
        vcx.simulate_resize(size(px(width), px(680.)));
        frames(&mut vcx);
        let initial = open_chat(&app, &mut vcx);
        assert!(initial.is_some());
        let stored_hidden = app.read_with(&vcx, |app, _| app.frame.sidebar.hidden());
        vcx.update(|window, cx| {
            let search = window.find("search");
            assert_eq!(search.label(), Some("Search chats and messages"));
            let size = search.bounds().size;
            assert_eq!(size.width > size.height, layout == LayoutStyle::Floating);
            window.click("search", cx);
        });
        frames(&mut vcx);
        assert!(
            vcx.update(|window, _| window.find("sidebar-search-field").visible()),
            "{layout:?}"
        );
        assert_eq!(open_chat(&app, &mut vcx), initial);
        vcx.update(|window, cx| window.click("search-clear", cx));
        frames(&mut vcx);
        assert!(!app.read_with(&vcx, |app, _| app.search_is_open()));
        assert_eq!(open_chat(&app, &mut vcx), initial);
        assert_eq!(
            app.read_with(&vcx, |app, _| app.frame.sidebar.hidden()),
            stored_hidden
        );
    }
}

#[gpui_kit::test]
fn fallback_archive_names_the_exact_unread_total_in_both_themes(cx: &mut TestAppContext) {
    use quill::app_theme::{BuiltinTheme, ThemeId};
    use quill::folder_icons::FolderTabsView;
    use quill::lang::{keys, trn_decimal};
    use quill::state::UnreadPair;

    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-archive-exact-total");
    let (app, mut vcx) = open_folder_navigation(cx);
    vcx.update(|window, _| window.set_a11y_forced(true));
    app.update(&mut vcx, |app, cx| {
        app.frame.sidebar.pin();
        app.set_appearance(cx, |appearance| {
            appearance.layout = quill::layout_style::LayoutStyle::Classic;
            appearance.folder_tabs_view = FolderTabsView::Top;
            appearance.archive_in_main_menu = false;
        });
        let session = app.demo_session.as_mut().expect("archive fixture");
        session.chat_list.unread_totals.archive.chats = Some(UnreadPair {
            all: 31_234,
            unmuted: 0,
        });
        app.notify_sidebar(cx);
    });
    let exact = trn_decimal(keys::Q_CHATLIST_UNREAD_CHATS_2, 31_234);
    for (theme, night) in [(BuiltinTheme::Day, false), (BuiltinTheme::Night, true)] {
        for (id, collapsed) in [("archive-row", false), ("archive-bar", true)] {
            app.update(&mut vcx, |app, cx| {
                app.choose_app_theme(ThemeId::Builtin(theme), night, cx);
                app.set_appearance(cx, |appearance| appearance.archive_collapsed = collapsed);
                app.notify_sidebar(cx);
            });
            frames(&mut vcx);
            assert!(
                vcx.update(|window, _| {
                    window.try_find(id).is_some_and(|row| {
                        row.visible() && row.description() == Some(exact.as_str())
                    })
                }),
                "{theme:?}: {id}"
            );
        }
    }
}
