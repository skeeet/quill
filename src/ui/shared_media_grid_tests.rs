//! The Media tab grid in a real window (needs the `demo-capture` feature for
//! gpui-kit's test support): tiles render, a click opens the viewer over the
//! tab, and a long tab builds only the rows on screen.
use crate::ui::app::QuillApp;
use crate::ui::demos::shared_media::photo_message;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use quill::state::SharedMediaTab;

fn new_app(cx: &mut TestAppContext) -> (Entity<QuillApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(1400.)), move |window, cx| {
        let view = cx.new(|cx| {
            QuillApp::new_with_demo(
                window,
                cx,
                None,
                Some(ScreenshotDemo::named("ready-shared-media")),
            )
        });
        let shell = cx.new(|_| QuillShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, vcx)
}

/// Fill the Media tab with `count` photos, newest first (ids `base` + count
/// down to `base` + 1).
fn show_photos(app: &Entity<QuillApp>, vcx: &mut VisualTestContext, base: i64, count: i64) {
    let messages = (0..count)
        .map(|n| photo_message(base + count - n, n / 4, ""))
        .collect();
    app.update_in(vcx, |app, _, cx| {
        app.demo_fill_shared_media(SharedMediaTab::Media, messages, cx);
    });
    vcx.update(|_, cx| cx.set_reduce_motion(true));
    vcx.run_until_parked();
}

#[gpui_kit::test]
fn tiles_render_and_a_click_opens_the_viewer(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    show_photos(&app, vcx, 1000, 4);
    let bounds = vcx
        .debug_bounds("shared-media-tile-1004")
        .expect("the newest tile is on screen");
    assert!(vcx.debug_bounds("shared-media-tile-1001").is_some());
    vcx.simulate_click(bounds.center(), Modifiers::default());
    vcx.run_until_parked();
    let opened = app.read_with(vcx, |app, _| {
        app.viewer.state.current().map(|item| item.message_id.0)
    });
    assert_eq!(opened, Some(1004));
}

#[gpui_kit::test]
fn a_long_tab_builds_only_the_rows_on_screen(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    show_photos(&app, vcx, 1000, 400);
    assert!(vcx.debug_bounds("shared-media-tile-1400").is_some());
    // The oldest tile is hundreds of rows below the fold.
    assert!(vcx.debug_bounds("shared-media-tile-1001").is_none());
}

#[gpui_kit::test]
fn another_page_starts_at_the_top_and_the_same_page_keeps_its_place(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    show_photos(&app, vcx, 1000, 400);
    app.update_in(vcx, |app, _, cx| {
        app.shared_media_grid
            .scroll_down(SharedMediaTab::Media, 1500.);
        cx.notify();
    });
    vcx.run_until_parked();
    let offset = |app: &Entity<QuillApp>, vcx: &mut VisualTestContext| {
        app.read_with(vcx, |app, _| {
            app.shared_media_grid.offset_y(SharedMediaTab::Media)
        })
    };
    assert!(offset(&app, vcx).is_some_and(|y| y < px(0.)), "scrolled");
    // The same page drawn again (a re-render, Load more) stays put.
    app.update_in(vcx, |_, _, cx| cx.notify());
    vcx.run_until_parked();
    assert!(offset(&app, vcx).is_some_and(|y| y < px(0.)), "kept");
    // The same chat's list with other items (its newest deleted, a new one
    // in) is the same list: it keeps its place.
    app.update_in(vcx, |app, _, cx| {
        if let Some(session) = app.demo_session.as_mut()
            && let Some(chat) = session.media.shared_media.chat_id()
        {
            session
                .media
                .shared_media
                .remove_messages(chat, &[quill::ids::MessageId(1400)]);
        }
        cx.notify();
    });
    vcx.run_until_parked();
    assert!(offset(&app, vcx).is_some_and(|y| y < px(0.)), "same list");
    // Another chat's first page starts at the top.
    show_photos(&app, vcx, 5000, 400);
    app.update(vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            let chat = session
                .media
                .shared_media
                .chat_id()
                .map_or(1, |chat| chat.0);
            session.media.shared_media.view =
                quill::state::SharedMediaView::Gallery(quill::ids::ChatId(chat + 1));
        }
        cx.notify();
    });
    vcx.run_until_parked();
    assert_eq!(offset(&app, vcx), Some(px(0.)));
    assert!(vcx.debug_bounds("shared-media-tile-5400").is_some());
}

