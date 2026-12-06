//! An opened chat lands with the "Unread messages" bar at the top of the
//! view, or at the bottom without a bar when the unread run fits on the
//! last screen, through the real app, scroller and paint.

use crate::ui::app::QuillApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use quill::diagnostics::{DiagnosticSink, MemorySink};
use quill::ids::ChatId;
use quill::layout_style::LayoutStyle;
use quill::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

const A: ChatId = ChatId(11);
const B: ChatId = ChatId(12);

fn frames(vcx: &mut VisualTestContext) {
    for _ in 0..4 {
        vcx.run_until_parked();
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

/// The ready-chats demo with incoming messages 1000..`last` in chat A, read
/// up to `read`.
fn open(cx: &mut TestAppContext, last: i64, read: i64) -> (Entity<QuillApp>, VisualTestContext) {
    open_in(cx, last, read, LayoutStyle::Classic)
}

/// As `open`, with the window's layout `layout`.
fn open_in(
    cx: &mut TestAppContext,
    last: i64,
    read: i64,
    layout: LayoutStyle,
) -> (Entity<QuillApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named("ready-chats");
    let handle = cx.open_window(size(px(1100.), px(700.)), move |window, cx| {
        let view = cx.new(|cx| QuillApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QuillShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QuillApp> = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    if layout != LayoutStyle::Classic {
        app.update(&mut vcx, |app, cx| {
            app.set_appearance(cx, |a| a.layout = layout)
        });
    }
    app.update(&mut vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
            let seq = AtomicU64::new(session.last_seq);
            for id in 1_000..last {
                let json = format!(
                    r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":11,"is_outgoing":false,"date":{},"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"Message {id} with enough words to make a row","entities":[]}}}}}}}}"#,
                    1_790_000_000 + id * 60
                );
                if let Some(owned) = copy_and_parse(&json, &seq, &sink) {
                    session.apply(owned);
                }
            }
            let newest = last - 1;
            let json = format!(
                r#"{{"@type":"updateChatLastMessage","chat_id":11,"last_message":{{"id":{newest},"chat_id":11,"is_outgoing":false,"date":{},"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"Message {newest}","entities":[]}}}}}},"positions":[]}}"#,
                1_790_000_000 + newest * 60
            );
            if let Some(owned) = copy_and_parse(&json, &seq, &sink) {
                session.apply(owned);
            }
            let json = format!(
                r#"{{"@type":"updateChatReadInbox","chat_id":11,"last_read_inbox_message_id":{read},"unread_count":{}}}"#,
                last - 1 - read
            );
            if let Some(owned) = copy_and_parse(&json, &seq, &sink) {
                session.apply(owned);
            }
        }
        cx.notify();
    });
    frames(&mut vcx);
    // Open chat A afresh, so it anchors with these messages.
    for chat in [B, A] {
        app.update_in(&mut vcx, |app, window, cx| {
            app.select_listed_chat(chat, window, cx)
        });
        frames(&mut vcx);
    }
    (app, vcx)
}

fn bar_anchor(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> Option<i64> {
    app.update(vcx, |app, _| {
        app.demo_session
            .as_ref()
            .and_then(|s| s.histories.get(&A.0))
            .and_then(|h| h.unread_anchor())
            .map(|id| id.0)
    })
}

#[gpui_kit::test]
fn a_long_unread_run_opens_with_the_bar_at_the_top(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, 1_080, 1_040);
    let vcx = &mut vcx;
    assert_eq!(bar_anchor(&app, vcx), Some(1_040));
    let bar_top = vcx.debug_bounds("unread-bar").expect("bar painted").top();
    let viewport = app.update(vcx, |app, _| {
        app.history.viewport.get().map(|view| view.readable)
    });
    let viewport = viewport.expect("history painted");
    assert!(
        (bar_top - viewport.top()).abs() < px(0.5),
        "bar at {bar_top:?}, view at {:?}",
        viewport.top()
    );
    assert_eq!(app.update(vcx, |app, _| app.history.aim.landing()), None);
}

