use super::*;
use crate::ui::appearance::own_appearance_prefs;
use crate::ui::sidebar_reveal::SLIDE_DURATION;
use gpui_kit::{Bounds, MouseButton, Pixels};
use quill::density::Density;
use quill::folder_icons::FolderTabsView;

#[derive(Debug, PartialEq)]
struct SearchGeometry {
    field: Bounds<Pixels>,
    text_line: Bounds<Pixels>,
    tabs: [Bounds<Pixels>; 3],
}

fn geometry(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> SearchGeometry {
    vcx.update(|window, cx| SearchGeometry {
        field: window.find("sidebar-search-field").bounds(),
        text_line: app
            .read(cx)
            .search_ui
            .input
            .read(cx)
            .row_bounds(0)
            .expect("the search text line is laid out"),
        tabs: [0usize, 1, 2].map(|index| window.within("list-tabs").find(index).bounds()),
    })
}

fn click_at(vcx: &mut VisualTestContext, bounds: Bounds<Pixels>) {
    let position = bounds.center();
    let modifiers = Default::default();
    vcx.simulate_mouse_move(position, None, modifiers);
    vcx.simulate_mouse_down(position, MouseButton::Left, modifiers);
    vcx.simulate_mouse_up(position, MouseButton::Left, modifiers);
    frames(vcx);
}

#[gpui_kit::test]
fn sidebar_search_stays_anchored_through_pointer_activation_and_dismissal(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("quill-sidebar-search-geometry");
    for (layout, density, folder_tabs, width) in [
        (
            LayoutStyle::Classic,
            Density::Standard,
            FolderTabsView::Left,
            1100.,
        ),
        (
            LayoutStyle::Classic,
            Density::Compact,
            FolderTabsView::Top,
            1100.,
        ),
        (
            LayoutStyle::Floating,
            Density::Standard,
            FolderTabsView::Top,
            1100.,
        ),
        (
            LayoutStyle::Floating,
            Density::Compact,
            FolderTabsView::Top,
            1100.,
        ),
        (
            LayoutStyle::Floating,
            Density::Standard,
            FolderTabsView::Top,
            800.,
        ),
        (
            LayoutStyle::Floating,
            Density::Compact,
            FolderTabsView::Top,
            800.,
        ),
    ] {
        let (app, mut vcx) = open_at(cx, width, 700., Some(layout));
        app.update(&mut vcx, |app, cx| {
            app.set_appearance(cx, |appearance| {
                appearance.density = density;
                appearance.folder_tabs_view = folder_tabs;
            });
            let session = app.demo_session.as_mut().expect("ready chat fixture");
            session.my_user_id = Some(777);
            session.chats.get_mut(&12).expect("result chat").title = "Canal Workshop".into();
            app.notify_sidebar(cx);
        });
        frames(&mut vcx);
        let drawer = layout == LayoutStyle::Floating && width == 800.;
        if drawer {
            click(&mut vcx, "sidebar-toggle");
            app.update(&mut vcx, |app, _| app.frame.sidebar.advance(SLIDE_DURATION));
            frames(&mut vcx);
        }
        let case = (layout, density, folder_tabs, width);
        let idle = geometry(&app, &mut vcx);
        let plus = vcx.update(|window, _| {
            assert_eq!(window.try_find("sidebar-drawer-close").is_some(), drawer);
            window.find("add-story-search").bounds()
        });
        click_at(&mut vcx, idle.field);
        assert!(
            app.read_with(&vcx, |app, _| app.search_is_open()),
            "{case:?}"
        );
        assert_eq!(geometry(&app, &mut vcx), idle, "{case:?}");
        vcx.update(|window, cx| {
            let input = app.read(cx).search_ui.input.read(cx);
            assert!(input.focus_handle(cx).is_focused(window), "{case:?}");
            assert!(
                window.try_find("sidebar-drawer-close").is_none(),
                "{case:?}"
            );
            let close = window.find("search-clear");
            assert_eq!(close.bounds(), plus, "{case:?}");
            let filter = window.find("search-categories");
            assert!(
                filter.visible() && filter.bounds().top() >= idle.field.bottom(),
                "{case:?}"
            );
        });

        vcx.update(|window, cx| window.input("Canal Workshop", cx));
        frames(&mut vcx);
        assert_eq!(geometry(&app, &mut vcx), idle, "{case:?}");
        vcx.update(|window, _| {
            let filter = window.find("search-categories");
            let result = window.find(("search-chat", 12u64));
            assert!(
                result.visible() && result.bounds().top() >= filter.bounds().bottom(),
                "{case:?}"
            );
        });

        click_at(&mut vcx, plus);
        assert!(
            !app.read_with(&vcx, |app, _| app.search_is_open()),
            "{case:?}"
        );
        assert_eq!(geometry(&app, &mut vcx), idle, "{case:?}");
        vcx.update(|window, cx| {
            assert_eq!(window.find("add-story-search").bounds(), plus, "{case:?}");
            assert!(window.try_find("search-categories").is_none(), "{case:?}");
            assert!(
                app.read(cx).focus_sidebar.contains_focused(window, cx),
                "{case:?}"
            );
        });
    }
}

#[gpui_kit::test]
fn sidebar_search_stays_anchored_with_story_stack_or_empty_action_slot(cx: &mut TestAppContext) {
    use quill::telegram::envelope::{ChatActiveStoriesView, StoryInfoView, StoryListView};

    let _prefs = own_appearance_prefs("quill-sidebar-search-optional-companion");
    for with_stories in [false, true] {
        let (app, mut vcx) = open_at(cx, 1100., 700., Some(LayoutStyle::Classic));
        app.update(&mut vcx, |app, cx| {
            app.set_appearance(cx, |appearance| appearance.density = Density::Compact);
            app.chat_prefs.add_story_button_hidden = true;
            let session = app.demo_session.as_mut().expect("ready chat fixture");
            session.my_user_id = Some(777);
            if with_stories {
                for chat_id in [11, 12] {
                    session.stories.tray.insert(
                        chat_id,
                        ChatActiveStoriesView {
                            chat_id,
                            list: Some(StoryListView::Main),
                            order: chat_id,
                            max_read_story_id: 0,
                            stories: vec![StoryInfoView {
                                story_id: 1,
                                date: 0,
                                is_for_close_friends: false,
                                is_live: false,
                            }],
                        },
                    );
                }
                session.revision = session.revision.wrapping_add(1);
            }
            app.notify_sidebar(cx);
        });
        frames(&mut vcx);
        let idle = geometry(&app, &mut vcx);
        assert_eq!(
            app.read_with(&vcx, |app, _| app.story_strip_available()),
            with_stories
        );
        vcx.update(|window, _| {
            assert!(window.try_find("add-story-search").is_none());
            assert_eq!(window.try_find("story-compact").is_some(), with_stories);
        });
        click_at(&mut vcx, idle.field);
        assert!(app.read_with(&vcx, |app, _| app.search_is_open()));
        assert_eq!(geometry(&app, &mut vcx), idle, "stories: {with_stories}");
        escape(&mut vcx);
        assert!(!app.read_with(&vcx, |app, _| app.search_is_open()));
        assert_eq!(geometry(&app, &mut vcx), idle, "stories: {with_stories}");
    }
}
