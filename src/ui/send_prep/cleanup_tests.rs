//! A fresh attachment can share the path of a file already being sent.

use super::SendOrigin;
use crate::ui::send_box_tests::{new_app_sized, tray};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{TestAppContext, VisualTestContext};
use quill::composer::{AttachmentKind, ComposerSnapshot};
use quill::ids::RequestId;

fn draw(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

#[gpui_kit::test]
fn send_cleanup_keeps_a_new_attachment_with_the_same_path(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app_sized(cx, 1100.);
    vcx.update(|_, cx| cx.set_reduce_motion(true));
    app.update(&mut vcx, |app, cx| {
        tray(app, &[("demo-thumb.png", AttachmentKind::Photo)]);
        cx.notify();
    });
    draw(&mut vcx);
    vcx.update(|window, cx| window.input("caption", cx));
    draw(&mut vcx);

    let before = app.update(&mut vcx, |app, cx| {
        let session = app.session()?;
        let chat = session.open_chat_id()?;
        let generation = session.view_generation;
        let file = app.pending_attachments().first()?.clone();
        let original_id = file.id;
        let caption = app.composer_markup(cx);
        let snapshot =
            ComposerSnapshot::capture_with_attachment(chat, generation, &caption, Some(file));
        let slot = app.send_slot()?;
        let origin = SendOrigin::new(slot.clone(), chat, caption, &[snapshot]);
        let prep_request = app.composer_sends.prep.begin(slot)?;
        cx.notify();
        Some((original_id, origin, prep_request))
    });
    assert!(before.is_some(), "the original attachment is preparing");
    let Some((original_id, origin, prep_request)) = before else {
        return;
    };
    draw(&mut vcx);

    vcx.update(|window, cx| window.click("send-box-add", cx));
    draw(&mut vcx);
    let fresh_id = app.read_with(&vcx, |app, _| {
        let [original, fresh] = app.pending_attachments() else {
            return None;
        };
        assert_eq!(original.path, fresh.path);
        assert_eq!(original.id, original_id);
        assert_ne!(fresh.id, original_id);
        Some(fresh.id)
    });
    assert!(
        fresh_id.is_some(),
        "Add attaches the demo’s copy as a separate entry"
    );

    app.update_in(&mut vcx, |app, window, cx| {
        assert_eq!(
            app.composer_sends.prep.finish(prep_request).as_ref(),
            Some(&origin.slot)
        );
        app.clear_after_send(&origin, &[RequestId(41)], Some(window), "", cx);
        cx.notify();
    });
    draw(&mut vcx);

    assert_eq!(
        app.read_with(&vcx, |app, _| {
            app.pending_attachments()
                .iter()
                .map(|file| file.id)
                .collect::<Vec<_>>()
        }),
        fresh_id.into_iter().collect::<Vec<_>>(),
        "only the newly attached copy remains"
    );
    assert!(vcx.debug_bounds("send-box-previews").is_some());
}
