//! The profile action row and More menu through the `ready-profile-*`
//! demos: Mute toggles on click and offers durations on right click, More
//! lists the contact entries and opens the Disable Sharing box, and a
//! group shows its link, location and members online.

use crate::ui::app::QuillApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use quill::ids::ChatId;

/// The contact and group of the `ready-profile-*` demos.
const PROFILE_USER: i64 = 81;
const PROFILE_GROUP: i64 = 82;

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn open_demo(cx: &mut TestAppContext, kind: &'static str) -> (Entity<QuillApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named(kind);
    let handle = cx.open_window(size(px(1200.), px(1400.)), move |window, cx| {
        let view = cx.new(|cx| QuillApp::new_with_demo(window, cx, None, Some(demo)));
        let shell = cx.new(|_| QuillShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    frames(&mut vcx);
    (app, vcx)
}

fn muted(app: &Entity<QuillApp>, vcx: &mut VisualTestContext, chat: i64) -> bool {
    app.read_with(vcx, |app, _| {
        app.session()
            .and_then(|s| s.chats.get(&chat).map(|c| s.effective_muted(c)))
            .unwrap_or(false)
    })
}

fn shown(vcx: &mut VisualTestContext, id: &'static str) -> bool {
    vcx.update(|window, _| window.try_find(id).is_some())
}

fn labelled(vcx: &mut VisualTestContext, label: &str) -> bool {
    vcx.update(|window, _| !window.find_all_by_label(label).is_empty())
}

#[gpui_kit::test]
fn a_contact_gets_message_mute_call_and_more(cx: &mut TestAppContext) {
    let (_app, mut vcx) = open_demo(cx, "ready-profile-user");
    let vcx = &mut vcx;
    for id in [
        "info-panel-message",
        "info-panel-mute",
        "info-panel-call",
        "info-panel-more",
    ] {
        assert!(shown(vcx, id), "{id} missing");
    }
    assert!(
        !shown(vcx, "info-panel-gift"),
        "the third place went to Call"
    );
}

#[gpui_kit::test]
fn mute_toggles_on_click_and_offers_durations_on_right_click(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-profile-user");
    let vcx = &mut vcx;
    assert!(!muted(&app, vcx, PROFILE_USER));
    vcx.update(|window, cx| window.click("info-panel-mute", cx));
    frames(vcx);
    assert!(muted(&app, vcx, PROFILE_USER), "a click mutes forever");
    vcx.update(|window, cx| window.click("info-panel-mute", cx));
    frames(vcx);
    assert!(!muted(&app, vcx, PROFILE_USER), "a second click unmutes");
    vcx.update(|window, cx| window.right_click("info-panel-mute", cx));
    frames(vcx);
    assert!(labelled(vcx, "Mute for 8 hours"));
    assert!(labelled(vcx, "Mute forever"));
    let item = vcx.update(|window, _| window.find_by_label("Mute for 1 hour").bounds());
    vcx.simulate_click(item.center(), gpui_kit::Modifiers::default());
    frames(vcx);
    let mute_for = app.read_with(vcx, |app, _| {
        app.session()
            .and_then(|s| s.chats.get(&PROFILE_USER))
            .map(|c| c.notification_settings.mute_for)
    });
    assert!(
        mute_for.is_some_and(|secs| secs > 0 && secs <= 3600),
        "muted for an hour: {mute_for:?}"
    );
}

#[gpui_kit::test]
fn more_lists_the_contact_entries_and_opens_the_disable_sharing_box(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-profile-user");
    let vcx = &mut vcx;
    vcx.update(|window, cx| window.click("info-panel-more", cx));
    frames(vcx);
    for label in [
        "Edit contact",
        "Disable Sharing",
        "Block user",
        "Delete contact",
    ] {
        assert!(labelled(vcx, label), "{label} missing from More");
    }
    let item = vcx.update(|window, _| window.find_by_label("Disable Sharing").bounds());
    vcx.simulate_click(item.center(), gpui_kit::Modifiers::default());
    frames(vcx);
    let (open, shows) = app.read_with(vcx, |app, _| {
        (
            app.dialogs.disable_sharing,
            app.chat_prefs.disable_sharing_box_shown,
        )
    });
    assert_eq!(open, Some(ChatId(PROFILE_USER)));
    assert!(shows >= 1);
    assert!(shown(vcx, "disable-sharing-confirm"));
    assert!(labelled(vcx, "Unlock with Telegram Premium"));
}

#[gpui_kit::test]
fn a_group_member_gets_mute_leave_and_the_link_rows(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-profile-group");
    let vcx = &mut vcx;
    for id in [
        "info-panel-mute",
        "info-panel-leave",
        "info-panel-more",
        "group-link",
        "group-link-qr",
        "info-business-location",
    ] {
        assert!(shown(vcx, id), "{id} missing");
    }
    assert!(!shown(vcx, "info-panel-join"));
    assert!(labelled(
        vcx,
        "also @quill_de, @berlinquill: t.me/quillberlin"
    ));
    let online = app.read_with(vcx, |app, _| {
        app.session().and_then(|s| {
            s.chats
                .get(&PROFILE_GROUP)
                .and_then(|c| s.group_member_counts(c))
        })
    });
    assert_eq!(online, Some((1284, 37)));
}

#[gpui_kit::test]
fn a_channel_subscriber_gets_discuss_and_gift(cx: &mut TestAppContext) {
    let (_app, mut vcx) = open_demo(cx, "ready-profile-channel");
    let vcx = &mut vcx;
    for id in [
        "info-panel-mute",
        "info-panel-discuss",
        "info-panel-gift",
        "info-panel-more",
    ] {
        assert!(shown(vcx, id), "{id} missing");
    }
    assert!(
        !shown(vcx, "info-panel-leave"),
        "the cap keeps Leave for More"
    );
}

#[gpui_kit::test]
fn the_contact_photo_rows_live_in_the_edit_contact_box(cx: &mut TestAppContext) {
    let (_app, mut vcx) = open_demo(cx, "ready-profile-user");
    let vcx = &mut vcx;
    assert!(!shown(vcx, "contact-photo-set"), "not in the panel");
    assert!(!shown(vcx, "contact-photo-suggest"), "not in the panel");
    vcx.update(|window, cx| window.click("info-panel-edit-contact", cx));
    frames(vcx);
    assert!(shown(vcx, "contact-photo-set"));
    assert!(shown(vcx, "contact-photo-suggest"));
}

#[gpui_kit::test]
fn only_a_channel_keeps_a_leave_row(cx: &mut TestAppContext) {
    let (_app, mut vcx) = open_demo(cx, "ready-profile-group");
    assert!(shown(&mut vcx, "info-panel-leave"));
    assert!(
        !shown(&mut vcx, "g1-leave-chat"),
        "the group leaves from the buttons"
    );
    let (_app, mut vcx) = open_demo(cx, "ready-profile-channel");
    assert!(shown(&mut vcx, "g1-leave-chat"));
}

/// More › Auto-Delete opens the timer box for the profile's chat over the
/// profile, whatever chat the window shows: it does not open the chat
/// first (which a chat window of its own would have taken).
#[gpui_kit::test]
fn auto_delete_opens_for_the_profiles_chat_without_opening_it(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-profile-user");
    let vcx = &mut vcx;
    let shown_chat = app.read_with(vcx, |app, _| app.session().and_then(|s| s.open_chat_id()));
    let target = super::action_row::ProfileTarget {
        kind: quill::profile_actions::ProfilePeerKind::User { is_bot: false },
        chat: Some(ChatId(PROFILE_GROUP)),
        user: None,
    };
    app.update_in(vcx, |app, window, cx| {
        app.run_profile_menu_entry(
            quill::profile_actions::ProfileMenuEntry::AutoDelete,
            target,
            window,
            cx,
        );
    });
    frames(vcx);
    app.read_with(vcx, |app, _| {
        assert_eq!(app.notify.ttl_picker(), Some(ChatId(PROFILE_GROUP)));
        assert_eq!(app.session().and_then(|s| s.open_chat_id()), shown_chat);
    });
}

#[gpui_kit::test]
fn group_info_actions_fit_or_move_to_more(cx: &mut TestAppContext) {
    use quill::diagnostics::{DiagnosticSink, MemorySink};
    use quill::lang::{self, PackValue, Snapshot, keys, tr};
    use std::sync::{Arc, atomic::AtomicU64};

    let _prefs = crate::ui::appearance::own_appearance_prefs("quill-profile-action-fit");
    let (app, mut vcx) = open_demo(cx, "ready-profile-group");
    let set_role = |vcx: &mut VisualTestContext, role: &'static str| {
        app.update(vcx, |app, cx| {
            if let Some(session) = app.demo_session.as_mut() {
                let json = serde_json::json!({
                    "@type": "updateSupergroup",
                    "supergroup": {
                        "id": PROFILE_GROUP, "is_channel": false, "member_count": 1284,
                        "status": { "@type": role, "is_member": true }
                    }
                });
                let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
                let seq = AtomicU64::new(session.last_seq);
                if let Some(owned) =
                    quill::telegram::client::copy_and_parse(&json.to_string(), &seq, &sink)
                {
                    session.apply(owned);
                }
            }
            cx.notify();
        });
        frames(vcx);
    };
    set_role(&mut vcx, "chatMemberStatusCreator");

    lang::isolate_thread();
    for scale in [100, 150] {
        if scale == 150 {
            let mut pack = Snapshot::new("ru-fit", "ru", false);
            pack.layer([(
                "lng_profile_action_short_video_chat",
                &PackValue::Ordinary("Групповой видеозвонок с участниками".into()),
            )]);
            lang::install(Some(pack));
        }
        app.update(&mut vcx, |app, cx| {
            app.set_appearance(cx, |appearance| appearance.interface_scale_pct = scale);
        });
        frames(&mut vcx);
        let video_in_row = shown(&mut vcx, "info-panel-video-chat");
        let manage_in_row = shown(&mut vcx, "info-panel-manage");
        vcx.update(|window, _| {
            for id in [
                "info-panel-mute",
                "info-panel-manage",
                "info-panel-video-chat",
                "info-panel-more",
            ] {
                let Some(action) = window.try_find(id) else {
                    continue;
                };
                let label = window.within(id).find("profile-action-label");
                assert!(label.visible(), "{id} label is clipped at {scale}%");
                assert!(
                    label.bounds().left() >= action.bounds().left()
                        && label.bounds().right() <= action.bounds().right(),
                    "{id} label {:?} exceeds its control {:?} at {scale}%",
                    label.bounds(),
                    action.bounds(),
                );
            }
        });
        vcx.update(|window, cx| window.click("info-panel-more", cx));
        frames(&mut vcx);
        assert!(
            labelled(&mut vcx, "Manage group") != manage_in_row,
            "Manage is reachable once at {scale}%"
        );
        if scale == 150 {
            assert!(!video_in_row, "the long localized label belongs in More");
        }
        if !video_in_row {
            let label = tr(keys::PROFILE_ACTION_SHORT_VIDEO_CHAT);
            assert!(labelled(&mut vcx, label));
            let mut selected = false;
            for _ in 0..12 {
                vcx.simulate_keystrokes("down");
                frames(&mut vcx);
                selected = vcx.update(|window, _| {
                    window
                        .find_all_by_label(label)
                        .iter()
                        .any(|item| item.selected() == Some(true))
                });
                if selected {
                    break;
                }
            }
            assert!(selected, "keyboard reaches the moved action at {scale}%");
        }
        let outside = vcx
            .update(|window, _| gpui_kit::point(px(8.), window.viewport_size().height - px(14.)));
        vcx.simulate_click(outside, gpui_kit::Modifiers::none());
        frames(&mut vcx);
    }

    lang::install(None);
    set_role(&mut vcx, "chatMemberStatusMember");
    assert!(!shown(&mut vcx, "info-panel-manage"));
    vcx.update(|window, cx| window.click("info-panel-more", cx));
    frames(&mut vcx);
    assert!(!labelled(&mut vcx, "Manage group"));
}