#[gpui_kit::test]
fn an_unread_run_that_fits_opens_at_the_bottom_without_a_bar(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, 1_060, 1_057);
    let vcx = &mut vcx;
    assert_eq!(bar_anchor(&app, vcx), None);
    let (divider, following, held) = app.update(vcx, |app, cx| {
        (
            app.history.rows.iter().any(|row| row.unread_divider()),
            app.history.scroller.read(cx).is_following_tail(),
            app.demo_session
                .as_ref()
                .and_then(|s| s.histories.get(&A.0))
                .is_some_and(|h| h.opened_with_unread()),
        )
    });
    assert!(!divider);
    assert!(following);
    assert!(held, "reads are still held back until the rows are seen");
}

fn apply(app: &Entity<QuillApp>, vcx: &mut VisualTestContext, json: &str) {
    app.update(vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
            let seq = AtomicU64::new(session.last_seq);
            if let Some(owned) = copy_and_parse(json, &seq, &sink) {
                session.apply(owned);
            }
        }
        cx.notify();
    });
    frames(vcx);
}

fn select(app: &Entity<QuillApp>, vcx: &mut VisualTestContext, chat: ChatId) {
    app.update_in(vcx, |app, window, cx| {
        app.select_listed_chat(chat, window, cx)
    });
    frames(vcx);
}

fn following(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> bool {
    app.update(vcx, |app, cx| {
        app.history.scroller.read(cx).is_following_tail()
    })
}

/// A chat left where it opened, at its bar, opens at the bottom once
/// everything in it is read: never back at the old bar.
#[gpui_kit::test]
fn a_chat_left_at_its_bar_reopens_at_the_bottom_once_read(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, 1_080, 1_040);
    let vcx = &mut vcx;
    assert!(
        !following(&app, vcx),
        "opened at the bar, away from the tail"
    );
    select(&app, vcx, B);
    apply(
        &app,
        vcx,
        r#"{"@type":"updateChatReadInbox","chat_id":11,"last_read_inbox_message_id":1079,"unread_count":0}"#,
    );
    select(&app, vcx, A);
    assert_eq!(bar_anchor(&app, vcx), None);
    assert!(
        following(&app, vcx),
        "nothing unread: the chat opens at the bottom"
    );
}

/// Going to the same message twice lands on it again, with the view
/// scrolled away in between: jumps are told apart by their serial, not by
/// the message.
#[gpui_kit::test]
fn the_same_jump_twice_lands_both_times(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, 1_080, 1_079);
    let vcx = &mut vcx;
    let jump = |app: &Entity<QuillApp>, vcx: &mut VisualTestContext| {
        app.update(vcx, |app, cx| {
            app.jump_to_pinned_message(quill::ids::MessageId(1_010), cx)
        });
        frames(vcx);
        frames(vcx);
    };
    assert!(following(&app, vcx), "opened at the bottom");
    jump(&app, vcx);
    assert!(!following(&app, vcx), "landed on the message");
    app.update_in(vcx, |app, window, cx| {
        app.scroll_history_by_key(crate::ui::shortcut_pack::HistoryKey::Bottom, window, cx);
    });
    frames(vcx);
    frames(vcx);
    assert!(following(&app, vcx), "back at the bottom");
    jump(&app, vcx);
    assert!(!following(&app, vcx), "the second jump lands too");
}

/// New messages after a chat was left at its old bar: it reopens with the
/// new bar at the top.
#[gpui_kit::test]
fn a_chat_left_at_its_bar_reopens_at_the_new_bar(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, 1_080, 1_040);
    let vcx = &mut vcx;
    select(&app, vcx, B);
    apply(
        &app,
        vcx,
        r#"{"@type":"updateChatReadInbox","chat_id":11,"last_read_inbox_message_id":1050,"unread_count":29}"#,
    );
    select(&app, vcx, A);
    assert_eq!(bar_anchor(&app, vcx), Some(1_050));
    let bar_top = vcx.debug_bounds("unread-bar").expect("bar painted").top();
    let viewport = app.update(vcx, |app, _| {
        app.history.viewport.get().map(|view| view.readable)
    });
    let viewport = viewport.expect("history painted");
    assert!(
        (bar_top - viewport.top()).abs() < px(0.5),
        "bar at {bar_top:?}, view at {:?}",
        viewport.top()
    );
}

