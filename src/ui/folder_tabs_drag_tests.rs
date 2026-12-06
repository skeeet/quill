use crate::ui::app::QuillApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, ElementId, Entity, TestAppContext, VisualTestContext, px, size};
use quill::folder_icons::{FolderTabsMode, FolderTabsView};
use quill::folder_order::FolderTab;
use quill::telegram::envelope::ChatFolderInfo;

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn folder(id: i32, name: &str) -> ChatFolderInfo {
    ChatFolderInfo {
        id,
        name: name.into(),
        icon_name: String::new(),
        color_id: -1,
        is_shareable: false,
        has_my_invite_links: false,
    }
}

fn open(
    cx: &mut TestAppContext,
    premium: bool,
    view: FolderTabsView,
) -> (Entity<QuillApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named("ready-chats");
    let handle = cx.open_window(size(px(1100.), px(900.)), move |window, cx| {
        let view = cx.new(|cx| QuillApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QuillShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QuillApp> = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    app.update(&mut vcx, |app, cx| {
        app.appearance.folder_tabs_view = view;
        if let Some(session) = app.demo_session.as_mut() {
            session.payments.premium_option = Some(premium);
            session.chat_list.chat_folders = vec![folder(7, "Work"), folder(8, "Family")];
            session.chat_list.main_list_position = 0;
        }
        cx.notify();
    });
    frames(&mut vcx);
    (app, vcx)
}

fn tabs(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> Vec<FolderTab> {
    app.update(vcx, |app, _| {
        app.session()
            .map(|s| s.chat_list.folder_order().tabs())
            .unwrap_or_default()
    })
}

fn rail_item(ix: usize) -> ElementId {
    ("folder-rail-item", ix).into()
}

fn drag_in_strip(vcx: &mut VisualTestContext, from: usize, to: usize) {
    vcx.update(|window, cx| {
        window
            .within("folder-tabs")
            .drag_to(ElementId::from(from), ElementId::from(to), cx)
    });
    frames(vcx);
}

#[gpui_kit::test]
fn premium_drags_all_chats_after_a_folder_in_the_strip(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, true, FolderTabsView::Top);
    let vcx = &mut vcx;
    drag_in_strip(vcx, 0, 2);
    assert_eq!(
        tabs(&app, vcx),
        vec![FolderTab::Folder(7), FolderTab::Folder(8), FolderTab::Main]
    );
    drag_in_strip(vcx, 2, 1);
    assert_eq!(
        tabs(&app, vcx),
        vec![FolderTab::Folder(7), FolderTab::Main, FolderTab::Folder(8)]
    );
}

#[gpui_kit::test]
fn free_account_keeps_all_chats_first(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, false, FolderTabsView::Top);
    let vcx = &mut vcx;
    drag_in_strip(vcx, 0, 2);
    assert_eq!(
        tabs(&app, vcx),
        vec![FolderTab::Main, FolderTab::Folder(7), FolderTab::Folder(8)],
        "All chats does not move"
    );
    drag_in_strip(vcx, 2, 0);
    assert_eq!(
        tabs(&app, vcx),
        vec![FolderTab::Main, FolderTab::Folder(7), FolderTab::Folder(8)],
        "nothing takes its slot"
    );
    drag_in_strip(vcx, 2, 1);
    assert_eq!(
        tabs(&app, vcx),
        vec![FolderTab::Main, FolderTab::Folder(8), FolderTab::Folder(7)],
        "folders still reorder"
    );
}

#[gpui_kit::test]
fn premium_drags_all_chats_in_the_folder_column(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, true, FolderTabsView::Left);
    let vcx = &mut vcx;
    vcx.update(|window, cx| window.drag_to(rail_item(0), rail_item(1), cx));
    frames(vcx);
    assert_eq!(
        tabs(&app, vcx),
        vec![FolderTab::Folder(7), FolderTab::Main, FolderTab::Folder(8)]
    );
}

#[gpui_kit::test]
fn a_move_from_another_device_reorders_the_tabs(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, true, FolderTabsView::Left);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            session.chat_list.main_list_position = 2;
        }
        cx.notify();
    });
    frames(vcx);
    let last = vcx.update(|window, _| {
        window
            .try_find(rail_item(2))
            .map(|e| e.label().map(str::to_owned))
    });
    assert_eq!(last.flatten().as_deref(), Some("All"));
}

