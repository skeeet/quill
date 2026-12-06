//! The `Telegram.WebView` JavaScript bridge for the untrusted `bot` web view.
//!
//! Because mini apps now load as top-level documents inside a dedicated
//! `bot` web view (rather than an `<iframe>` inside the shell), this module
//! supplies:
//! - [`init_script`]: the document-start `window.TelegramWebviewProxy` hook
//!   that `telegram-web-app.js` uses when not inside an iframe;
//! - [`parse_bot_ipc`]: strict parsing of untrusted `bot` IPC messages
//!   (accepting only `{ t: "webapp", event, data }`, never shell/layout
//!   messages);
//! - [`receive_event_script`]: safe JS delivery into
//!   `window.Telegram.WebView.receiveEvent(eventType, eventData)`;
//! - [`theme_params_json`], [`viewport_json`], and [`safe_area_json`]:
//!   local replies to theme, viewport, and safe-area requests.

use quill_webview_protocol::{
    HelperEvent, MAX_IPC_MESSAGE_BYTES, MAX_WEB_APP_EVENT_BYTES, ThemeColors,
};
use serde::Deserialize;
use serde_json::{Map, Value};

/// Maximum length in bytes of a mini-app event name from `bot` IPC.
const MAX_EVENT_NAME_BYTES: usize = 128;
/// Maximum queued incoming `receiveEvent` payloads before an async SDK binds.
const MAX_PENDING_RECEIVE_EVENTS: usize = 64;

/// 128-bit per-instance random hex token gating `bot` main-frame IPC.
///
/// WebKit registers `window.webkit.messageHandlers.ipc` on subframes as well
/// as the main frame, so `bot_bridge` authenticates every message against this
/// token (injected exclusively into the main frame by `init_script`).
pub fn new_ipc_token() -> String {
    use std::fmt::Write as _;

    let mut bytes = [0u8; 16];
    let _ = getrandom::fill(&mut bytes);
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

const INIT_SCRIPT_TEMPLATE: &str = r#"(function () {
  'use strict';
  try {
    if (window !== window.top) {
      return;
    }
  } catch (e) {
    return;
  }
  var TOKEN = __QUILL_TOKEN__;
  var stringify = JSON.stringify;
  var toStr = String;
  var rawIpc = window.ipc && typeof window.ipc.postMessage === 'function'
    ? window.ipc.postMessage.bind(window.ipc)
    : null;
  var pendingEvents = [];
  var maxPending = __QUILL_MAX_PENDING__;

  function deliverDirect(eventType, eventData) {
    try {
      var tg = window.Telegram;
      if (tg && tg.WebView && typeof tg.WebView.receiveEvent === 'function') {
        tg.WebView.receiveEvent(eventType, eventData);
        return true;
      }
      var gp = window.TelegramGameProxy;
      if (gp && typeof gp.receiveEvent === 'function') {
        gp.receiveEvent(eventType, eventData);
        return true;
      }
      if (typeof window.TelegramGameProxy_receiveEvent === 'function') {
        window.TelegramGameProxy_receiveEvent(eventType, eventData);
        return true;
      }
    } catch (e) {
    }
    return false;
  }

  function flushPending() {
    if (!pendingEvents.length) {
      return;
    }
    var remaining = [];
    for (var i = 0; i < pendingEvents.length; i += 1) {
      var item = pendingEvents[i];
      if (!deliverDirect(item[0], item[1])) {
        remaining.push(item);
      }
    }
    pendingEvents = remaining;
  }

  function receiveEvent(eventType, eventData) {
    flushPending();
    if (!deliverDirect(eventType, eventData)) {
      if (pendingEvents.length < maxPending) {
        pendingEvents.push([eventType, eventData]);
      }
    }
  }

  function postBridgeEvent(event, data) {
    if (!rawIpc) {
      return;
    }
    try {
      rawIpc(stringify({ t: 'webapp', token: TOKEN, event: event, data: data }));
    } catch (e) {
    }
  }

  var proxy = Object.freeze({
    postEvent: function (eventType, eventData) {
      flushPending();
      if (eventType === undefined || eventType === null) {
        return;
      }
      var event = '';
      try {
        event = typeof eventType === 'string' ? eventType : toStr(eventType);
      } catch (e) {
        return;
      }
      if (!event) {
        return;
      }
      var data = '';
      if (eventData !== undefined && eventData !== null) {
        try {
          if (typeof eventData === 'string') {
            data = eventData;
          } else {
            var serialized = stringify(eventData);
            data = typeof serialized === 'string' ? serialized : '';
          }
        } catch (e) {
          data = '';
        }
      }
      postBridgeEvent(event, data);
    }
  });

  function lockProp(obj, name, value) {
    try {
      Object.defineProperty(obj, name, {
        value: value,
        writable: false,
        configurable: false,
        enumerable: false
      });
    } catch (e) {
    }
  }

  lockProp(window, '__quillReceiveEvent', receiveEvent);

  // Prevent untrusted mini-app pages from closing the top-level child WebView
  // natively on Windows/Linux (route window.close() cleanly to web_app_close).
  lockProp(window, 'close', function () {
    postBridgeEvent('web_app_close', '{}');
  });

  // Defense-in-depth parity with the former <iframe sandbox> without
  // allow-fullscreen / allow-pointer-lock and Permissions-Policy none.
  if (typeof Element === 'function' && Element.prototype) {
    var denyFullscreen = function () {
      return Promise.reject(new TypeError('Fullscreen disabled'));
    };
    for (var i = 0; i < 4; i += 1) {
      var fsKey = ['requestFullscreen', 'webkitRequestFullscreen', 'webkitRequestFullScreen', 'msRequestFullscreen'][i];
      if (fsKey in Element.prototype) {
        lockProp(Element.prototype, fsKey, denyFullscreen);
      }
    }
    if ('requestPointerLock' in Element.prototype) {
      lockProp(Element.prototype, 'requestPointerLock', function () {});
    }
  }
  if (typeof navigator === 'object' && navigator) {
    lockProp(navigator, 'geolocation', undefined);
    lockProp(navigator, 'usb', undefined);
    if (navigator.mediaDevices && 'getDisplayMedia' in navigator.mediaDevices) {
      lockProp(navigator.mediaDevices, 'getDisplayMedia', function () {
        return Promise.reject(new TypeError('Display capture disabled'));
      });
    }
  }
  if ('PaymentRequest' in window) {
    lockProp(window, 'PaymentRequest', undefined);
  }

  try {
    if (
      !Object.prototype.hasOwnProperty.call(window, 'TelegramWebviewProxy')
      || !window.TelegramWebviewProxy
    ) {
      Object.defineProperty(window, 'TelegramWebviewProxy', {
        value: proxy,
        writable: false,
        configurable: false,
        enumerable: true
      });
    }
  } catch (e) {
    try {
      window.TelegramWebviewProxy = proxy;
    } catch (e2) {
    }
  }
})();"#;

