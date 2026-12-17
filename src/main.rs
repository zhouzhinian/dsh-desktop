//! DeepSeek Harness Desktop for Linux — Rust + WebKitGTK shell.
//!
//! This intentionally renders the *official* DSH Web UI instead of
//! reimplementing it: it starts `dsh web` on a stable loopback port, reads the
//! authenticated URL, and loads it into a native WebKitGTK window. The result
//! has the official sidebar, conversation, plugin market, terminals, previews,
//! file uploads, drag and drop, and IME behavior.

use std::{
    cell::RefCell,
    collections::VecDeque,
    env,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::{
        Arc, Mutex,
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result, anyhow, bail};
use gtk::prelude::*;
use gtk::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, DialogFlags, EventBox, Label,
    MessageDialog, MessageType, Orientation, Overlay, ReliefStyle, Revealer,
    RevealerTransitionType,
};
use webkit2gtk::{
    NavigationPolicyDecision, NavigationPolicyDecisionExt, PermissionRequestExt, PolicyDecisionExt,
    PolicyDecisionType, SettingsExt, URIRequestExt, WebView, WebViewExt,
};

const APP_ID: &str = "com.deepseek.harness.desktop";
const DEFAULT_PORT: u16 = 3180;
const START_TIMEOUT: Duration = Duration::from_secs(45);

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("dsh-desktop {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!(
            "DeepSeek Harness Desktop for Linux (Rust + WebKitGTK)\n\n用法: dsh-desktop\n\n环境变量:\n  DSH_DESKTOP_DSH       dsh 或 lib/bin.js 路径\n  DSH_DESKTOP_CWD       工作目录\n  DSH_WEB_PORT          本地 Web 端口（默认 3180）\n  DSH_HOME              DSH 数据目录（默认 ~/.dsh）\n  DSH_WEBKIT_INSPECTOR  设置后开启 WebKit Inspector"
        );
        return;
    }

    let (child, url) = match start_web_ui() {
        Ok(started) => started,
        Err(error) => {
            eprintln!("failed to start DeepSeek Harness Web UI: {error:#}");
            show_fatal(&format!(
                "无法启动 DeepSeek Harness。\n\n{error:#}\n\n请确认已安装 dsh，或设置 DSH_DESKTOP_DSH 指向 dsh 可执行文件 / lib/bin.js。"
            ));
        }
    };

    // Keep the server alive exactly as long as the window.
    let server = Rc::new(RefCell::new(Some(child)));
    let server_for_run = server.clone();
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| {
        let window = ApplicationWindow::builder()
            .application(app)
            .title("DeepSeek Harness")
            .default_width(1280)
            .default_height(820)
            .build();
        window.set_size_request(900, 600);
        // Borderless: the official Web UI provides the entire surface.
        window.set_decorated(false);

        install_titlebar_css();

        let view = WebView::new();
        configure_webview(&view);
        view.load_uri(&url);

        let overlay = Overlay::new();
        overlay.add(&view);

        // Hidden-by-default titlebar: the official UI owns the whole surface,
        // and moving the pointer to the top edge reveals native window
        // controls (and a drag handle) without taking layout space.
        let titlebar = build_titlebar(&window);
        let revealer = Revealer::new();
        revealer.set_transition_type(RevealerTransitionType::SlideDown);
        revealer.set_transition_duration(160);
        revealer.set_halign(Align::Fill);
        revealer.set_valign(Align::Start);
        revealer.add(&titlebar);
        overlay.add_overlay(&revealer);

        // Reveal the auto-hidden titlebar when the pointer reaches the top edge.
        // Watching motion on the WebView avoids placing an overlay strip above
        // the web content that would swallow clicks in the top few pixels.
        view.add_events(gtk::gdk::EventMask::POINTER_MOTION_MASK);
        {
            let revealer = revealer.clone();
            view.connect_motion_notify_event(move |_, event| {
                let (_, y) = event.position();
                if y <= 4.0 {
                    revealer.set_reveal_child(true);
                }
                glib::Propagation::Proceed
            });
        }
        {
            let revealer = revealer.clone();
            titlebar.connect_leave_notify_event(move |_, event| {
                // Crossing into a child widget (e.g. a titlebar button) also
                // emits LEAVE on the titlebar window with detail INFERIOR;
                // only hide when the pointer really left the titlebar.
                if event.detail() != gtk::gdk::NotifyType::Inferior {
                    revealer.set_reveal_child(false);
                }
                glib::Propagation::Proceed
            });
        }

        window.add(&overlay);
        window.show_all();
        revealer.set_reveal_child(false);
        view.grab_focus();

        let server = server.clone();
        window.connect_destroy(move |_| {
            if let Some(mut child) = server.borrow_mut().take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            gtk::main_quit();
        });
    });

    let code = app.run();
    if let Some(mut child) = server_for_run.borrow_mut().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    std::process::exit(code.value());
}

