//! CLI options, IPC output handle, and 3-layer WebView builders.

use crate::bot_bridge::{BotBridgeMessage, init_script, new_ipc_token, parse_bot_ipc};
use crate::layout::{PlatformContainers, WindowLayout};
use crate::shell;
use crate::stage::{
    ChromeInternalKind, ChromeIpc, OverlayInternalKind, OverlayIpc, bot_navigation_allowed,
    chrome_navigation_allowed, overlay_navigation_allowed, parse_chrome_ipc, parse_overlay_ipc,
};
use quill_webview_protocol::{HelperEvent, HostCommand, MAX_IPC_MESSAGE_BYTES, decode, encode};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tao::event_loop::EventLoopProxy;
use tao::window::Window;
use wry::http::header::CONTENT_TYPE;
use wry::http::{Request, Response, StatusCode};
use wry::{
    NewWindowResponse, PageLoadEvent, PermissionResponse, WebContext, WebView, WebViewBuilder,
};

/// Command-line options. All optional; Quill passes them.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Where the bot web view keeps cookies and storage for this bot.
    pub data_dir: Option<PathBuf>,
    /// Initial window title.
    pub title: String,
    /// Write a PNG of the window once the page has loaded (macOS; demos).
    pub capture: Option<PathBuf>,
    /// 32 hex characters naming the WebKit data store (macOS, where a
    /// directory cannot be given); storage stays per bot and account.
    pub data_id: Option<[u8; 16]>,
}

/// 32 hex characters as 16 bytes.
pub fn parse_data_id(text: &str) -> Option<[u8; 16]> {
    if text.len() != 32 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut id = [0u8; 16];
    for (i, byte) in id.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(id)
}

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Options {
    let mut options = Options {
        title: "Mini App".to_string(),
        ..Options::default()
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => options.data_dir = args.next().map(PathBuf::from),
            "--capture" => options.capture = args.next().map(PathBuf::from),
            "--data-id" => options.data_id = args.next().as_deref().and_then(parse_data_id),
            "--title" => {
                if let Some(title) = args.next() {
                    options.title = title;
                }
            }
            _ => {}
        }
    }
    options
}

/// Parse `#rrggbb` hex colors into opaque RGBA tuples for `WebView::set_background_color`.
pub fn parse_hex_rgba(color: &str) -> Option<(u8, u8, u8, u8)> {
    let hex = color.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(hex.get(0..2)?, 16).ok()?;
    let g = u8::from_str_radix(hex.get(2..4)?, 16).ok()?;
    let b = u8::from_str_radix(hex.get(4..6)?, 16).ok()?;
    Some((r, g, b, 255))
}

/// `QUILL_WEBVIEW_DEBUG=1` prints what the web view does to stderr.
pub fn debug(message: impl FnOnce() -> String) {
    if std::env::var_os("QUILL_WEBVIEW_DEBUG").is_some() {
        eprintln!("quill-webview: {}", message());
    }
}

/// Stdout, shared by the event loop and the web view callbacks.
#[derive(Clone)]
pub struct Output(Arc<Mutex<std::io::Stdout>>);

impl Output {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(std::io::stdout())))
    }

    pub fn send(&self, event: HelperEvent) {
        if let Ok(mut out) = self.0.lock() {
            let _ = out.write_all(encode(&event).as_bytes());
            let _ = out.flush();
        }
    }
}

/// What wakes the event loop.
#[derive(Debug)]
pub enum Message {
    Command(Box<HostCommand>),
    ChromeReady,
    ChromeNavigated,
    ChromeLayout { top: i32, bottom: i32 },
    ChromeFocus(crate::stage::ChromeFocus),
    ChromeInternal(ChromeInternalKind),
    OverlayReady,
    OverlayNavigated,
    OverlayStage(crate::stage::OverlayStage),
    BridgeEvent(String),
    BotBridge(BotBridgeMessage),
    BotOpenExternal(String),
    BotLoadStarted(String),
    BotLoadFinished(String),
    BotLoadFailed(String),
    BotRendererTerminated(String),
}

