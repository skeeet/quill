//! Synthetic workspace for comparing the desktop layouts.

use std::sync::{Arc, atomic::AtomicU64};

use crate::ui::app::QuillApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::{Context, Window};
use quill::diagnostics::{DiagnosticSink, MemorySink};
use quill::folder_icons::{FolderTabsMode, FolderTabsView};
use quill::ids::ChatId;
use quill::telegram::client::copy_and_parse;
use quill::telegram::envelope::{ChatFolderInfo, ChatKind, MUTE_FOREVER};
use serde_json::json;

const GROUP: ChatId = ChatId(11);
const CHANNEL: ChatId = ChatId(12);
const DRAFT: &str = "Draft for the next dispatch shift";

register_demos![
    DemoSpec::chats("ready-design-review", "Dense desktop workspace comparison")
        .setup(QuillApp::demo_design_review),
];

impl QuillApp {
    fn demo_design_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        let seq = AtomicU64::new(session.last_seq);
        let apply = |session: &mut quill::state::Session, data: serde_json::Value| {
            if let Some(update) = copy_and_parse(&data.to_string(), &seq, &sink) {
                session.apply(update);
            }
        };
        if let Some(group) = session.chats.get_mut(&GROUP.0) {
            group.title = "North Pier / Operations and Dispatch".into();
            group.kind = ChatKind::Supergroup {
                supergroup_id: GROUP.0,
                is_channel: false,
            };
        }
        if let Some(channel) = session.chats.get_mut(&CHANNEL.0) {
            channel.title = "Maintenance / Ремонт и обслуживание оборудования".into();
            channel.kind = ChatKind::Supergroup {
                supergroup_id: CHANNEL.0,
                is_channel: true,
            };
            channel.unread_count = 31_000;
            channel.notification_settings =
                std::mem::take(&mut channel.notification_settings).with_mute_for(MUTE_FOREVER);
            channel.folder_positions.insert(77, 100);
        }
        session.chat_list.chat_folders.push(ChatFolderInfo {
            id: 77,
            name: "Unread".into(),
            icon_name: String::new(),
            color_id: -1,
            is_shareable: false,
            has_my_invite_links: false,
        });
        seed_review_rows(session, &apply);
        apply(
            session,
            json!({
                "@type": "updateSupergroup",
                "supergroup": {
                    "id": GROUP.0, "is_channel": false, "member_count": 1284,
                    "status": { "@type": "chatMemberStatusCreator", "is_member": true }
                }
            }),
        );
        for index in 0..12 {
            let id = 2000 + index;
            let text = match index % 4 {
                0 => {
                    "North pier dispatch notes for the next shift, including outstanding requests and access to the loading area."
                }
                1 => {
                    "Расписание работ и встреч на сегодня. Проверьте время передачи смены и оставьте комментарии."
                }
                2 => "مواعيد العمل والملاحظات لفريق المناوبة.",
                _ => "Checklist and contact details are available in the group info.",
            };
            apply(
                session,
                json!({
                    "@type": "updateNewMessage",
                    "message": {
                        "id": id, "chat_id": GROUP.0, "date": 1_790_000_000 + index * 90,
                        "is_outgoing": index % 2 == 1,
                        "content": {"@type": "messageText", "text": {"@type": "formattedText", "text": text, "entities": []}}
                    }
                }),
            );
            if index < 8 {
                apply(
                    session,
                    json!({
                        "@type": "updateMessageIsPinned",
                        "chat_id": GROUP.0, "message_id": id, "is_pinned": true
                    }),
                );
            }
        }
        session.open_chat(GROUP);
        self.set_appearance(cx, |appearance| {
            appearance.folder_tabs_view = FolderTabsView::Left;
            appearance.folder_tabs_mode = FolderTabsMode::TextAndIcons;
        });
        self.set_composer_markup(DRAFT, window, cx);
        cx.notify();
    }
}

fn seed_review_rows(
    session: &mut quill::state::Session,
    apply: &impl Fn(&mut quill::state::Session, serde_json::Value),
) {
    let rows = [
        (
            "Facilities and Access",
            "The side entrance is open again.",
            3,
        ),
        (
            "Мастерская / Заказы и поставки",
            "Курьер приедет после обеда.",
            0,
        ),
        ("Field Notes", "Updated diagrams for Monday.", 7),
        ("ელენე / საღამოს შეხვედრა", "მოგვიანებით შევხვდეთ.", 0),
        ("نادي القراءة", "موعد اللقاء يوم الخميس.", 2),
        ("North Pier Announcements", "Temporary loading-zone map.", 0),
        (
            "Incident Handovers",
            "The morning checklist is complete.",
            0,
        ),
        ("Rae / Weekend rota", "I can cover the first hour.", 0),
        ("Meter Readings", "March totals are available.", 18),
        (
            "Neighborhood Garden",
            "Seeds and tools are on the shelf.",
            0,
        ),
    ];
    let archive = ("Winter Workshop", "Minutes from the final meeting.", 0);
    let rows = rows
        .into_iter()
        .map(|row| ("chatListMain", row))
        .chain([("chatListArchive", archive)]);
    for (index, (list, (title, preview, unread))) in rows.enumerate() {
        let id = 100 + index;
        apply(
            session,
            json!({
                "@type": "updateNewChat",
                "chat": {
                    "id": id, "title": title, "unread_count": unread,
                    "type": {"@type": "chatTypePrivate", "user_id": id}
                }
            }),
        );
        apply(
            session,
            json!({
                "@type": "updateChatLastMessage", "chat_id": id,
                "last_message": {
                    "id": 99, "chat_id": id, "date": 1_789_999_800 - index * 1300,
                    "content": {"@type": "messageText", "text": {"@type": "formattedText", "text": preview, "entities": []}}
                },
                "positions": [{
                    "@type": "chatPosition", "list": {"@type": list},
                    "order": (19 - index).to_string(), "is_pinned": false
                }]
            }),
        );
    }
}