fn build_titlebar(window: &ApplicationWindow) -> EventBox {
    let bar = EventBox::new();
    bar.set_widget_name("dsh-titlebar");
    bar.set_size_request(-1, 36);
    bar.set_visible_window(true);

    let row = GtkBox::new(Orientation::Horizontal, 4);
    row.set_margin_start(10);
    row.set_margin_end(6);
    row.set_margin_top(3);
    row.set_margin_bottom(3);

    let title = Label::new(Some("DeepSeek Harness"));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    row.pack_start(&title, true, true, 0);

    let minimize = Button::with_label("–");
    minimize.set_relief(ReliefStyle::None);
    minimize.set_tooltip_text(Some("最小化"));
    let maximize = Button::with_label("□");
    maximize.set_relief(ReliefStyle::None);
    maximize.set_tooltip_text(Some("最大化"));
    let close = Button::with_label("×");
    close.set_relief(ReliefStyle::None);
    close.set_widget_name("dsh-close");
    close.set_tooltip_text(Some("关闭"));

    row.pack_end(&close, false, false, 0);
    row.pack_end(&maximize, false, false, 0);
    row.pack_end(&minimize, false, false, 0);
    bar.add(&row);

    {
        let window = window.clone();
        minimize.connect_clicked(move |_| window.iconify());
    }
    {
        let window = window.clone();
        maximize.connect_clicked(move |_| {
            if window.is_maximized() {
                window.unmaximize();
            } else {
                window.maximize();
            }
        });
    }
    {
        let window = window.clone();
        close.connect_clicked(move |_| window.close());
    }
    {
        let window = window.clone();
        bar.connect_button_press_event(move |_, event| {
            if event.button() == 1 {
                let (x, y) = event.root();
                window.begin_move_drag(1, x as i32, y as i32, event.time());
            }
            glib::Propagation::Proceed
        });
    }

    bar.show_all();
    bar
}

fn install_titlebar_css() {
    let provider = gtk::CssProvider::new();
    let _ = provider.load_from_data(
        br#"
        #dsh-titlebar {
            background-color: rgba(27, 27, 28, 0.96);
            border-bottom: 1px solid rgba(255, 255, 255, 0.08);
        }
        #dsh-titlebar label {
            color: #f9fafb;
            font-size: 12px;
            font-weight: 600;
        }
        #dsh-titlebar button {
            background: transparent;
            background-image: none;
            border: none;
            box-shadow: none;
            color: #cfd3d6;
            min-width: 28px;
            min-height: 28px;
            padding: 0;
            font-size: 15px;
        }
        #dsh-titlebar button:hover {
            background-color: rgba(255, 255, 255, 0.10);
            border-radius: 6px;
        }
        #dsh-titlebar button#dsh-close:hover {
            background-color: #e5484d;
            color: #ffffff;
        }
        "#,
    );
    if let Some(screen) = gtk::gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

#[allow(deprecated)]
fn configure_webview(view: &WebView) {
    if let Some(settings) = WebViewExt::settings(view) {
        settings.set_enable_javascript(true);
        settings.set_enable_webgl(true);
        settings.set_enable_developer_extras(env::var_os("DSH_WEBKIT_INSPECTOR").is_some());
        settings.set_javascript_can_open_windows_automatically(true);
    }

    // The official UI uses `target=_blank` and external links; send those to
    // the system browser instead of creating browser windows inside the app.
    view.connect_decide_policy(|_, decision, decision_type| {
        if decision_type == PolicyDecisionType::NavigationAction
            && let Some(navigation) = decision.downcast_ref::<NavigationPolicyDecision>()
            && let Some(request) = navigation.request()
            && let Some(uri) = request.uri()
            && is_external_uri(&uri)
        {
            open_external(&uri);
            decision.ignore();
            return true;
        }
        false
    });

    <WebView as WebViewExt>::connect_create(&view, |view, action| {
        if let Some(request) = action.request()
            && let Some(uri) = request.uri()
        {
            if is_internal_uri(&uri) {
                // Keep internal windows inside the app instead of passing them
                // to the system browser (which would also leak the token URL).
                if is_http_uri(&uri) {
                    view.load_uri(&uri);
                }
            } else {
                open_external(&uri);
            }
        }
        None
    });

    // Only grant permissions to the trusted local UI; external pages never
    // receive camera, microphone, notification or clipboard access.
    view.connect_permission_request(|view, request| {
        let trusted = view.uri().is_some_and(|uri| is_internal_uri(&uri));
        if trusted {
            request.allow();
        } else {
            request.deny();
        }
        true
    });

    view.connect_load_failed(|_, _, uri, error| {
        eprintln!("WebKit failed to load {uri}: {error}");
        false
    });
}