/// The history's viewport, whole and readable.
fn viewport(
    app: &Entity<QuillApp>,
    vcx: &mut VisualTestContext,
) -> crate::ui::conversation::HistoryViewport {
    app.update(vcx, |app, _| app.history.viewport.get())
        .expect("history painted")
}

/// With the header floating over the rows, the bar lands under it, at the
/// top of what a reader sees.
#[gpui_kit::test]
fn a_floating_header_lands_the_bar_under_it(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-landing-floating-bar");
    let (app, mut vcx) = open_in(cx, 1_080, 1_040, LayoutStyle::Floating);
    let vcx = &mut vcx;
    let view = viewport(&app, vcx);
    let header = vcx.debug_bounds("conversation-top").expect("header");
    assert!(
        view.readable.top() >= header.bottom(),
        "the readable view starts under the header"
    );
    assert_eq!(
        view.readable.top() - view.full.top(),
        px(16.) + header.size.height + px(8.)
    );
    let bar_top = vcx.debug_bounds("unread-bar").expect("bar painted").top();
    assert!(
        (bar_top - view.readable.top()).abs() < px(0.5),
        "bar at {bar_top:?}, view at {:?}",
        view.readable.top()
    );
}

/// A row brought to the view's top (paging, the keyboard) starts under
/// the header, not behind it.
#[gpui_kit::test]
fn a_row_scrolled_to_the_top_clears_the_floating_header(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-landing-floating-row");
    let (app, mut vcx) = open_in(cx, 1_080, 1_040, LayoutStyle::Floating);
    let vcx = &mut vcx;
    let ix = app.update(vcx, |app, _| app.history.rows.len() / 2);
    app.update(vcx, |app, cx| app.scroll_row_to_view_top(ix, cx));
    frames(vcx);
    let view = viewport(&app, vcx);
    let row = app
        .update(vcx, |app, _| {
            app.history
                .hit_rows
                .borrow()
                .iter()
                .find(|(at, _)| *at == ix)
                .map(|(_, bounds)| *bounds)
        })
        .expect("row painted");
    assert!(
        (row.top() - view.readable.top()).abs() < px(0.5),
        "row at {:?}, view at {:?}",
        row.top(),
        view.readable.top()
    );
}

/// A message seen only through the composer pill is not read yet.
#[gpui_kit::test]
fn rows_under_the_composer_pill_are_not_seen(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-landing-floating-seen");
    let (app, mut vcx) = open_in(cx, 1_080, 1_040, LayoutStyle::Floating);
    let vcx = &mut vcx;
    let view = viewport(&app, vcx);
    let (under, seen) = app.update(vcx, |app, _| {
        let under: Vec<i64> = app
            .history
            .hit_rows
            .borrow()
            .iter()
            .filter(|(_, row)| {
                row.top() >= view.readable.bottom() && row.bottom() <= view.full.bottom()
            })
            .filter_map(|(ix, _)| app.history.rows.get(*ix)?.first_id())
            .map(|id| id.0)
            .collect();
        let seen: Vec<i64> = app
            .history
            .seen
            .borrow()
            .as_ref()
            .map(|(_, ids)| ids.iter().map(|id| id.0).collect())
            .unwrap_or_default();
        (under, seen)
    });
    assert!(!under.is_empty(), "rows are drawn under the composer pill");
    assert!(!seen.is_empty(), "the rows above are seen");
    for id in under {
        assert!(!seen.contains(&id), "{id} is under the pill yet seen");
    }
}

