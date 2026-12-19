// The local web server: one function per request.

use crate::*;

// ---------- HTTP ----------
pub(crate) fn handle(app: &Arc<App>, mut rq: tiny_http::Request) {
    let method = rq.method().as_str().to_string();
    let url = rq.url().to_string();
    let path = url.split('?').next().unwrap_or("").to_string();
    // Claude Code (cgemini): its own checks (a token), its own answers (streamed).
    if path.starts_with("/v1/") {
        return gemini::serve(app, rq);
    }
    let mut body = String::new();
    // No request of the page's is near 1 MB: more is not read.
    let _ = std::io::Read::read_to_string(&mut std::io::Read::take(rq.as_reader(), 1 << 20), &mut body);
    let body: Value = serde_json::from_str(&body).unwrap_or(json!({}));
    let from_page = rq.headers().iter().any(|h| h.field.equiv("X-CUD") && h.value.as_str() == "1");
    // Only this machine's own names: a page that points its own domain at 127.0.0.1
    // (DNS rebinding) would otherwise count as the page itself.
    let host_ok = rq.headers().iter().find(|h| h.field.equiv("Host")).is_some_and(|h| {
        let host = h.value.as_str();
        host == format!("127.0.0.1:{}", app.port) || host == format!("localhost:{}", app.port)
    });

    if let (true, "GET", Some(png)) = (host_ok, method.as_str(), web::image(&path)) {
        let resp = tiny_http::Response::from_data(png)
            .with_header(tiny_http::Header::from_bytes("Content-Type", "image/png").unwrap());
        let _ = rq.respond(resp);
        return;
    }
    // A download (Content-Disposition): a GET, so a plain link on the page works.
    if host_ok && method == "GET" && path == "/api/usage-log/export" {
        return usage_export::respond(app, rq);
    }
    let result: Result<(u16, String, &str), String> = (|| {
        if !host_ok {
            return Ok((403, r#"{"error":"forbidden host"}"#.into(), "application/json"));
        }
        if method == "GET" {
            if let Some((text, ctype)) = web::asset(&path) {
                return Ok((200, text.to_string(), ctype));
            }
        }
        if method == "GET" && path == "/api/state" {
            return Ok((200, app.public_state(), "application/json"));
        }
        // The sign-in page sends the browser back here; the state it carries is the check.
        if method == "GET" && path == "/callback" {
            let (ok, msg) = match app.finish_login(&url) {
                Ok(m) => (true, m),
                Err(e) => (false, e),
            };
            if ok {
                let a = app.clone();
                thread::spawn(move || a.poll_all(false));
            }
            return Ok((200, login_page(ok, &msg, app.port), "text/html; charset=utf-8"));
        }
        // Only accept writes from the page itself (blocks cross-site form posts).
        if method != "GET" && !from_page {
            return Ok((403, r#"{"error":"forbidden"}"#.into(), "application/json"));
        }
        route::route(app, &method, &path, &body)
    })();
    if method != "GET" { app.changed() } // a write with no save: a Desktop switch started

    let (code, text, ctype) = result.unwrap_or_else(|e| (400, json!({ "error": e }).to_string(), "application/json"));
    let resp = tiny_http::Response::from_string(text)
        .with_status_code(code)
        .with_header(tiny_http::Header::from_bytes("Content-Type", ctype).unwrap())
        .with_header(tiny_http::Header::from_bytes("Cache-Control", "no-store").unwrap());
    let _ = rq.respond(resp);
}

#[path = "server_route.rs"]
pub(crate) mod route;