/// Document-start script for `bot` web view (`WebViewBuilder::with_initialization_script`).
///
/// Installs a frozen, non-writable `window.TelegramWebviewProxy.postEvent`
/// on the top-level document only (matching macOS/Linux main-frame behavior
/// on Windows WebView2 where init scripts also run in subframes), bound to
/// a per-instance IPC `token`.
pub fn init_script(token: &str) -> String {
    let token_js = serde_json::to_string(token).unwrap_or_else(|_| "\"\"".to_string());
    INIT_SCRIPT_TEMPLATE
        .replace("__QUILL_TOKEN__", &token_js)
        .replace(
            "__QUILL_MAX_PENDING__",
            &MAX_PENDING_RECEIVE_EVENTS.to_string(),
        )
}

/// Parsed IPC message received from the untrusted `bot` web view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotBridgeMessage {
    /// `iframe_ready` or `iframe_will_reload` (no-op in top-level mode).
    IframeReady,
    /// `web_app_request_viewport`: answer locally with `viewport_changed`.
    RequestViewport,
    /// `web_app_expand`: answer locally with `viewport_changed`.
    Expand,
    /// `web_app_request_safe_area`: answer locally with `safe_area_changed`.
    RequestSafeArea,
    /// `web_app_request_content_safe_area`: answer locally with `content_safe_area_changed`.
    RequestContentSafeArea,
    /// `web_app_request_theme`: answer locally with `theme_changed`.
    RequestTheme,
    /// `web_app_ready`: reveals the `bot` web view AND forwards `HelperEvent::WebApp` to Quill.
    WebAppReady(HelperEvent),
    /// Any other `web_app_*` bridge event, forwarded unparsed to Quill.
    Forward(HelperEvent),
}