#[gpui_kit::test]
fn pinned_banner_stays_one_line_and_jumps_clear_of_header(cx: &mut TestAppContext) {
    use quill::density::Density;
    use quill::ids::MessageId;

    const TARGET: MessageId = MessageId(1_010);
    const PREVIEW: &str = "Dispatch / Расписание ремонтных работ и координация смены — مواعيد العمل والملاحظات — message with a long second thought";
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-compact-pin");
    for (layout, density, scale, height) in [
        (LayoutStyle::Classic, Density::Standard, 100, 36.),
        (LayoutStyle::Classic, Density::Compact, 100, 32.),
        (LayoutStyle::Floating, Density::Standard, 100, 36.),
        (LayoutStyle::Floating, Density::Compact, 150, 32.),
    ] {
        let (app, mut vcx) = open_in(cx, 1_080, 1_079, layout);
        app.update(&mut vcx, |app, cx| {
            app.set_appearance(cx, |a| {
                a.density = density;
                a.interface_scale_pct = scale;
            });
            app.history.scroller.update(cx, |scroller, cx| {
                scroller.scroll_to_item(30, cx);
            });
        });
        frames(&mut vcx);
        let anchor = |vcx: &VisualTestContext| {
            app.read_with(vcx, |app, cx| {
                let (ix, _) = app.history.scroller.read(cx).top_anchor()?;
                app.history.rows.get(ix)?.first_id()
            })
        };
        let before = anchor(&vcx);
        assert!(before.is_some());
        let update = serde_json::json!({
            "@type": "updateMessageContent",
            "chat_id": A.0,
            "message_id": TARGET.0,
            "new_content": {
                "@type": "messageText",
                "text": { "@type": "formattedText", "text": PREVIEW, "entities": [] }
            }
        });
        apply(&app, &mut vcx, &update.to_string());
        let pin = |vcx: &mut VisualTestContext, id: i64| {
            let update = serde_json::json!({
                "@type": "updateMessageIsPinned",
                "chat_id": A.0,
                "message_id": id,
                "is_pinned": true
            });
            apply(&app, vcx, &update.to_string());
        };
        pin(&mut vcx, TARGET.0);
        assert_eq!(anchor(&vcx), before, "{layout:?} {density:?} at {scale}%");
        let check_banner = |vcx: &mut VisualTestContext, trailing| {
            vcx.update(|window, _| {
                let bar = window.find("pinned-message-bar").bounds();
                let preview = window.find("pinned-message-preview");
                let jump = window.find("pinned-message-jump");
                let button = window.find(trailing);
                assert_eq!(
                    bar.size.height,
                    px(height),
                    "{layout:?} {density:?} at {scale}%"
                );
                assert!(preview.visible() && jump.visible() && button.visible());
                assert!(preview.bounds().size.height <= px(24.));
                assert!(preview.bounds().right() <= button.bounds().left());
                assert!(
                    jump.label().is_some_and(|label| label.contains(PREVIEW))
                        || jump
                            .description()
                            .is_some_and(|label| label.contains(PREVIEW))
                );
            });
        };
        check_banner(&mut vcx, "pinned-bar-close");

        for id in 1_003..TARGET.0 {
            pin(&mut vcx, id);
        }
        assert_eq!(anchor(&vcx), before);
        check_banner(&mut vcx, "pinned-bar-list");
        vcx.update(|window, cx| window.click("pinned-bar-list", cx));
        frames(&mut vcx);
        assert!(app.read_with(&vcx, |app, _| app.pinned_list_open_for(A)));
        vcx.update(|window, cx| window.click("pinned-bar-list", cx));
        frames(&mut vcx);
        vcx.update(|window, cx| window.click("pinned-message-jump", cx));
        frames(&mut vcx);
        app.read_with(&vcx, |app, _| {
            let view = app.history.viewport.get();
            let target = app.history.painted_row_center(TARGET);
            assert!(
                view.is_some_and(|view| {
                    target.y >= view.readable.top() && target.y < view.readable.bottom()
                }),
                "{layout:?} {density:?} at {scale}%: target {target:?}, viewport {view:?}"
            );
        });
    }
}