#[gpui_kit::test]
fn photos_next_page_retry_keeps_tiles_and_scroll(cx: &mut TestAppContext) {
    use quill::ids::MessageId;
    use quill::state::{MediaPurpose, RequestPurpose};

    let (app, mut vcx) = new_app(cx);
    vcx.update(|window, _| window.set_a11y_forced(true));
    let tab = SharedMediaTab::Photos;
    let purpose = RequestPurpose::Media(MediaPurpose::GetSharedMediaMore { tab });
    let refused = app.update(&mut vcx, |app, cx| {
        let messages = (0..50)
            .map(|n| photo_message(1050 - n, n / 4, ""))
            .collect();
        app.demo_session
            .as_mut()
            .expect("fixture")
            .media
            .shared_media
            .media_split = true;
        app.demo_fill_shared_media(tab, messages, cx);
        let session = app.demo_session.as_mut().expect("fixture");
        let gallery = &mut session.media.shared_media;
        let chat = gallery.chat_id().expect("gallery chat");
        let items = gallery.tab_at(tab).expect("loaded photos").items.clone();
        let first = quill::ids::RequestId(9000);
        gallery.begin_fetch(tab, first);
        gallery.accept(chat, tab, first, items, 51, MessageId(1000));
        let request = session.request(purpose, Some(chat));
        assert!(session.media.shared_media.begin_fetch_more(tab, request));
        request
    });
    let render = |vcx: &mut VisualTestContext| {
        vcx.run_until_parked();
        vcx.update(|window, cx| window.render_frame(cx));
    };
    render(&mut vcx);
    app.update(&mut vcx, |app, cx| {
        app.shared_media_grid.scroll_down(tab, 6000.);
        cx.notify();
    });
    render(&mut vcx);
    let offset = |vcx: &mut VisualTestContext| {
        app.read_with(vcx, |app, _| app.shared_media_grid.offset_y(tab))
    };
    let before = offset(&mut vcx);
    let tile = vcx
        .debug_bounds("shared-media-tile-1001")
        .expect("oldest loaded tile");
    assert!(before.is_some_and(|y| y < px(0.)));
    assert!(
        vcx.debug_bounds("shared-media-older-page-loading")
            .is_some()
    );
    app.update(&mut vcx, |app, cx| {
        let session = app.demo_session.as_mut().expect("fixture");
        session.requests.take(refused);
        let gallery = &mut session.media.shared_media;
        gallery.fail_more(
            gallery.chat_id().expect("gallery chat"),
            tab,
            refused,
            "Could not load more photos.".into(),
        );
        cx.notify();
    });
    render(&mut vcx);
    assert_eq!(offset(&mut vcx), before);
    assert_eq!(vcx.debug_bounds("shared-media-tile-1001"), Some(tile));
    vcx.update(|window, cx| window.click(("shared-media-retry-more", tab.index() as u64), cx));
    render(&mut vcx);
    app.read_with(&vcx, |app, _| {
        let session = app.session().expect("fixture");
        let request = session
            .requests
            .id_for_purpose(purpose)
            .expect("fresh older page request");
        assert_ne!(request, refused);
        let state = session.media.shared_media.tab_at(tab).expect("Photos");
        assert_eq!(state.next_from, MessageId(1000));
        assert_eq!(state.items.len(), 50);
        assert!(state.loading_more());
    });
    assert_eq!(offset(&mut vcx), before);
    assert_eq!(vcx.debug_bounds("shared-media-tile-1001"), Some(tile));
}

#[gpui_kit::test]
fn photos_fit_the_resolved_panel_and_keep_the_visible_anchor(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-gallery-width-reflow");
    let (app, mut vcx) = new_app(cx);
    let tab = SharedMediaTab::Media;
    vcx.update(|window, _| window.set_a11y_forced(true));
    app.update(&mut vcx, |app, cx| {
        app.set_appearance(cx, |appearance| {
            appearance.layout = quill::layout_style::LayoutStyle::Classic;
        });
        app.frame.sidebar_width = px(300.);
        cx.notify();
    });
    vcx.simulate_resize(size(px(970.), px(640.)));
    show_photos(&app, &mut vcx, 1000, 240);
    let render = |vcx: &mut VisualTestContext| {
        vcx.run_until_parked();
        for _ in 0..3 {
            vcx.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.render_frame(cx);
            });
        }
    };
    let visible = |vcx: &mut VisualTestContext| {
        let viewport = vcx
            .debug_bounds("shared-media-photo-grid")
            .expect("gallery viewport");
        let rendered: Vec<_> = (1001..=1240)
            .rev()
            .filter_map(|id| {
                let bounds = vcx.update(|window, _| {
                    window
                        .try_find(("shared-media-tile", id as u64))
                        .map(|tile| tile.bounds())
                })?;
                assert!(
                    bounds.left() >= viewport.left() && bounds.right() <= viewport.right(),
                    "{id}: {bounds:?} outside {viewport:?}"
                );
                (bounds.bottom() > viewport.top() && bounds.top() < viewport.bottom()).then_some(id)
            })
            .collect();
        assert!(!rendered.is_empty());
        (viewport.size.width, rendered)
    };
    render(&mut vcx);
    let (narrow, _) = visible(&mut vcx);
    assert!(narrow < px(320.));
    app.update(&mut vcx, |app, cx| {
        app.shared_media_grid.scroll_down(tab, 1200.);
        cx.notify();
    });
    render(&mut vcx);
    let (_, before) = visible(&mut vcx);
    let anchor = before.first().copied().expect("first visible photo");
    assert!(anchor < 1240);
    vcx.simulate_resize(size(px(1240.), px(640.)));
    render(&mut vcx);
    let (wide, after) = visible(&mut vcx);
    assert!(wide > narrow && after.contains(&anchor));
    let anchor = after
        .first()
        .copied()
        .expect("first visible photo after resize");
    vcx.simulate_resize(size(px(500.), px(640.)));
    render(&mut vcx);
    let (full, after) = visible(&mut vcx);
    assert!(full > wide && after.contains(&anchor));
}
