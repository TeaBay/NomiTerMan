mod access;
mod agent;
mod config;
mod launch;
mod native;
mod pty;
mod tmux;
mod upload;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{body::Incoming, header, server::conn::http1, Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use std::{convert::Infallible, io, sync::Arc, time::Duration};
use tokio::{net::TcpListener, sync::Semaphore, time::timeout};

use access::Access;
use config::Config;
use pty::Size;
type Reply = Response<Full<Bytes>>;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Operation {
    List,
    Screen {
        id: String,
        history: usize,
        resize: Option<Size>,
    },
    Input {
        id: String,
        text: String,
    },
    End {
        session: pty::Session,
    },
    Create {
        folder: String,
        task: Option<String>,
        shared: bool,
        cols: u16,
        rows: u16,
    },
}

fn response(status: StatusCode, mime: &str, data: impl Into<Bytes>) -> Reply {
    Response::builder().status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "no-store")
        .header("content-security-policy", "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src blob:; frame-ancestors 'none'; form-action 'none'; base-uri 'none'; object-src 'none'")
        .header("x-frame-options", "DENY")
        .header("x-content-type-options", "nosniff")
        .header("cross-origin-resource-policy", "same-origin")
        .header("cross-origin-opener-policy", "same-origin")
        // `no-referrer` can turn the Origin of a same-origin POST into "null".
        .header("referrer-policy", "same-origin")
        .header("permissions-policy", "camera=(),microphone=(),geolocation=(),usb=(),payment=()")
        .body(Full::new(data.into())).unwrap()
}

fn json(status: StatusCode, data: impl Serialize) -> Reply {
    response(
        status,
        "application/json; charset=utf-8",
        serde_json::to_vec(&data).expect("JSON response"),
    )
}

fn problem(status: StatusCode, zh: &str, en: &str) -> Reply {
    json(status, serde_json::json!({"error":zh,"error_en":en}))
}

fn failure(err: io::Error) -> Reply {
    use io::ErrorKind::*;
    let (status, zh, en) = match err.kind() {
        NotFound => (
            StatusCode::GONE,
            "原本的工作階段已無法連線，請返回清單。",
            "This session is no longer available. Return to the session list.",
        ),
        InvalidInput => (
            StatusCode::BAD_REQUEST,
            "請檢查輸入內容和起始目錄。",
            "Check your input and starting folder.",
        ),
        PermissionDenied => (
            StatusCode::FORBIDDEN,
            "無法安全操作這個終端機。",
            "Nomi cannot access this terminal safely.",
        ),
        ResourceBusy => (
            StatusCode::CONFLICT,
            "終端機忙碌中，請稍後再試。",
            "The terminal is busy. Try again later.",
        ),
        TimedOut => (
            StatusCode::GATEWAY_TIMEOUT,
            "操作逾時，結果未確認。請先檢查工作階段，避免重複操作。",
            "Operation timed out. Check the session before trying again to avoid a duplicate action.",
        ),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            "暫時無法連線到終端機，請重新整理清單。",
            "The terminal is temporarily unavailable. Refresh the session list.",
        ),
    };
    problem(status, zh, en)
}