fn is_external_uri(uri: &str) -> bool {
    !is_internal_uri(uri)
}

fn is_internal_uri(uri: &str) -> bool {
    let Some((scheme, rest)) = split_scheme(uri) else {
        return false;
    };
    if scheme.eq_ignore_ascii_case("about")
        || scheme.eq_ignore_ascii_case("blob")
        || scheme.eq_ignore_ascii_case("data")
    {
        return true;
    }
    if !is_http_scheme(scheme) {
        return false;
    }
    let Some(authority) = rest.strip_prefix("//") else {
        return false;
    };
    let authority = authority.split(['/', '?', '#']).next().unwrap_or("");
    is_loopback_authority(authority)
}

fn is_http_uri(uri: &str) -> bool {
    split_scheme(uri).is_some_and(|(scheme, _)| is_http_scheme(scheme))
}

fn is_http_scheme(scheme: &str) -> bool {
    scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
}

fn split_scheme(uri: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = uri.split_once(':')?;
    let mut bytes = scheme.bytes();
    if !bytes.next()?.is_ascii_alphabetic() {
        return None;
    }
    if !bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')) {
        return None;
    }
    Some((scheme, rest))
}

fn is_loopback_authority(authority: &str) -> bool {
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = if let Some(after_bracket) = host_port.strip_prefix('[') {
        let Some(end) = after_bracket.find(']') else {
            return false;
        };
        let port_part = &after_bracket[end + 1..];
        if !port_part.is_empty()
            && !(port_part.starts_with(':')
                && port_part.len() > 1
                && port_part[1..].bytes().all(|b| b.is_ascii_digit()))
        {
            return false;
        }
        &host_port[..end + 2]
    } else if let Some((host, port)) = host_port.split_once(':') {
        if port.is_empty() || port.bytes().any(|b| !b.is_ascii_digit()) {
            return false;
        }
        host
    } else {
        host_port
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    host.parse::<std::net::IpAddr>()
        .is_ok_and(|addr| addr.is_loopback())
}

fn open_external(uri: &str) {
    if !is_openable_scheme(uri) {
        eprintln!("refusing to open URI with unsupported scheme: {uri}");
        return;
    }
    if let Err(error) = gio::AppInfo::launch_default_for_uri(uri, None::<&gio::AppLaunchContext>) {
        eprintln!("failed to open external URI {uri}: {error}");
    }
}

fn is_openable_scheme(uri: &str) -> bool {
    split_scheme(uri).is_some_and(|(scheme, _)| {
        is_http_scheme(scheme) || scheme.eq_ignore_ascii_case("mailto")
    })
}

fn show_fatal(message: &str) -> ! {
    if gtk::init().is_ok() {
        let dialog = MessageDialog::new(
            None::<&gtk::Window>,
            DialogFlags::MODAL,
            MessageType::Error,
            gtk::ButtonsType::Close,
            message,
        );
        dialog.set_title("DeepSeek Harness");
        dialog.run();
        unsafe { dialog.destroy() };
    }
    std::process::exit(1);
}

struct Started {
    child: Child,
    url: String,
}

fn start_web_ui() -> Result<(Child, String)> {
    let port = env::var("DSH_WEB_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);
    match start_once(port) {
        Ok(Started { child, url }) => Ok((child, url)),
        Err(error) if port != 0 => {
            eprintln!("port {port} failed ({error:#}); retrying on an ephemeral port");
            start_once(0).map(|Started { child, url }| (child, url))
        }
        Err(error) => Err(error),
    }
}

fn start_once(port: u16) -> Result<Started> {
    let (program, mut args) = locate_dsh()?;
    args.extend([
        "web".to_owned(),
        "--host".to_owned(),
        "127.0.0.1".to_owned(),
        "--port".to_owned(),
        port.to_string(),
        "--no-open".to_owned(),
    ]);

    let mut command = Command::new(&program);
    command
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0");
    if let Some(cwd) = env::var_os("DSH_DESKTOP_CWD") {
        command.current_dir(cwd);
    }

    let mut child = command
        .spawn()
        .with_context(|| format!("无法启动 {program} web：请确认 dsh 已安装"))?;
    let stdout = child.stdout.take().context("dsh web 没有 stdout")?;
    let stderr = child.stderr.take().context("dsh web 没有 stderr")?;

    let (tx, rx) = mpsc::channel::<Result<String>>();
    let err_tail = Arc::new(Mutex::new(VecDeque::new()));

    {
        let tx = tx.clone();
        thread::Builder::new()
            .name("dsh-web-stdout".into())
            .spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if let Some(url) = extract_url(&line) {
                        let _ = tx.send(Ok(url));
                    }
                }
                let _ = tx.send(Err(anyhow!("dsh web 在输出 URL 之前退出")));
            })
            .ok();
    }
    {
        let err_tail = err_tail.clone();
        thread::Builder::new()
            .name("dsh-web-stderr".into())
            .spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    eprintln!("dsh web: {line}");
                    if let Ok(mut tail) = err_tail.lock() {
                        tail.push_back(line);
                        while tail.len() > 20 {
                            tail.pop_front();
                        }
                    }
                }
            })
            .ok();
    }

    match rx.recv_timeout(START_TIMEOUT) {
        Ok(Ok(url)) => {
            eprintln!("DeepSeek Harness Web UI ready (port {})", port);
            Ok(Started { child, url })
        }
        Ok(Err(error)) => {
            let _ = child.kill();
            let _ = child.wait();
            let tail = err_tail
                .lock()
                .map(|tail| tail.iter().cloned().collect::<Vec<_>>().join("\n"))
                .unwrap_or_default();
            Err(if tail.is_empty() {
                error
            } else {
                anyhow!("{error}\n{tail}")
            })
        }
        Err(RecvTimeoutError::Timeout) => {
            let _ = child.kill();
            let _ = child.wait();
            bail!("等待 dsh web 启动超时（{} 秒）", START_TIMEOUT.as_secs());
        }
        Err(RecvTimeoutError::Disconnected) => {
            let _ = child.kill();
            let _ = child.wait();
            bail!("dsh web 进程提前退出");
        }
    }
}

