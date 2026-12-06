//! Pure state machines, IPC validation, navigation allowlists, and shell
//! script builders for the 3-WebView `quill-webview` window.

use crate::shell;
use quill_webview_protocol::{HostCommand, MAX_IPC_MESSAGE_BYTES, ShellEvent};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Delay after `PageLoadEvent::Finished` before revealing a bot page that
/// never calls `web_app_ready`.
pub const BOT_REVEAL_DELAY: Duration = Duration::from_millis(1500);
/// Maximum wait before an unresponsive top-level navigation falls back to `#error`.
pub const BOT_LOAD_TIMEOUT: Duration = Duration::from_secs(45);
/// `--capture` wait after `web_app_ready` so host theme/button replies paint.
pub const CAPTURE_READY_DELAY: Duration = Duration::from_millis(1500);
/// `--capture` wait after `PageLoadEvent::Finished` when no `web_app_ready` arrived.
pub const CAPTURE_FINISHED_DELAY: Duration = Duration::from_millis(1800);
/// `--capture` wait after top-level load failure so `#error` paints cleanly.
pub const CAPTURE_ERROR_DELAY: Duration = Duration::from_millis(500);

/// Commands kept for a shell web view or bot page while still booting/loading.
pub const MAX_QUEUED_COMMANDS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChromeInternalKind {
    OpenMenu,
    OpenExternal,
    Reload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayInternalKind {
    Reload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChromeFocus {
    Focused,
    Unfocused,
}

/// What the trusted `chrome` shell posts via `window.ipc.postMessage`.
#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ChromeIpc {
    ShellReady,
    Layout { top: i32, bottom: i32 },
    Focus { focus: ChromeFocus },
    ShellInternal { kind: ChromeInternalKind },
    BridgeEvent { event: String },
    Shell { event: ShellEvent },
}

/// What the trusted `overlay` shell posts via `window.ipc.postMessage`.
#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum OverlayIpc {
    ShellReady,
    Overlay { stage: OverlayStage },
    ShellInternal { kind: OverlayInternalKind },
    BridgeEvent { event: String },
    Shell { event: ShellEvent },
}

fn is_allowed_chrome_bridge_event(event: &str) -> bool {
    matches!(
        event,
        "back_button_pressed"
            | "main_button_pressed"
            | "secondary_button_pressed"
            | "settings_button_pressed"
    )
}

pub fn parse_chrome_ipc(body: &str) -> Option<ChromeIpc> {
    if body.len() > MAX_IPC_MESSAGE_BYTES {
        return None;
    }
    let msg: ChromeIpc = serde_json::from_str(body).ok()?;
    if let ChromeIpc::BridgeEvent { ref event } = msg
        && !is_allowed_chrome_bridge_event(event)
    {
        return None;
    }
    Some(msg)
}

pub fn parse_overlay_ipc(body: &str) -> Option<OverlayIpc> {
    if body.len() > MAX_IPC_MESSAGE_BYTES {
        return None;
    }
    let msg: OverlayIpc = serde_json::from_str(body).ok()?;
    if let OverlayIpc::BridgeEvent { ref event } = msg
        && event != "settings_button_pressed"
    {
        return None;
    }
    Some(msg)
}

/// Queue of JS commands waiting for one shell web view (`chrome` or `overlay`)
/// to report `shell_ready`.
pub enum ShellQueue {
    Booting(Vec<String>),
    Ready,
}

impl ShellQueue {
    pub fn on_navigated(&mut self) {
        if !matches!(self, Self::Booting(_)) {
            *self = Self::Booting(Vec::new());
        }
    }

    pub fn on_ready(&mut self) -> Vec<String> {
        let Self::Booting(queued) = self else {
            return Vec::new();
        };
        let queued = std::mem::take(queued);
        *self = Self::Ready;
        queued
    }