fn dispatch(settings: &Config, op: Operation, expires: u128) -> io::Result<Reply> {
    if native::now_ms() > expires {
        return Err(io::ErrorKind::TimedOut.into());
    }
    let ok = StatusCode::OK;
    let terminals = &settings.terminals;
    Ok(match op {
        Operation::List => {
            let root = &settings.workspace;
            let listing = launch::list(settings)?;
            let folders = launch::folders(root);
            json(
                ok,
                serde_json::json!({
                    "sessions": listing.sessions, "root": root,
                    "tasks": settings.task_agent.is_some(),
                    "folders_unavailable": folders.is_err(), "folders": folders.unwrap_or_default(),
                    "incomplete": listing.incomplete, "tmux_unavailable": listing.tmux_unavailable,
                }),
            )
        }
        Operation::Screen {
            id,
            history,
            resize,
        } => {
            let history = history.min(settings.scrollback);
            let mut frame = if settings.tmux && id.starts_with("tmux-") {
                tmux::screen(&id, history, settings.scrollback)?
            } else {
                terminals.screen(&id, history, resize, expires)?
            };
            // A worker may outlive a listener restart with a lower history limit.
            if frame.history > settings.scrollback {
                frame.discarded += frame.history - settings.scrollback;
                frame.history = settings.scrollback;
            }
            agent::identify(&mut frame.session);
            json(ok, frame)
        }
        Operation::Input { id, text } => {
            if text.is_empty() || text.len() > 8192 {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            if settings.tmux && id.starts_with("tmux-") {
                tmux::input(&id, &text, expires)?;
            } else {
                terminals.input(&id, &text, expires)?;
            }
            json(ok, serde_json::json!({"ok":true}))
        }
        Operation::End { session } => {
            let result = if settings.tmux && session.id.starts_with("tmux-") {
                tmux::end(&session, expires)
            } else {
                terminals.end(&session, expires)
            };
            match result {
                Err(e) if e.kind() == io::ErrorKind::ResourceBusy => problem(
                    StatusCode::CONFLICT,
                    "工作階段可能已變更。請重新選取並確認。",
                    "The session may have changed. Select it again and check the details.",
                ),
                other => {
                    other?;
                    json(ok, serde_json::json!({"ok":true}))
                }
            }
        }
        Operation::Create {
            folder,
            task,
            shared,
            cols,
            rows,
        } => match launch::create(
            settings,
            &folder,
            task.as_deref(),
            shared,
            cols,
            rows,
            expires,
        ) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => problem(
                StatusCode::BAD_REQUEST,
                "找不到啟動程式或起始目錄，請檢查設定。",
                "Launch program or starting directory not found. Check the settings.",
            ),
            result => json(ok, result?),
        },
    })
}

struct Web {
    settings: Config,
    access: Access,
    index: Bytes,
}

async fn serve(
    req: Request<Incoming>,
    web: Arc<Web>,
    uploading: &std::sync::atomic::AtomicBool,
) -> Result<Reply, Infallible> {
    if !web.access.allowed(&req) {
        let (zh, en) = if req.method() == Method::POST
            && req
                .headers()
                .get(header::ORIGIN)
                .is_none_or(|v| v == "null")
        {
            (
                "瀏覽器未提供網站來源。請用瀏覽器直接開啟 Nomi 網址，再重新載入。",
                "Your browser did not send the site origin. Open the Nomi URL directly in your browser and reload.",
            )
        } else if web.access.proxied() {
            (
                "拒絕存取。請確認使用已設定的 HTTPS 網址。",
                "Access denied. Make sure you are using the configured HTTPS URL.",
            )
        } else {
            (
                "請使用啟動 Nomi 時顯示的完整本機連結。",
                "Use the full local link shown when Nomi started.",
            )
        };
        return Ok(problem(StatusCode::FORBIDDEN, zh, en));
    }
    if req.method() == Method::GET {
        let (mime, data): (_, &'static [u8]) = match req.uri().path() {
            "/" => {
                return Ok(response(
                    StatusCode::OK,
                    "text/html; charset=utf-8",
                    web.index.clone(),
                ))
            }
            "/app.css" => ("text/css; charset=utf-8", include_bytes!("../web/app.css")),
            "/attachments.css" => (
                "text/css; charset=utf-8",
                include_bytes!("../web/attachments.css"),
            ),
            "/attachments.js" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../web/attachments.js"),
            ),
            "/app.js" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../web/app.js"),
            ),
            "/terminal.js" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../web/terminal.js"),
            ),
            "/favicon.ico" => {
                return Ok(response(
                    StatusCode::NO_CONTENT,
                    "image/x-icon",
                    Bytes::new(),
                ))
            }
            _ => {
                return Ok(problem(
                    StatusCode::NOT_FOUND,
                    "找不到頁面。",
                    "Page not found.",
                ))
            }
        };
        return Ok(response(StatusCode::OK, mime, data));
    }
    if req.uri().path() == "/upload" {
        uploading.store(true, std::sync::atomic::Ordering::Relaxed);
        return Ok(upload::receive(req).await);
    }
    let expires = native::now_ms() + 5000;
    let Ok(body) = Limited::new(req.into_body(), 65536).collect().await else {
        return Ok(problem(
            StatusCode::PAYLOAD_TOO_LARGE,
            "輸入內容過長。",
            "The input is too long.",
        ));
    };
    let Ok(op) = serde_json::from_slice(&body.to_bytes()) else {
        return Ok(problem(
            StatusCode::BAD_REQUEST,
            "請求格式不正確。",
            "Invalid request format.",
        ));
    };
    Ok(
        tokio::task::spawn_blocking(move || dispatch(&web.settings, op, expires))
            .await
            .unwrap_or_else(|_| Err(io::ErrorKind::Other.into()))
            .unwrap_or_else(failure),
    )
}