#[derive(Deserialize)]
struct RawBotIpc {
    t: String,
    #[serde(default)]
    token: String,
    event: String,
    #[serde(default)]
    data: String,
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Parse one IPC message from the untrusted `bot` web view.
///
/// Accepts ONLY `{ t: "webapp", token, event, data }` with a matching
/// main-frame token within size limits, and ignores any shell, layout,
/// overlay, subframe, or malformed messages.
pub fn parse_bot_ipc(body: &str, expected_token: &str) -> Option<BotBridgeMessage> {
    if body.len() > MAX_IPC_MESSAGE_BYTES || expected_token.is_empty() {
        return None;
    }
    let raw: RawBotIpc = serde_json::from_str(body).ok()?;
    if raw.t != "webapp" || !constant_time_eq(raw.token.as_bytes(), expected_token.as_bytes()) {
        return None;
    }
    if raw.event.is_empty()
        || raw.event.len() > MAX_EVENT_NAME_BYTES
        || raw.data.len() > MAX_WEB_APP_EVENT_BYTES
    {
        return None;
    }
    Some(match raw.event.as_str() {
        "iframe_ready" | "iframe_will_reload" => BotBridgeMessage::IframeReady,
        "web_app_request_viewport" => BotBridgeMessage::RequestViewport,
        "web_app_expand" => BotBridgeMessage::Expand,
        "web_app_request_safe_area" => BotBridgeMessage::RequestSafeArea,
        "web_app_request_content_safe_area" => BotBridgeMessage::RequestContentSafeArea,
        "web_app_request_theme" => BotBridgeMessage::RequestTheme,
        "web_app_ready" => BotBridgeMessage::WebAppReady(HelperEvent::WebApp {
            event: raw.event,
            data: raw.data,
        }),
        _ => BotBridgeMessage::Forward(HelperEvent::WebApp {
            event: raw.event,
            data: raw.data,
        }),
    })
}

/// Escape raw Unicode line separators so evaluated JS remains single-line.
fn escape_js_line_separators(json: String) -> String {
    json.replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// JavaScript snippet that delivers `(event_type, event_data)` via the
/// main-frame dispatcher (supporting `Telegram.WebView.receiveEvent`,
/// `TelegramGameProxy`, and pre-SDK buffering) using `JSON.parse` on a string
/// literal so untrusted `"__proto__"` keys stay plain properties.
pub fn receive_event_script(event_type: &str, event_data_json: &str) -> String {
    let event_js = escape_js_line_separators(
        serde_json::to_string(event_type).unwrap_or_else(|_| "\"\"".to_string()),
    );
    let data_value = match serde_json::from_str::<Value>(event_data_json.trim()) {
        Ok(Value::Object(map)) => Value::Object(map),
        _ => Value::Object(Map::new()),
    };
    let normalized = serde_json::to_string(&data_value).unwrap_or_else(|_| "{}".to_string());
    let data_str_js = escape_js_line_separators(
        serde_json::to_string(&normalized).unwrap_or_else(|_| "\"{}\"".to_string()),
    );
    format!(
        "try {{ var __d = JSON.parse({data_str_js}); if (typeof window.__quillReceiveEvent === 'function') {{ window.__quillReceiveEvent({event_js}, __d); }} else if (window.Telegram && window.Telegram.WebView && typeof window.Telegram.WebView.receiveEvent === 'function') {{ window.Telegram.WebView.receiveEvent({event_js}, __d); }} }} catch (_e) {{}}"
    )
}

/// JSON payload (`{"theme_params":{...}}`) for `theme_changed`, matching
/// `Telegram.WebApp.themeParams` (15 hex colors, omitting `color_scheme`).
pub fn theme_params_json(theme: &ThemeColors) -> String {
    serde_json::json!({
        "theme_params": {
            "bg_color": theme.bg_color,
            "secondary_bg_color": theme.secondary_bg_color,
            "header_bg_color": theme.header_bg_color,
            "bottom_bar_bg_color": theme.bottom_bar_bg_color,
            "section_bg_color": theme.section_bg_color,
            "section_separator_color": theme.section_separator_color,
            "text_color": theme.text_color,
            "accent_text_color": theme.accent_text_color,
            "section_header_text_color": theme.section_header_text_color,
            "subtitle_text_color": theme.subtitle_text_color,
            "destructive_text_color": theme.destructive_text_color,
            "hint_color": theme.hint_color,
            "link_color": theme.link_color,
            "button_color": theme.button_color,
            "button_text_color": theme.button_text_color,
        }
    })
    .to_string()
}

/// JSON payload for `viewport_changed`.
pub fn viewport_json(width: i32, height: i32) -> String {
    serde_json::json!({
        "height": height.max(0),
        "width": width.max(0),
        "is_state_stable": true,
        "is_expanded": true,
    })
    .to_string()
}

/// JSON payload for `safe_area_changed` and `content_safe_area_changed`.
pub fn safe_area_json() -> &'static str {
    r#"{"top":0,"bottom":0,"left":0,"right":0}"#
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_theme() -> ThemeColors {
        ThemeColors {
            bg_color: "#ffffff".into(),
            secondary_bg_color: "#f1f3f5".into(),
            header_bg_color: "#ffffff".into(),
            bottom_bar_bg_color: "#ffffff".into(),
            section_bg_color: "#ffffff".into(),
            section_separator_color: "#e1e4e8".into(),
            text_color: "#0f1419".into(),
            accent_text_color: "#2563eb".into(),
            section_header_text_color: "#6b7280".into(),
            subtitle_text_color: "#6b7280".into(),
            destructive_text_color: "#dc2626".into(),
            hint_color: "#6b7280".into(),
            link_color: "#2563eb".into(),
            button_color: "#2563eb".into(),
            button_text_color: "#ffffff".into(),
            color_scheme: "light".into(),
        }
    }

    #[test]
    fn init_script_defines_frozen_main_frame_proxy() {
        let token = new_ipc_token();
        assert_eq!(token.len(), 32);
        let js = init_script(&token);
        assert!(js.contains("window !== window.top"));
        assert!(js.contains(&token));
        assert!(js.contains("TelegramWebviewProxy"));
        assert!(js.contains("Object.freeze"));
        assert!(js.contains("Object.defineProperty"));
        assert!(js.contains("rawIpc"));
        assert!(js.contains("t: 'webapp'"));
        assert!(js.contains("web_app_close"));
        assert!(js.contains("requestFullscreen"));
    }

    #[test]
    fn parse_bot_ipc_routes_local_and_forwarded_events() {
        let tok = "deadbeef01234567deadbeef01234567";
        assert_eq!(
            parse_bot_ipc(
                &format!(
                    r#"{{"t":"webapp","token":"{tok}","event":"iframe_ready","data":"{{}}"}}"#
                ),
                tok
            ),
            Some(BotBridgeMessage::IframeReady)
        );
        assert_eq!(
            parse_bot_ipc(
                &format!(r#"{{"t":"webapp","token":"{tok}","event":"iframe_will_reload"}}"#),
                tok
            ),
            Some(BotBridgeMessage::IframeReady)
        );
        assert_eq!(
            parse_bot_ipc(
                &format!(r#"{{"t":"webapp","token":"{tok}","event":"web_app_request_viewport"}}"#),
                tok
            ),
            Some(BotBridgeMessage::RequestViewport)
        );
        assert_eq!(
            parse_bot_ipc(
                &format!(r#"{{"t":"webapp","token":"{tok}","event":"web_app_expand","data":""}}"#),
                tok
            ),
            Some(BotBridgeMessage::Expand)
        );
        assert_eq!(
            parse_bot_ipc(
                &format!(r#"{{"t":"webapp","token":"{tok}","event":"web_app_request_safe_area"}}"#),
                tok
            ),
            Some(BotBridgeMessage::RequestSafeArea)
        );
        assert_eq!(
            parse_bot_ipc(
                &format!(
                    r#"{{"t":"webapp","token":"{tok}","event":"web_app_request_content_safe_area"}}"#
                ),
                tok
            ),
            Some(BotBridgeMessage::RequestContentSafeArea)
        );
        assert_eq!(
            parse_bot_ipc(
                &format!(r#"{{"t":"webapp","token":"{tok}","event":"web_app_request_theme"}}"#),
                tok
            ),
            Some(BotBridgeMessage::RequestTheme)
        );
        assert_eq!(
            parse_bot_ipc(
                &format!(
                    r#"{{"t":"webapp","token":"{tok}","event":"web_app_ready","data":"{{}}"}}"#
                ),
                tok
            ),
            Some(BotBridgeMessage::WebAppReady(HelperEvent::WebApp {
                event: "web_app_ready".into(),
                data: "{}".into(),
            }))
        );
        assert_eq!(
            parse_bot_ipc(
                &format!(
                    r#"{{"t":"webapp","token":"{tok}","event":"web_app_close","data":"{{}}"}}"#
                ),
                tok
            ),
            Some(BotBridgeMessage::Forward(HelperEvent::WebApp {
                event: "web_app_close".into(),
                data: "{}".into(),
            }))
        );
    }

    #[test]
    fn parse_bot_ipc_rejects_shell_layout_forged_token_and_invalid_messages() {
        let tok = "deadbeef01234567deadbeef01234567";
        for rejected in [
            r#"{"t":"webapp","event":"web_app_close","data":"{}"}"#,
            r#"{"t":"webapp","token":"wrong","event":"web_app_close","data":"{}"}"#,
            r#"{"t":"shell","token":"deadbeef01234567deadbeef01234567","event":{"kind":"close","force":true}}"#,
            r#"{"t":"shell","event":"menu"}"#,
            r#"{"t":"shell_ready"}"#,
            r#"{"t":"layout","top":56,"bottom":0}"#,
            r#"{"t":"overlay","open":true}"#,
            r#"{"t":"shell_internal","kind":"open_menu"}"#,
            r#"{"t":"bridge_event","event":"main_button_pressed"}"#,
            r#"{"event":"web_app_ready","data":"{}"}"#,
            r#"{"t":"webapp","token":"deadbeef01234567deadbeef01234567","event":"","data":""}"#,
            r#"{"t":"webapp","token":"deadbeef01234567deadbeef01234567","event":"web_app_ready","data":null}"#,
            "not json",
        ] {
            assert_eq!(parse_bot_ipc(rejected, tok), None, "{rejected}");
        }
        assert_eq!(
            parse_bot_ipc(
                r#"{"t":"webapp","token":"","event":"web_app_close","data":"{}"}"#,
                ""
            ),
            None
        );

        let long_event = format!(
            r#"{{"t":"webapp","token":"{tok}","event":"{}","data":""}}"#,
            "e".repeat(MAX_EVENT_NAME_BYTES + 1)
        );
        assert_eq!(parse_bot_ipc(&long_event, tok), None);

        let exact_event = format!(
            r#"{{"t":"webapp","token":"{tok}","event":"{}","data":""}}"#,
            "e".repeat(MAX_EVENT_NAME_BYTES)
        );
        assert!(matches!(
            parse_bot_ipc(&exact_event, tok),
            Some(BotBridgeMessage::Forward(_))
        ));

        let huge_data = format!(
            r#"{{"t":"webapp","token":"{tok}","event":"web_app_data_send","data":"{}"}}"#,
            "x".repeat(MAX_WEB_APP_EVENT_BYTES + 1)
        );
        assert_eq!(parse_bot_ipc(&huge_data, tok), None);

        let huge_body = " ".repeat(MAX_IPC_MESSAGE_BYTES + 1);
        assert_eq!(parse_bot_ipc(&huge_body, tok), None);
    }

    #[test]
    fn receive_event_script_passes_object_via_json_parse_and_escapes_separators() {
        let script = receive_event_script("viewport_changed", &viewport_json(384, 600));
        assert!(script.contains("JSON.parse("));
        assert!(script.contains("__quillReceiveEvent(\"viewport_changed\""));
        assert!(script.contains(r#"\"width\":384"#));
        assert!(script.contains(r#"\"height\":600"#));

        let escaped = receive_event_script(
            "ev\u{2028}\u{2029}\");alert(1);//",
            r#"{"text":"a\u2028b\u2029c","__proto__":{"polluted":true}}"#,
        );
        assert!(!escaped.contains('\u{2028}'));
        assert!(!escaped.contains('\u{2029}'));
        assert!(escaped.contains("\\u2028"));
        assert!(escaped.contains("\\u2029"));

        for fallback in ["", "   ", "null", "123", "[1,2]", "not json", "1);alert(1)"] {
            let s = receive_event_script("main_button_pressed", fallback);
            assert!(s.contains(r#"JSON.parse("{}")"#), "{fallback}: {s}");
        }
    }

    #[test]
    fn json_helpers_match_telegram_bridge_shapes() {
        let theme: Value = serde_json::from_str(&theme_params_json(&sample_theme())).unwrap();
        let params = theme["theme_params"].as_object().unwrap();
        assert_eq!(params.len(), 15);
        assert_eq!(params["bg_color"], "#ffffff");
        assert_eq!(params["button_color"], "#2563eb");
        assert!(!params.contains_key("color_scheme"));

        let viewport: Value = serde_json::from_str(&viewport_json(-10, 520)).unwrap();
        assert_eq!(viewport["width"], 0);
        assert_eq!(viewport["height"], 520);
        assert_eq!(viewport["is_state_stable"], true);
        assert_eq!(viewport["is_expanded"], true);

        let safe: Value = serde_json::from_str(safe_area_json()).unwrap();
        assert_eq!(
            safe,
            serde_json::json!({ "top": 0, "bottom": 0, "left": 0, "right": 0 })
        );
    }
}