pub fn serve_shell(request: Request<Vec<u8>>) -> Response<std::borrow::Cow<'static, [u8]>> {
    let path = request.uri().path().trim_start_matches('/');
    debug(|| format!("serve {}", request.uri()));
    match shell::asset(path) {
        Some((mime, body)) => Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, mime)
            .header("Cache-Control", "no-store")
            .body(std::borrow::Cow::Borrowed(body.as_bytes()))
            .unwrap_or_else(|_| Response::new(std::borrow::Cow::Borrowed(&[]))),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(std::borrow::Cow::Borrowed(&b""[..]))
            .unwrap_or_else(|_| Response::new(std::borrow::Cow::Borrowed(&[]))),
    }
}

/// Read commands from stdin until it closes, then ask the loop to exit.
pub fn read_commands(proxy: EventLoopProxy<Message>) {
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(command) = decode::<HostCommand>(&line)
            && proxy
                .send_event(Message::Command(Box::new(command)))
                .is_err()
        {
            return;
        }
    }
    let _ = proxy.send_event(Message::Command(Box::new(HostCommand::Close)));
}

fn shell_base_builder<'a>(
    layout: &WindowLayout,
    url: &str,
    transparent: bool,
    visible: bool,
    #[cfg(windows)] chrome_context: &'a mut WebContext,
) -> WebViewBuilder<'a> {
    #[cfg(windows)]
    let builder = WebViewBuilder::new_with_web_context(chrome_context);
    #[cfg(not(windows))]
    let builder = WebViewBuilder::new();
    let builder = builder
        .with_incognito(true)
        .with_transparent(transparent)
        .with_visible(visible)
        .with_bounds(layout.full_rect())
        .with_custom_protocol(shell::SCHEME.to_string(), |_, request| serve_shell(request))
        .with_url(url)
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_devtools(false)
        .with_hotkeys_zoom(false)
        .with_back_forward_navigation_gestures(false)
        .with_general_autofill_enabled(false);
    #[cfg(windows)]
    let builder = {
        use wry::WebViewBuilderExtWindows;
        builder
            .with_https_scheme(true)
            .with_default_context_menus(false)
            .with_browser_accelerator_keys(false)
    };
    builder
}

pub fn build_chrome_webview(
    window: &Window,
    containers: &PlatformContainers,
    layout: &WindowLayout,
    proxy: EventLoopProxy<Message>,
    out: Output,
    #[cfg(windows)] chrome_context: &mut WebContext,
) -> wry::Result<WebView> {
    let ipc_proxy = proxy.clone();
    let ipc_out = out;
    let nav_proxy = proxy;
    let builder = shell_base_builder(
        layout,
        shell::INDEX_URL,
        false,
        true,
        #[cfg(windows)]
        chrome_context,
    )
    .with_ipc_handler(move |request| {
        if request.body().len() > MAX_IPC_MESSAGE_BYTES {
            return;
        }
        debug(|| format!("chrome ipc {}", request.body()));
        let Some(msg) = parse_chrome_ipc(request.body()) else {
            return;
        };
        match msg {
            ChromeIpc::ShellReady => {
                let _ = ipc_proxy.send_event(Message::ChromeReady);
            }
            ChromeIpc::Layout { top, bottom } => {
                let _ = ipc_proxy.send_event(Message::ChromeLayout { top, bottom });
            }
            ChromeIpc::Focus { focus } => {
                let _ = ipc_proxy.send_event(Message::ChromeFocus(focus));
            }
            ChromeIpc::ShellInternal { kind } => {
                let _ = ipc_proxy.send_event(Message::ChromeInternal(kind));
            }
            ChromeIpc::BridgeEvent { event } => {
                let _ = ipc_proxy.send_event(Message::BridgeEvent(event));
            }
            ChromeIpc::Shell { event } => {
                ipc_out.send(HelperEvent::Shell { event });
            }
        }
    })
    .with_navigation_handler(move |url| {
        let allowed = chrome_navigation_allowed(&url);
        if allowed {
            let _ = nav_proxy.send_event(Message::ChromeNavigated);
        }
        allowed
    });
    containers.build_chrome(window, builder)
}