#[gpui_kit::test]
fn unread_filter_and_named_folder_remain_distinct(cx: &mut TestAppContext) {
    use crate::ui::app::ChatListFilter;
    use quill::ids::ChatId;

    let activate = |vcx: &mut VisualTestContext, movement| {
        vcx.simulate_keystrokes(movement);
        frames(vcx);
        // GPUI activates a focused clickable control on key release.
        vcx.simulate_keystrokes("enter");
        if let Ok(keystroke) = gpui_kit::Keystroke::parse("enter") {
            vcx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
        }
        frames(vcx);
    };

    for (view, mode) in [
        (FolderTabsView::Top, FolderTabsMode::Default),
        (FolderTabsView::Left, FolderTabsMode::Default),
        (FolderTabsView::Left, FolderTabsMode::IconsOnly),
    ] {
        let (app, mut vcx) = open(cx, false, view);
        app.update(&mut vcx, |app, cx| {
            app.appearance.folder_tabs_mode = mode;
            if let Some(session) = app.demo_session.as_mut() {
                session.chat_list.chat_folders = vec![folder(7, "Unread")];
                if let Some(chat) = session.chats.get_mut(&11) {
                    chat.unread_count = 1;
                    chat.folder_positions.insert(7, 20);
                }
                if let Some(chat) = session.chats.get_mut(&12) {
                    chat.folder_positions.insert(7, 10);
                }
                if let Some(chat) = session.chats.get_mut(&13) {
                    chat.unread_count = 2;
                }
            }
            app.notify_sidebar(cx);
            cx.notify();
        });
        frames(&mut vcx);

        let labels_and_selection = |vcx: &mut VisualTestContext, scope, selected| {
            vcx.update(|window, _| {
                let (folder, filter) = match view {
                    FolderTabsView::Top => {
                        let strip = window.within("folder-tabs");
                        (strip.find(1usize), strip.find(2usize))
                    }
                    FolderTabsView::Left => (window.find(rail_item(1)), window.find(rail_item(2))),
                };
                assert_eq!(folder.label(), Some("Folder: Unread"), "{view:?}");
                assert_eq!(filter.label(), Some(scope), "{view:?}");
                assert_eq!(folder.selected(), Some(selected == 1), "{view:?}");
                assert_eq!(filter.selected(), Some(selected == 2), "{view:?}");
                assert!(folder.visible() && filter.visible(), "{view:?}");
            });
        };
        labels_and_selection(&mut vcx, "Unread in All chats", 0);
        for (slot, filter, folder, expected, scope) in [
            (
                2usize,
                ChatListFilter::Unread,
                None,
                vec![ChatId(11), ChatId(13)],
                "Unread in All chats",
            ),
            (
                1,
                ChatListFilter::All,
                Some(7),
                vec![ChatId(11), ChatId(12)],
                "Unread in Unread",
            ),
            (
                2,
                ChatListFilter::Unread,
                Some(7),
                vec![ChatId(11)],
                "Unread in Unread",
            ),
        ] {
            if filter == ChatListFilter::Unread && folder.is_some() {
                activate(
                    &mut vcx,
                    match view {
                        FolderTabsView::Top => "right",
                        FolderTabsView::Left => "tab",
                    },
                );
            } else {
                vcx.update(|window, cx| match view {
                    FolderTabsView::Top => window.within("folder-tabs").click(slot, cx),
                    FolderTabsView::Left => window.click(rail_item(slot), cx),
                });
            }
            frames(&mut vcx);
            app.read_with(&vcx, |app, _| {
                assert_eq!(
                    (app.chat_list.view.filter(), app.chat_list.view.folder()),
                    (filter, folder),
                    "{view:?} / {mode:?}"
                );
                let ids: Vec<_> = app
                    .listed_main_chats()
                    .into_iter()
                    .map(|chat| chat.id)
                    .collect();
                assert_eq!(ids, expected, "{view:?}");
            });
            labels_and_selection(&mut vcx, scope, slot);
        }

        // The other direction reaches the named folder by keyboard too.
        activate(
            &mut vcx,
            match view {
                FolderTabsView::Top => "left",
                FolderTabsView::Left => "shift-tab",
            },
        );
        labels_and_selection(&mut vcx, "Unread in Unread", 1);
    }
}

