#![windows_subsystem = "windows"]

use http::{Method, Request, Response, StatusCode, header};
use http_range::HttpRange;
use rokugan_showdown::asset_path;
use std::{
    borrow::Cow,
    env,
    error::Error,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use wry::{
    NewWindowResponse, PermissionResponse, WebContext, WebViewBuilder, WebViewBuilderExtWindows,
};

const CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; connect-src 'self' blob: data:; media-src 'self' blob: data:; object-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'";
type Body = Cow<'static, [u8]>;

fn empty(status: StatusCode) -> Response<Body> {
    Response::builder()
        .status(status)
        .body(Cow::Borrowed(&[][..]))
        .unwrap()
}

fn serve(root: &Path, req: Request<Vec<u8>>) -> io::Result<Response<Body>> {
    let relative = match asset_path(req.method(), req.uri()) {
        Ok(path) => path,
        Err(status) => return Ok(empty(status)),
    };
    let path = root.join(relative).canonicalize()?;
    // A junction or symlink inside an extracted game must not expose other files.
    if !path.starts_with(root) || !path.is_file() {
        return Ok(empty(StatusCode::NOT_FOUND));
    }
    let mut file = File::open(&path)?;
    let size = file.metadata()?.len();
    let mut response = Response::builder()
        .header(
            header::CONTENT_TYPE,
            mime_guess::from_path(&path)
                .first_or_octet_stream()
                .as_ref(),
        )
        .header(header::CONTENT_SECURITY_POLICY, CSP)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::ACCEPT_RANGES, "bytes");
    let mut length = size;
    if let Some(range) = req.headers().get(header::RANGE) {
        let ranges = range
            .to_str()
            .ok()
            .and_then(|r| HttpRange::parse(r, size).ok());
        match ranges.as_deref() {
            Some([r]) if r.length > 0 => {
                file.seek(SeekFrom::Start(r.start))?;
                length = r.length;
                response = response.status(StatusCode::PARTIAL_CONTENT).header(
                    header::CONTENT_RANGE,
                    format!("bytes {}-{}/{size}", r.start, r.start + length - 1),
                );
            }
            _ => {
                return Ok(Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{size}"))
                    .body(Cow::Borrowed(&[][..]))
                    .unwrap());
            }
        }
    }
    let mut data = Vec::new();
    if req.method() != Method::HEAD {
        file.take(length).read_to_end(&mut data)?;
    }
    Ok(response
        .header(header::CONTENT_LENGTH, length)
        .body(Cow::Owned(data))
        .unwrap())
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let entry = match (args.next(), args.next()) {
        (None, None) => "index.html",
        (Some(arg), None) if arg == "--demo" => "demo.html",
        _ => return Err("Usage: Rokugan Showdown.exe [--demo]".into()),
    };
    let exe = env::current_exe()?;
    let root = exe
        .parent()
        .ok_or("Cannot locate executable folder")?
        .join("game");
    if !root.join(entry).is_file() {
        return Err(format!(
            "Missing game\\{entry}. Extract the entire ZIP before opening the game."
        )
        .into());
    }
    let root = fs::canonicalize(root)?;
    let profile = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?)
        .join("Rokugan Showdown")
        .join("WebView2");
    let mut context = WebContext::new(Some(profile));
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("Rokugan Showdown")
        .with_inner_size(LogicalSize::new(1280.0, 760.0))
        .with_min_inner_size(LogicalSize::new(800.0, 480.0))
        .build(&event_loop)?;
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_https_scheme(true)
        .with_devtools(false)
        .with_browser_accelerator_keys(false)
        .with_default_context_menus(false)
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_navigation_handler(|url| url.starts_with("https://showdown.game/"))
        .with_custom_protocol("showdown".into(), move |_, req| {
            match serve(&root, req) {
                Ok(response) => response,
                Err(e) if e.kind() == io::ErrorKind::NotFound => empty(StatusCode::NOT_FOUND),
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => empty(StatusCode::FORBIDDEN),
                Err(e) => { eprintln!("Cannot read game asset: {e}"); empty(StatusCode::INTERNAL_SERVER_ERROR) }
            }
        })
        .with_url(format!("showdown://game/{entry}"))
        .build(&window)
        .map_err(|e| format!("Cannot open WebView2. Install the Microsoft Edge WebView2 Evergreen Runtime (x64).\n\n{e}"))?;

    event_loop.run(move |event, _, flow| {
        let _keep_alive = (&window, &webview);
        *flow = if matches!(
            event,
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
        ) {
            ControlFlow::Exit
        } else {
            ControlFlow::Wait
        };
    })
}

fn main() {
    if let Err(e) = run() {
        let title: Vec<_> = "Rokugan Showdown could not start\0"
            .encode_utf16()
            .collect();
        let msg: Vec<_> = format!("{e}\0").encode_utf16().collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                msg.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }

        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_head_and_media_ranges_without_full_file_bodies() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .canonicalize()
            .unwrap();
        let content = fs::read(root.join("Cargo.toml")).unwrap();
        let resource = "showdown://game/Cargo.toml";
        let head = serve(&root, Request::head(resource).body(vec![]).unwrap()).unwrap();
        assert_eq!(head.status(), StatusCode::OK);
        assert_eq!(
            head.headers()[header::CONTENT_LENGTH],
            content.len().to_string()
        );
        assert!(head.body().is_empty());
        let range = |value| {
            serve(
                &root,
                Request::get(resource)
                    .header(header::RANGE, value)
                    .body(vec![])
                    .unwrap(),
            )
            .unwrap()
        };
        let part = range("bytes=2-6");
        assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(part.body().as_ref(), &content[2..7]);
        assert_eq!(
            part.headers()[header::CONTENT_RANGE],
            format!("bytes 2-6/{}", content.len())
        );
        assert_eq!(
            range("bytes=9999999-").status(),
            StatusCode::RANGE_NOT_SATISFIABLE
        );
    }

    #[test]
    fn denies_non_game_paths_before_file_access() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .canonicalize()
            .unwrap();
        for uri in [
            "showdown://game/",
            "showdown://game/%2E%2E/file",
            "showdown://game/foo%00bar",
            "showdown://game/C%3A/file",
            "showdown://game/prefix%5Cfile",
        ] {
            let response = serve(&root, Request::get(uri).body(vec![]).unwrap()).unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{uri}");
        }
    }
}