pub fn build_overlay_webview(
    window: &Window,
    containers: &PlatformContainers,
    layout: &WindowLayout,
    proxy: EventLoopProxy<Message>,
    out: Output,
    #[cfg(windows)] chrome_context: &mut WebContext,
) -> wry::Result<WebView> {
    let ipc_proxy = proxy.clone();
    let ipc_out = out;
    let nav_proxy = proxy;
    let builder = shell_base_builder(
        layout,
        shell::OVERLAY_URL,
        true,
        false,
        #[cfg(windows)]
        chrome_context,
    )
    .with_ipc_handler(move |request| {
        if request.body().len() > MAX_IPC_MESSAGE_BYTES {
            return;
        }
        debug(|| format!("overlay ipc {}", request.body()));
        let Some(msg) = parse_overlay_ipc(request.body()) else {
            return;
        };
        match msg {
            OverlayIpc::ShellReady => {
                let _ = ipc_proxy.send_event(Message::OverlayReady);
            }
            OverlayIpc::Overlay { stage } => {
                let _ = ipc_proxy.send_event(Message::OverlayStage(stage));
            }
            OverlayIpc::ShellInternal {
                kind: OverlayInternalKind::Reload,
            } => {
                let _ = ipc_proxy.send_event(Message::ChromeInternal(ChromeInternalKind::Reload));
            }
            OverlayIpc::BridgeEvent { event } => {
                let _ = ipc_proxy.send_event(Message::BridgeEvent(event));
            }
            OverlayIpc::Shell { event } => {
                ipc_out.send(HelperEvent::Shell { event });
            }
        }
    })
    .with_navigation_handler(move |url| {
        let allowed = overlay_navigation_allowed(&url);
        if allowed {
            let _ = nav_proxy.send_event(Message::OverlayNavigated);
        }
        allowed
    });
    containers.build_overlay(window, builder)
}

pub fn build_bot_webview(
    window: &Window,
    containers: &PlatformContainers,
    layout: &WindowLayout,
    options: &Options,
    bot_context: &mut WebContext,
    proxy: EventLoopProxy<Message>,
) -> wry::Result<WebView> {
    let ipc_token = new_ipc_token();
    let ipc_token_check = ipc_token.clone();
    let ipc_proxy = proxy.clone();
    let load_proxy = proxy.clone();
    let nav_proxy = proxy.clone();
    let win_proxy = proxy;
    let builder = WebViewBuilder::new_with_web_context(bot_context)
        .with_visible(false)
        .with_bounds(layout.bot_rect())
        .with_initialization_script(init_script(&ipc_token))
        .with_ipc_handler(move |request| {
            if request.body().len() > MAX_IPC_MESSAGE_BYTES {
                return;
            }
            debug(|| format!("bot ipc {} bytes", request.body().len()));
            if let Some(msg) = parse_bot_ipc(request.body(), &ipc_token_check) {
                let _ = ipc_proxy.send_event(Message::BotBridge(msg));
            }
        })
        .with_on_page_load_handler(move |event, url| match event {
            PageLoadEvent::Started => {
                let _ = load_proxy.send_event(Message::BotLoadStarted(url));
            }
            PageLoadEvent::Finished => {
                // On Windows, `windows_hook` handles `NavigationCompleted` directly
                // after inspecting `IsSuccess`/`HttpStatusCode` so finished and
                // failed loads never arrive out of order.
                #[cfg(not(windows))]
                {
                    let _ = load_proxy.send_event(Message::BotLoadFinished(url));
                }
                #[cfg(windows)]
                let _ = url;
            }
        })
        .with_navigation_handler(move |url| {
            debug(|| format!("bot navigate {url}"));
            if bot_navigation_allowed(&url) {
                true
            } else {
                let _ = nav_proxy.send_event(Message::BotOpenExternal(url));
                false
            }
        })
        .with_new_window_req_handler(move |url, _| {
            let _ = win_proxy.send_event(Message::BotOpenExternal(url));
            NewWindowResponse::Deny
        })
        // Block downloads silently (matching the previous `<iframe sandbox>` without
        // `allow-downloads`) so drive-by attachments never spawn the external browser.
        .with_download_started_handler(|_, _| false)
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_devtools(false)
        .with_hotkeys_zoom(false)
        .with_back_forward_navigation_gestures(false)
        .with_general_autofill_enabled(false);
    #[cfg(target_os = "macos")]
    let builder = match options.data_id {
        // WKWebView keeps cookies and storage per data-store identifier
        // (macOS 14+); fall back to ephemeral storage instead of the default store.
        Some(id) => {
            use wry::WebViewBuilderExtDarwin;
            builder.with_data_store_identifier(id)
        }
        None => builder.with_incognito(true),
    };
    #[cfg(not(target_os = "macos"))]
    let _ = options;
    containers.build_bot(window, builder)
}