#[gpui_kit::test]
fn rail_folder_click_leaves_search_and_keeps_the_open_draft(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-folder-search-pick");
    let (app, mut vcx) = open(cx, true, FolderTabsView::Left);
    let draft = "Draft stays in this chat";
    vcx.simulate_resize(size(px(1200.), px(800.)));
    app.update_in(&mut vcx, |app, window, cx| {
        app.focus_opened_chat(window, cx)
    });
    frames(&mut vcx);
    let open = app.read_with(&vcx, |app, _| app.open_chat_id());
    assert!(open.is_some());
    vcx.simulate_input(draft);
    vcx.update(|window, cx| window.click("sidebar-search-field", cx));
    frames(&mut vcx);
    vcx.simulate_input("Work");
    frames(&mut vcx);
    assert!(app.read_with(&vcx, |app, cx| {
        app.search_is_open() && app.search_ui.input.read(cx).value().as_ref() == "Work"
    }));
    vcx.update(|window, cx| {
        assert_eq!(window.find(rail_item(1)).label(), Some("Folder: Work"));
        window.click(rail_item(1), cx);
    });
    frames(&mut vcx);
    app.read_with(&vcx, |app, cx| {
        assert!(!app.search_is_open());
        assert_eq!(app.chat_list.view.folder(), Some(7));
        assert_eq!(app.open_chat_id(), open);
        assert_eq!(app.composer.read(cx).value().as_ref(), draft);
    });
    assert!(vcx.update(|window, _| window.find(rail_item(1)).selected() == Some(true)));
}

#[gpui_kit::test]
fn docked_resize_preserves_pointer_offset_and_cancels_on_layout_change(cx: &mut TestAppContext) {
    use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, point};
    use quill::layout_style::LayoutStyle;
    use quill::settings::{DEFAULT_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH};

    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-divider-offset");
    let (app, mut vcx) = open(cx, true, FolderTabsView::Left);
    vcx.simulate_resize(size(px(1250.), px(850.)));
    let modifiers = Modifiers::none();
    let button = MouseButton::Left;
    let width = |vcx: &mut VisualTestContext| app.read_with(vcx, |app, _| app.frame.sidebar_width);
    let grab = |vcx: &mut VisualTestContext| {
        let rect = vcx
            .debug_bounds("sidebar-resize-hit")
            .expect("docked handle");
        point(rect.left() + px(1.), rect.center().y)
    };

    for style in [LayoutStyle::Classic, LayoutStyle::Floating] {
        app.update(&mut vcx, |app, cx| {
            app.frame.sidebar.pin();
            app.frame.sidebar_width = px(300.);
            app.set_appearance(cx, |appearance| appearance.layout = style);
            cx.notify();
        });
        frames(&mut vcx);
        let start = grab(&mut vcx);
        vcx.simulate_mouse_move(start, None, modifiers);
        vcx.simulate_mouse_down(start, button, modifiers);
        for dx in [12., 30.] {
            vcx.simulate_mouse_move(point(start.x + px(dx), start.y), Some(button), modifiers);
            frames(&mut vcx);
        }
        assert_eq!(width(&mut vcx), px(330.), "{style:?}");
        let left = point(px(5.), start.y);
        vcx.simulate_mouse_move(left, Some(button), modifiers);
        frames(&mut vcx);
        assert_eq!(width(&mut vcx), px(MIN_SIDEBAR_WIDTH));
        vcx.simulate_mouse_up(left, button, modifiers);
        frames(&mut vcx);

        let position = grab(&mut vcx);
        vcx.simulate_mouse_move(position, None, modifiers);
        vcx.simulate_event(MouseDownEvent {
            position,
            button,
            modifiers,
            click_count: 2,
            first_mouse: false,
        });
        vcx.simulate_event(MouseUpEvent {
            position,
            button,
            modifiers,
            click_count: 2,
        });
        frames(&mut vcx);
        assert_eq!(width(&mut vcx), px(DEFAULT_SIDEBAR_WIDTH));
    }

    let start = grab(&mut vcx);
    vcx.simulate_mouse_move(start, None, modifiers);
    vcx.simulate_mouse_down(start, button, modifiers);
    vcx.simulate_mouse_move(point(start.x + px(12.), start.y), Some(button), modifiers);
    frames(&mut vcx);
    let before = width(&mut vcx);
    app.update(&mut vcx, |app, cx| {
        app.set_appearance(cx, |appearance| appearance.layout = LayoutStyle::Classic);
    });
    frames(&mut vcx);
    let end = point(start.x + px(90.), start.y);
    vcx.simulate_mouse_move(end, Some(button), modifiers);
    frames(&mut vcx);
    assert_eq!(width(&mut vcx), before);
    vcx.simulate_mouse_up(end, button, modifiers);
}