fn extract_url(line: &str) -> Option<String> {
    let start = line.find("http://127.0.0.1:")?;
    let url = line[start..].trim();
    if url.contains("token=") {
        Some(url.to_owned())
    } else {
        None
    }
}

fn locate_dsh() -> Result<(String, Vec<String>)> {
    if let Some(raw) = env::var_os("DSH_DESKTOP_DSH") {
        let path = PathBuf::from(raw);
        if !path.exists() {
            bail!("DSH_DESKTOP_DSH 指向的文件不存在：{}", path.display());
        }
        return Ok(command_for(path));
    }

    if let Some(path) = find_in_path("dsh") {
        return Ok((path.to_string_lossy().into_owned(), Vec::new()));
    }

    if let Some(bin) = newest_npx_dsh() {
        return Ok(command_for(bin));
    }

    bail!(
        "找不到 dsh。请安装 DeepSeek Harness CLI，或设置 DSH_DESKTOP_DSH 指向 dsh（或 @deepseek-ai/dsh 的 lib/bin.js）。"
    )
}

fn command_for(path: PathBuf) -> (String, Vec<String>) {
    let is_js = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("js") || ext.eq_ignore_ascii_case("mjs"));
    if is_js {
        let node = env::var("DSH_DESKTOP_NODE").unwrap_or_else(|_| "node".into());
        (node, vec![path.to_string_lossy().into_owned()])
    } else {
        (path.to_string_lossy().into_owned(), Vec::new())
    }
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn newest_npx_dsh() -> Option<PathBuf> {
    let home = env::var_os("HOME")?;
    let npx_dir = PathBuf::from(home).join(".npm").join("_npx");
    let entries = std::fs::read_dir(npx_dir).ok()?;
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let bin = entry
            .path()
            .join("node_modules")
            .join("@deepseek-ai")
            .join("dsh")
            .join("lib")
            .join("bin.js");
        if !bin.is_file() {
            continue;
        }
        let modified = bin
            .metadata()
            .and_then(|metadata| metadata.modified())
            .unwrap_or(UNIX_EPOCH);
        if best.as_ref().is_none_or(|(time, _)| modified > *time) {
            best = Some((modified, bin));
        }
    }
    best.map(|(_, path)| path)
}

/// Kept for symmetry with the old launcher and for a quiet compiler when this
/// file is built on a target without GTK.
#[allow(dead_code)]
fn write_marker(_path: &str) {}