async fn listen(port: u16, settings: Config, access: Access) -> io::Result<()> {
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    let index = include_str!("../web/index.html").replace(
        "{{access}}",
        if access.proxied() { "proxy" } else { "direct" },
    );
    access.announce();
    let web = Arc::new(Web {
        settings,
        access,
        index: index.into(),
    });
    let capacity = Arc::new(Semaphore::new(32));
    loop {
        let (stream, peer) = match listener.accept().await {
            Ok(connection) => connection,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::ConnectionAborted
                ) =>
            {
                continue
            }
            Err(e)
                if matches!(
                    e.raw_os_error(),
                    Some(libc::EMFILE | libc::ENFILE | libc::ENOBUFS | libc::ENOMEM)
                ) =>
            {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
            Err(e) => return Err(e),
        };
        if peer.ip() != std::net::Ipv4Addr::LOCALHOST {
            continue;
        }
        let Ok(permit) = capacity.clone().try_acquire_owned() else {
            continue;
        };
        let web = web.clone();
        tokio::spawn(async move {
            let _permit = permit;
            if web.access.proxied()
                && !tokio::task::spawn_blocking(move || access::root_peer(peer.port(), port))
                    .await
                    .unwrap_or(false)
            {
                return;
            }
            let uploading = std::sync::atomic::AtomicBool::new(false);
            let connection = http1::Builder::new()
                .max_buf_size(32768)
                .keep_alive(false)
                .serve_connection(
                    TokioIo::new(stream),
                    hyper::service::service_fn(|req| serve(req, web.clone(), &uploading)),
                );
            // Only an authenticated transfer can extend the connection deadline.
            tokio::pin!(connection);
            if timeout(Duration::from_secs(20), &mut connection)
                .await
                .is_err()
                && uploading.load(std::sync::atomic::Ordering::Relaxed)
            {
                let _ = timeout(Duration::from_secs(160), connection).await;
            }
        });
    }
}

const USAGE: &str =
    "用法：nomi [--config 檔案] [--port 8453] [--proxy-origin https://主機] [-- 程式 [引數…]]
  只監聽 127.0.0.1，預設使用目前目錄與使用者的 shell。
  nomi -- bash       使用 Bash 開啟新的工作階段
  --proxy-origin        僅適用於由 root 執行、驗證存取權並設定 X-Forwarded-Host 的本機代理";

fn main() -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, USAGE);
    let mut args = std::env::args_os().skip(1).peekable();
    let mut port = None;
    let mut file = None;
    let mut proxy = None;
    let command = loop {
        let Some(arg) = args.next() else {
            break None;
        };
        match arg.to_str() {
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--pty-worker") => return native::worker(),
            Some("--config") if file.is_none() => file = Some(args.next().ok_or_else(invalid)?),
            Some("--port") if port.is_none() => {
                let value = args.next().ok_or_else(invalid)?;
                port = Some(
                    value
                        .to_str()
                        .and_then(|s| s.parse::<u16>().ok())
                        .filter(|p| *p != 0)
                        .ok_or_else(invalid)?,
                );
            }
            Some("--proxy-origin") if proxy.is_none() => {
                let value = args.next().ok_or_else(invalid)?;
                proxy = Some(config::proxy_origin(value.to_str().ok_or_else(invalid)?)?);
            }
            Some("--") if args.peek().is_some_and(|s| !s.is_empty()) => {
                let mut command: Vec<_> = args.collect();
                let program = std::path::Path::new(&command[0]);
                if program.is_relative()
                    && program.parent().is_some_and(|p| !p.as_os_str().is_empty())
                {
                    command[0] = program.canonicalize()?.into_os_string();
                }
                break Some(command);
            }
            _ => return Err(invalid()),
        }
    };
    let settings = match file {
        Some(path) => config::load(path.as_ref())?,
        None => config::Settings::default(),
    };
    if proxy.is_some() && settings.proxy_origin.is_some() {
        return Err(invalid());
    }
    let port = port.or(settings.port).unwrap_or(8453);
    let access = Access::new(port, proxy.as_deref().or(settings.proxy_origin.as_deref()))?;
    let settings = settings.build(port, command)?;
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(12)
        .enable_all()
        .build()?
        .block_on(listen(port, settings, access))
}