    pub fn push_or_run(&mut self, script: String) -> Option<String> {
        match self {
            Self::Booting(queued) if queued.len() < MAX_QUEUED_COMMANDS => {
                queued.push(script);
                None
            }
            Self::Booting(_) => None,
            Self::Ready => Some(script),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadPhase {
    Provisional,
    Committed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeActivity {
    Quiet,
    Active,
}

/// Lifecycle of the untrusted `bot` top-level web view.
pub enum BotStage {
    Unloaded,
    Loading {
        launch_url: String,
        current_url: String,
        phase: LoadPhase,
        bridge: BridgeActivity,
        queued_emits: Vec<String>,
        deadline: Instant,
    },
    RevealScheduled {
        launch_url: String,
        current_url: String,
        deadline: Instant,
    },
    Visible {
        launch_url: String,
        current_url: String,
    },
    Failed {
        launch_url: String,
        current_url: String,
    },
}

fn is_ignored_navigation_url(url: &str) -> bool {
    url.is_empty() || url == "about:blank" || url.starts_with("chrome-error://")
}

impl BotStage {
    pub fn deadline(&self) -> Option<Instant> {
        match self {
            Self::Loading { deadline, .. } | Self::RevealScheduled { deadline, .. } => {
                Some(*deadline)
            }
            Self::Unloaded | Self::Visible { .. } | Self::Failed { .. } => None,
        }
    }

    pub fn start_load(&mut self, url: String, now: Instant) {
        *self = Self::Loading {
            launch_url: url.clone(),
            current_url: url,
            phase: LoadPhase::Provisional,
            bridge: BridgeActivity::Quiet,
            queued_emits: Vec::new(),
            deadline: now + BOT_LOAD_TIMEOUT,
        };
    }

    /// Always reloads the original launch URL so SPAs/redirects preserve `#tgWebAppData`
    /// and a reload during a pending `Load` never reloads the previous page.
    pub fn start_reload(&mut self, now: Instant) -> Option<String> {
        let launch = match self {
            Self::Loading { launch_url, .. }
            | Self::RevealScheduled { launch_url, .. }
            | Self::Visible { launch_url, .. }
            | Self::Failed { launch_url, .. } => launch_url.clone(),
            Self::Unloaded => return None,
        };
        self.start_load(launch.clone(), now);
        Some(launch)
    }

    pub fn on_load_started(&mut self, new_url: String) {
        if is_ignored_navigation_url(&new_url) {
            return;
        }
        match self {
            Self::Loading {
                current_url, phase, ..
            } => {
                *current_url = new_url;
                *phase = LoadPhase::Committed;
            }
            Self::RevealScheduled { current_url, .. } | Self::Visible { current_url, .. } => {
                *current_url = new_url;
            }
            Self::Unloaded | Self::Failed { .. } => {}
        }
    }

    pub fn on_load_finished(&mut self, finished_url: &str, now: Instant) -> Option<Vec<String>> {
        if is_ignored_navigation_url(finished_url) {
            return None;
        }
        let Self::Loading {
            launch_url,
            current_url,
            phase: LoadPhase::Committed,
            queued_emits,
            ..
        } = self
        else {
            return None;
        };
        let queued = std::mem::take(queued_emits);
        let launch_url = std::mem::take(launch_url);
        let _ = std::mem::take(current_url);
        *self = Self::RevealScheduled {
            launch_url,
            current_url: finished_url.to_string(),
            deadline: now + BOT_REVEAL_DELAY,
        };
        Some(queued)
    }

    /// Marks the committed loading document as bridge-live so queued emits
    /// flush immediately when a mini app invokes `postEvent` before `ready()`.
    pub fn on_bot_bridge_activity(&mut self) -> Vec<String> {
        match self {
            Self::Loading {
                phase: LoadPhase::Committed,
                bridge,
                queued_emits,
                ..
            } => {
                *bridge = BridgeActivity::Active;
                std::mem::take(queued_emits)
            }
            _ => Vec::new(),
        }
    }

    /// Returns `Some(queued_emits)` if this call transitioned a committed `bot`
    /// document into `Visible`.
    pub fn on_web_app_ready(&mut self) -> Option<Vec<String>> {
        match self {
            Self::Loading {
                launch_url,
                current_url,
                phase: LoadPhase::Committed,
                queued_emits,
                ..
            } => {
                let queued = std::mem::take(queued_emits);
                let launch_url = std::mem::take(launch_url);
                let current_url = std::mem::take(current_url);
                *self = Self::Visible {
                    launch_url,
                    current_url,
                };
                Some(queued)
            }
            Self::RevealScheduled {
                launch_url,
                current_url,
                ..
            } => {
                let launch_url = std::mem::take(launch_url);
                let current_url = std::mem::take(current_url);
                *self = Self::Visible {
                    launch_url,
                    current_url,
                };
                Some(Vec::new())
            }
            Self::Unloaded
            | Self::Loading {
                phase: LoadPhase::Provisional,
                ..
            }
            | Self::Visible { .. }
            | Self::Failed { .. } => None,
        }
    }

    pub fn on_reveal_deadline(&mut self, now: Instant) -> bool {
        let Self::RevealScheduled {
            launch_url,
            current_url,
            deadline,
        } = self
        else {
            return false;
        };
        if now < *deadline {
            return false;
        }
        let launch_url = std::mem::take(launch_url);
        let current_url = std::mem::take(current_url);
        *self = Self::Visible {
            launch_url,
            current_url,
        };
        true
    }

    pub fn on_load_timeout(&mut self, now: Instant) -> bool {
        let Self::Loading {
            launch_url,
            current_url,
            deadline,
            ..
        } = self
        else {
            return false;
        };
        if now < *deadline {
            return false;
        }
        let launch_url = std::mem::take(launch_url);
        let current_url = std::mem::take(current_url);
        *self = Self::Failed {
            launch_url,
            current_url,
        };
        true
    }

    /// Fails initial/reloading navigations only; leaves an already `Visible`
    /// working mini-app page intact if an in-app provisional link fails.
    pub fn on_provisional_load_failed(&mut self) -> bool {
        match self {
            Self::Loading {
                launch_url,
                current_url,
                ..
            }
            | Self::RevealScheduled {
                launch_url,
                current_url,
                ..
            } => {
                let launch_url = std::mem::take(launch_url);
                let current_url = std::mem::take(current_url);
                *self = Self::Failed {
                    launch_url,
                    current_url,
                };
                true
            }
            Self::Unloaded | Self::Visible { .. } | Self::Failed { .. } => false,
        }
    }

    /// Fails any active load or visible page when the renderer process terminates.
    pub fn on_renderer_terminated(&mut self) -> bool {
        match self {
            Self::Loading {
                launch_url,
                current_url,
                ..
            }
            | Self::RevealScheduled {
                launch_url,
                current_url,
                ..
            }
            | Self::Visible {
                launch_url,
                current_url,
            } => {
                let launch_url = std::mem::take(launch_url);
                let current_url = std::mem::take(current_url);
                *self = Self::Failed {
                    launch_url,
                    current_url,
                };
                true
            }
            Self::Unloaded | Self::Failed { .. } => false,
        }
    }

    pub fn queue_or_run_emit(&mut self, script: String) -> Option<String> {
        if self.accepts_live_events() {
            return Some(script);
        }
        match self {
            Self::Loading { queued_emits, .. } => {
                if queued_emits.len() < MAX_QUEUED_COMMANDS {
                    queued_emits.push(script);
                }
                None
            }
            Self::RevealScheduled { .. } | Self::Visible { .. } => Some(script),
            Self::Unloaded | Self::Failed { .. } => None,
        }
    }

    pub fn accepts_live_events(&self) -> bool {
        matches!(
            self,
            Self::Loading {
                phase: LoadPhase::Committed,
                bridge: BridgeActivity::Active,
                ..
            } | Self::RevealScheduled { .. }
                | Self::Visible { .. }
        )
    }

    pub fn is_active(&self) -> bool {
        !matches!(self, Self::Unloaded | Self::Failed { .. })
    }

    #[cfg(test)]
    fn is_visible(&self) -> bool {
        matches!(self, Self::Visible { .. })
    }

    pub fn current_url(&self) -> Option<&str> {
        match self {
            Self::Loading { current_url, .. }
            | Self::RevealScheduled { current_url, .. }
            | Self::Visible { current_url, .. }
            | Self::Failed { current_url, .. } => Some(current_url.as_str()),
            Self::Unloaded => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayStage {
    Hidden,
    Menu,
    Popup,
}

impl OverlayStage {
    pub fn is_visible(self) -> bool {
        self != Self::Hidden
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureStage {
    Disabled,
    Armed(PathBuf),
    Scheduled { path: PathBuf, at: Instant },
    Completed,
}

impl CaptureStage {
    pub fn from_option(path: Option<PathBuf>) -> Self {
        match path {
            Some(path) => Self::Armed(path),
            None => Self::Disabled,
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        match self {
            Self::Scheduled { at, .. } => Some(*at),
            Self::Disabled | Self::Armed(_) | Self::Completed => None,
        }
    }

    pub fn rearm(&mut self) {
        if let Self::Scheduled { path, .. } = self {
            let path = std::mem::take(path);
            *self = Self::Armed(path);
        }
    }

    pub fn schedule_after(&mut self, now: Instant, delay: Duration) {
        let next = now + delay;
        match self {
            Self::Armed(path) => {
                let path = std::mem::take(path);
                *self = Self::Scheduled { path, at: next };
            }
            Self::Scheduled { at, .. } if next < *at => {
                *at = next;
            }
            Self::Scheduled { .. } | Self::Disabled | Self::Completed => {}
        }
    }

    pub fn take_due(&mut self, now: Instant) -> Option<PathBuf> {
        let Self::Scheduled { at, .. } = self else {
            return None;
        };
        if now < *at {
            return None;
        }
        let Self::Scheduled { path, .. } = std::mem::replace(self, Self::Completed) else {
            return None;
        };
        Some(path)
    }
}

fn extract_http_host(url_after_scheme: &str) -> &str {
    let authority = url_after_scheme
        .split(['/', '\\', '?', '#'])
        .next()
        .unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = if let Some(rest) = host_port.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    host.trim_end_matches('.')
}

fn is_shell_host(host: &str) -> bool {
    host == "quill.localhost" || host.ends_with(".quill.localhost")
}

fn is_shell_origin_url(lower: &str) -> bool {
    if let Some(inner) = lower.strip_prefix("blob:") {
        return is_shell_origin_url(inner);
    }
    if lower.starts_with(shell::ORIGIN) || lower.starts_with("quill:") {
        return true;
    }
    for prefix in ["https://", "http://"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let host = extract_http_host(rest);
            if is_shell_host(host) {
                return true;
            }
        }
    }
    false
}

/// Whether the untrusted `bot` web view may navigate to `url`.
/// Only web documents (`http(s)`, `about:blank`, `blob:http(s)://...`) are
/// allowed — never `file:`, `data:`, `about:srcdoc`, `tg:`, or the shell origin.
pub fn bot_navigation_allowed(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    if is_shell_origin_url(&lower) {
        return false;
    }
    if lower == "about:blank" {
        return true;
    }
    if let Some(inner) = lower.strip_prefix("blob:") {
        return (inner.starts_with("https://") || inner.starts_with("http://"))
            && !is_shell_origin_url(inner);
    }
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// Whether `HostCommand::Load` may pass `url` safely to `WebView::load_url`.
/// Rejects raw control/whitespace characters that cause `wry` macOS `NSURL::URLWithString` to panic.
pub fn is_safe_load_url(url: &str) -> bool {
    let trimmed = url.trim();
    bot_navigation_allowed(trimmed)
        && !trimmed
            .chars()
            .any(|c| c.is_control() || c.is_ascii_whitespace())
}

/// Strip `#...` fragments (notably `#tgWebAppData=...` auth credentials)
/// before handing a failed URL to the system browser.
pub fn strip_url_fragment(url: &str) -> &str {
    url.split('#').next().unwrap_or(url)
}

pub fn chrome_navigation_allowed(url: &str) -> bool {
    url.trim() == shell::INDEX_URL
}

pub fn overlay_navigation_allowed(url: &str) -> bool {
    url.trim() == shell::OVERLAY_URL
}

fn shell_script_from_json(json: &str) -> String {
    // JSON allows the two Unicode line separators raw; keep the script one
    // line whatever the JavaScript engine's vintage.
    let json = json
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    format!("window.__quillShell && window.__quillShell.command({json});")
}

/// The shell command as a line of JavaScript for `chrome` / `overlay`.
pub fn shell_command_script(command: &HostCommand) -> String {
    let json = serde_json::to_string(command).unwrap_or_else(|_| "{}".into());
    shell_script_from_json(&json)
}

pub fn shell_loading_script(visible: bool) -> String {
    shell_script_from_json(
        &serde_json::json!({ "kind": "loading", "visible": visible }).to_string(),
    )
}

pub fn shell_load_error_script(message: &str) -> String {
    shell_script_from_json(
        &serde_json::json!({ "kind": "load_error", "message": message }).to_string(),
    )
}

pub fn shell_open_menu_script() -> String {
    shell_script_from_json(r#"{"kind":"open_menu"}"#)
}

pub fn shell_chrome_overlay_script(stage: OverlayStage, focus: ChromeFocus) -> String {
    shell_script_from_json(
        &serde_json::json!({
            "kind": "chrome_overlay",
            "stage": stage,
            "restore_prior_focus": focus == ChromeFocus::Focused,
        })
        .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_policy_separates_bot_and_shell() {
        assert!(bot_navigation_allowed("https://example.com/app"));
        assert!(bot_navigation_allowed("HTTP://example.com/"));
        assert!(bot_navigation_allowed("about:blank"));
        assert!(bot_navigation_allowed("blob:https://example.com/uuid"));
        assert!(!bot_navigation_allowed("about:srcdoc"));
        assert!(!bot_navigation_allowed(
            "data:text/html,<script>alert(1)</script>"
        ));
        assert!(!bot_navigation_allowed(&format!(
            "{}index.html",
            shell::ORIGIN
        )));
        assert!(!bot_navigation_allowed("quill://localhost/index.html"));
        assert!(!bot_navigation_allowed(
            "https://quill.localhost/index.html"
        ));
        assert!(!bot_navigation_allowed("https://quill.localhost"));
        assert!(!bot_navigation_allowed(
            "https://user@quill.localhost/index.html"
        ));
        assert!(!bot_navigation_allowed(
            "https://quill.localhost./index.html"
        ));
        assert!(!bot_navigation_allowed(
            "https://quill.localhost\\index.html"
        ));
        assert!(!bot_navigation_allowed("https://sub.quill.localhost/"));
        assert!(!bot_navigation_allowed("blob:https://quill.localhost/uuid"));
        assert!(!bot_navigation_allowed("blob:http-anything:foo"));
        assert!(!bot_navigation_allowed("file:///etc/passwd"));
        assert!(!bot_navigation_allowed("tg://resolve?domain=x"));
        assert!(!bot_navigation_allowed("javascript:alert(1)"));
        assert!(!bot_navigation_allowed("mailto:a@b.c"));
        assert!(!bot_navigation_allowed("ftp://host/"));

        assert!(is_safe_load_url("https://example.com/app?x=1#hash"));
        assert!(!is_safe_load_url("https://example.com/with space"));
        assert!(!is_safe_load_url("tg://resolve?domain=x"));
        assert_eq!(
            strip_url_fragment("https://bot.example/app?x=1#tgWebAppData=secret"),
            "https://bot.example/app?x=1"
        );

        assert!(chrome_navigation_allowed(shell::INDEX_URL));
        assert!(!chrome_navigation_allowed(shell::OVERLAY_URL));
        assert!(!chrome_navigation_allowed("https://example.com/"));
        assert!(overlay_navigation_allowed(shell::OVERLAY_URL));
        assert!(!overlay_navigation_allowed(shell::INDEX_URL));
    }

    #[test]
    fn chrome_and_overlay_ipc_reject_bot_and_disallowed_messages() {
        assert_eq!(
            parse_chrome_ipc(r#"{"t":"shell_ready"}"#),
            Some(ChromeIpc::ShellReady)
        );
        assert_eq!(
            parse_chrome_ipc(r#"{"t":"layout","top":56,"bottom":68}"#),
            Some(ChromeIpc::Layout {
                top: 56,
                bottom: 68
            })
        );
        assert_eq!(
            parse_chrome_ipc(r#"{"t":"bridge_event","event":"main_button_pressed"}"#),
            Some(ChromeIpc::BridgeEvent {
                event: "main_button_pressed".into(),
            })
        );
        assert_eq!(
            parse_chrome_ipc(r#"{"t":"bridge_event","event":"evil_event"}"#),
            None
        );
        assert_eq!(
            parse_chrome_ipc(r#"{"t":"webapp","event":"web_app_close","data":"{}"}"#),
            None
        );
        assert_eq!(parse_chrome_ipc(r#"{"t":"overlay","stage":"menu"}"#), None);
        assert_eq!(
            parse_chrome_ipc(r#"{"t":"focus","focus":"focused"}"#),
            Some(ChromeIpc::Focus {
                focus: ChromeFocus::Focused,
            })
        );

        assert_eq!(
            parse_overlay_ipc(r#"{"t":"overlay","stage":"menu"}"#),
            Some(OverlayIpc::Overlay {
                stage: OverlayStage::Menu,
            })
        );
        assert_eq!(
            parse_overlay_ipc(r#"{"t":"overlay","stage":"popup"}"#),
            Some(OverlayIpc::Overlay {
                stage: OverlayStage::Popup,
            })
        );
        assert_eq!(
            parse_overlay_ipc(r#"{"t":"overlay","stage":"hidden"}"#),
            Some(OverlayIpc::Overlay {
                stage: OverlayStage::Hidden,
            })
        );
        assert_eq!(
            parse_overlay_ipc(r#"{"t":"focus","focus":"focused"}"#),
            None
        );
        assert_eq!(
            parse_overlay_ipc(r#"{"t":"shell","event":{"kind":"menu","id":"reload"}}"#),
            Some(OverlayIpc::Shell {
                event: ShellEvent::Menu {
                    id: "reload".into()
                },
            })
        );
        assert_eq!(
            parse_overlay_ipc(r#"{"t":"layout","top":0,"bottom":0}"#),
            None
        );
        assert_eq!(
            parse_overlay_ipc(r#"{"t":"webapp","event":"web_app_ready","data":"{}"}"#),
            None
        );
        assert_eq!(
            parse_overlay_ipc(r#"{"t":"bridge_event","event":"main_button_pressed"}"#),
            None
        );
    }

    #[test]
    fn shell_commands_are_passed_as_json_literals() {
        let script = shell_command_script(&HostCommand::SetTitle {
            title: "a\u{2028}b</script>".into(),
        });
        assert!(script.starts_with("window.__quillShell && window.__quillShell.command({"));
        assert!(script.contains(r#""kind":"set_title""#));
        assert!(!script.contains('\u{2028}'));
    }

    #[test]
    fn queued_commands_survive_initial_shell_navigation() {
        let mut queue = ShellQueue::Booting(Vec::new());
        let cmd = shell_command_script(&HostCommand::SetTitle {
            title: "Bot".into(),
        });
        assert!(queue.push_or_run(cmd.clone()).is_none());
        queue.on_navigated();
        assert_eq!(queue.on_ready(), vec![cmd]);
        assert!(matches!(queue, ShellQueue::Ready));
    }

    #[test]
    fn shell_navigation_after_ready_reboots_the_queue() {
        let mut queue = ShellQueue::Ready;
        let live = shell_command_script(&HostCommand::SetTitle {
            title: "Live".into(),
        });
        assert_eq!(queue.push_or_run(live.clone()), Some(live));

        queue.on_navigated();
        let after_reload = shell_command_script(&HostCommand::SetTitle {
            title: "Reloaded".into(),
        });
        assert!(queue.push_or_run(after_reload.clone()).is_none());
        assert_eq!(queue.on_ready(), vec![after_reload]);
    }

    #[test]
    fn bot_stage_reveals_on_ready_or_deadline_and_recovers_from_failure() {
        let t0 = Instant::now();
        let mut stage = BotStage::Unloaded;
        stage.start_load("https://bot.example/#tgWebAppData=abc".into(), t0);
        assert!(stage.queue_or_run_emit("emit1".into()).is_none());

        // Ignored/pre-commit finished events must not advance or reveal early.
        assert!(
            stage
                .on_load_finished("about:blank", t0 + Duration::from_millis(10))
                .is_none()
        );
        assert!(
            stage
                .on_load_finished("https://bot.example/", t0 + Duration::from_millis(15))
                .is_none()
        );
        assert!(stage.on_web_app_ready().is_none());

        stage.on_load_started("https://bot.example/inner".into());
        let flushed = stage.on_web_app_ready().unwrap();
        assert_eq!(flushed, vec!["emit1"]);
        assert!(stage.is_visible());
        assert!(
            stage
                .on_load_finished("https://bot.example/inner", t0 + Duration::from_millis(100))
                .is_none()
        );
        assert!(stage.is_visible());

        // Provisional failure of an in-app link leaves Visible intact, while renderer termination fails.
        assert!(!stage.on_provisional_load_failed());
        assert!(stage.is_visible());

        let target = stage.start_reload(t0 + Duration::from_secs(1)).unwrap();
        assert_eq!(target, "https://bot.example/#tgWebAppData=abc");
        assert!(!stage.is_visible());
        assert!(stage.queue_or_run_emit("emit2".into()).is_none());
        stage.on_load_started("https://bot.example/#tgWebAppData=abc".into());
        let flushed = stage
            .on_load_finished(
                "https://bot.example/#tgWebAppData=abc",
                t0 + Duration::from_secs(2),
            )
            .unwrap();
        assert_eq!(flushed, vec!["emit2"]);
        assert!(!stage.on_reveal_deadline(t0 + Duration::from_millis(3000)));
        assert!(stage.on_reveal_deadline(t0 + Duration::from_millis(3500)));
        assert!(stage.is_visible());
        assert!(stage.on_renderer_terminated());
        assert!(!stage.is_visible());

        stage.start_load("https://127.0.0.1:1/".into(), t0 + Duration::from_secs(4));
        stage.on_load_started("https://127.0.0.1:1/".into());
        assert!(
            stage
                .on_load_finished("https://127.0.0.1:1/", t0 + Duration::from_secs(4))
                .is_some()
        );
        assert!(stage.on_provisional_load_failed());
        assert!(!stage.is_visible());
        assert!(!stage.on_reveal_deadline(t0 + Duration::from_secs(10)));

        stage.start_load("https://127.0.0.1:1/".into(), t0 + Duration::from_secs(5));
        assert!(stage.on_provisional_load_failed());
        assert!(
            stage
                .on_load_finished("https://127.0.0.1:1/", t0 + Duration::from_secs(5))
                .is_none()
        );
        assert!(!stage.is_visible());

        let retry = stage.start_reload(t0 + Duration::from_secs(6)).unwrap();
        assert_eq!(retry, "https://127.0.0.1:1/");
    }

    #[test]
    fn bot_stage_bridge_activity_flushes_emits_before_web_app_ready() {
        let t0 = Instant::now();
        let mut stage = BotStage::Unloaded;
        stage.start_load("https://bot.example/".into(), t0);
        assert!(stage.queue_or_run_emit("theme1".into()).is_none());
        stage.on_load_started("https://bot.example/".into());
        assert_eq!(stage.on_bot_bridge_activity(), vec!["theme1"]);
        assert_eq!(
            stage.queue_or_run_emit("cloud1".into()),
            Some("cloud1".into())
        );
    }

    #[test]
    fn bot_stage_load_timeout_transitions_to_failed() {
        let t0 = Instant::now();
        let mut stage = BotStage::Unloaded;
        stage.start_load("https://slow.example/".into(), t0);
        assert!(!stage.on_load_timeout(t0 + Duration::from_secs(10)));
        assert!(stage.on_load_timeout(t0 + BOT_LOAD_TIMEOUT));
        assert!(matches!(stage, BotStage::Failed { .. }));
    }

    #[test]
    fn capture_stage_reschedules_earlier_on_error_and_fires_on_deadline() {
        let t0 = Instant::now();
        let path = PathBuf::from("/tmp/out.png");
        let mut cap = CaptureStage::from_option(Some(path.clone()));
        cap.schedule_after(t0, CAPTURE_FINISHED_DELAY);
        cap.schedule_after(t0, CAPTURE_ERROR_DELAY);
        assert_eq!(cap.take_due(t0 + Duration::from_millis(200)), None);
        assert_eq!(cap.take_due(t0 + CAPTURE_ERROR_DELAY), Some(path));
        assert_eq!(cap.take_due(t0 + Duration::from_secs(5)), None);
    }
}