#[gpui_kit::test]
fn classic_chat_fills_the_available_pane_without_losing_anchor(cx: &mut TestAppContext) {
    use quill::density::Density;
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-classic-full-pane");
    for density in [Density::Standard, Density::Compact] {
        let (app, mut vcx) = open(cx, 1_080, 1_079);
        app.update_in(&mut vcx, |app, window, cx| {
            app.set_appearance(cx, |appearance| {
                appearance.layout = LayoutStyle::Classic;
                appearance.density = density;
                appearance.adaptive_for_wide = false;
            });
            app.frame.sidebar.pin();
            app.composer.update(cx, |input, cx| input.focus(window, cx));
        });
        frames(&mut vcx);
        vcx.simulate_input("draft across width changes");
        app.update(&mut vcx, |app, cx| {
            app.history.scroller.update(cx, |scroller, cx| {
                scroller.scroll_to_item(25, cx);
            });
        });
        frames(&mut vcx);
        let anchor = |vcx: &VisualTestContext| {
            app.read_with(vcx, |app, cx| {
                let (index, _) = app.history.scroller.read(cx).top_anchor()?;
                app.history.rows.get(index)?.first_id()
            })
        };
        let original = anchor(&vcx);
        assert!(original.is_some());

        for (width, inspector, sidebar_hidden) in [
            (970., false, false),
            (1620., false, false),
            (1620., false, true),
            (1620., false, false),
            (1620., true, false),
            (970., false, false),
        ] {
            vcx.simulate_resize(size(px(width), px(700.)));
            frames(&mut vcx);
            if app.read_with(&vcx, |app, _| app.frame.sidebar.hidden()) != sidebar_hidden {
                vcx.update(|window, cx| window.click("sidebar-toggle", cx));
                app.update(&mut vcx, |app, _| {
                    app.frame.sidebar.advance(
                        crate::ui::sidebar_reveal::SLIDE_DURATION
                            + std::time::Duration::from_millis(60),
                    );
                });
                frames(&mut vcx);
            }
            assert_eq!(
                app.read_with(&vcx, |app, _| app.frame.sidebar.hidden()),
                sidebar_hidden
            );
            let open = app.read_with(&vcx, |app, _| app.info_panel_open());
            if open != inspector {
                vcx.update(|window, cx| window.click("chat-info-toggle", cx));
                frames(&mut vcx);
            }
            let view = viewport(&app, &mut vcx);
            assert_eq!(
                view.readable, view.full,
                "{density:?}, width {width}, inspector {inspector}, sidebar hidden {sidebar_hidden}"
            );
            let composer = vcx.update(|window, _| window.find("composer-input-row").bounds());
            assert!((composer.left() - view.readable.left() - px(12.)).abs() <= px(1.));
            assert!((composer.right() - view.readable.right() + px(12.)).abs() <= px(1.));
            assert_eq!(anchor(&vcx), original);
            assert_eq!(
                app.read_with(&vcx, |app, cx| app.composer.read(cx).value()),
                "draft across width changes"
            );
        }
    }
}

#[gpui_kit::test]
fn classic_chat_uses_the_full_pane_and_keeps_the_adaptive_breakpoint(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-classic-adaptive-column");
    let (app, mut vcx) = open(cx, 1_080, 1_079);
    app.update(&mut vcx, |app, cx| {
        app.set_appearance(cx, |appearance| {
            appearance.layout = LayoutStyle::Classic;
            appearance.adaptive_for_wide = true;
        });
    });
    frames(&mut vcx);
    let current = viewport(&app, &mut vcx);
    let list = px(1100.) - current.full.size.width;
    for (pane, adaptive) in [(879., false), (880., true), (1140., true)] {
        vcx.simulate_resize(size(list + px(pane), px(700.)));
        frames(&mut vcx);
        assert_eq!(app.read_with(&vcx, |app, _| app.chat_wide()), adaptive);
        let view = viewport(&app, &mut vcx);
        assert!((view.full.size.width - px(pane)).abs() <= px(0.5));
        assert_eq!(view.readable, view.full);
    }

    app.update(&mut vcx, |app, cx| {
        app.set_appearance(cx, |appearance| appearance.layout = LayoutStyle::Floating);
    });
    frames(&mut vcx);
    let view = viewport(&app, &mut vcx);
    assert!((view.readable.size.width - px(696.)).abs() <= px(1.));
    assert!(!app.read_with(&vcx, |app, _| app.chat_wide()));
}
