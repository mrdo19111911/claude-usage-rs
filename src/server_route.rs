// What the page's API requests do (all but reading the state, the pages and the sign-in
// callback, which server.rs answers): shared by the HTTP server and the dashboard window,
// which calls it directly (tray::CallFn). The caller checks who asks and tells the tray.

use crate::*;

pub(crate) fn route(app: &Arc<App>, method: &str, path: &str, body: &Value) -> Result<(u16, String, &'static str), String> {
    if let Some(answer) = gemini::api(app, method, path, body) {
        return answer;
    }
    match (method, path) {
        ("POST", "/api/refresh") => {
            app.poll_all(true);
        }
        ("POST", "/api/exit") => {
            // After this answer has gone out.
            thread::spawn(|| {
                thread::sleep(Duration::from_millis(300));
                #[cfg(windows)]
                tray::request_exit();
                #[cfg(not(windows))]
                std::process::exit(0);
            });
            return Ok((200, "{}".into(), "application/json"));
        }
        ("POST", "/api/settings") => {
            let mut st = app.st.lock().unwrap();
            if let Some(v) = body["threshold"].as_f64() {
                st.settings.threshold = (v as i64).clamp(50, 100);
            }
            if let Some(v) = body["weekThreshold"].as_f64() {
                st.settings.week_threshold = (v as i64).clamp(50, 100);
            }
            let (others, mut r) = (st.settings.poll.poll_others, rng_for("others"));
            st.settings.poll.apply_json(body)?;
            let cfg = st.settings.poll.clone();
            if cfg.poll_others && !others {
                reschedule_parked(&mut st.accounts, now(), &cfg, &mut || r.next_u64());
            }
            let s = &mut st.settings;
            for (key, field) in [("autoSwitch", &mut s.auto_switch), ("autoUpdate", &mut s.auto_update), ("shareDesktopSessions", &mut s.share_desktop_sessions), ("useSoonestReset", &mut s.use_soonest_reset), ("renewDesktop", &mut s.renew_desktop), ("renewCli", &mut s.renew_cli), ("continueCut", &mut s.continue_cut)] {
                if let Some(v) = body[key].as_bool() {
                    *field = v;
                }
            }
            app.save(&st);
        }
        // Both reach GitHub (the install downloads a setup): in the background; the
        // page follows "update" in /api/state.
        ("POST", "/api/update/check") => {
            if app.begin_check() {
                let a = app.clone();
                thread::spawn(move || a.finish_check());
            }
        }
        ("POST", "/api/update/install") => {
            app.begin_install()?;
            let a = app.clone();
            thread::spawn(move || a.finish_install());
        }
        ("POST", "/api/login") => {
            let url = app.start_login(body["email"].as_str())?;
            return Ok((200, json!({ "url": url }).to_string(), "application/json"));
        }
        ("POST", "/api/desktop/add") => {
            app.start_desktop_switch(None)?;
            *app.desktop_expect.lock().unwrap() = body["email"].as_str().filter(|e| valid_email(e)).map(String::from);
        }
        _ if path.starts_with("/api/desktop/") => {
            if let Some(answer) = desktop_api::answer(app, method, path, body)? {
                return Ok(answer);
            }
        }
        _ => {
            let parts: Vec<&str> = path.trim_start_matches("/api/accounts/").split('/').collect();
            if !path.starts_with("/api/accounts/") || parts.is_empty() {
                return Ok((404, r#"{"error":"not found"}"#.into(), "application/json"));
            }
            let id = parts[0];
            // activate takes the lock itself, around a check with Anthropic.
            if method == "POST" && parts.get(1) == Some(&"activate") {
                app.activate(id, crate::switch::text::BY_YOU)?;
                return Ok((200, app.public_state(), "application/json"));
            }
            // "Check now" on a card: this account's usage now (check-now-button.md).
            if method == "POST" && parts.get(1) == Some(&"check") {
                app.poll_account(id, true);
                app.renew_cli(true); // only if Claude Code's own has run out (cli-renew.md)
                app.save(&app.st.lock().unwrap());
                return Ok((200, app.public_state(), "application/json"));
            }
            let mut st = app.st.lock().unwrap();
            let idx = st.accounts.iter().position(|a| a.id == id).ok_or(crate::switch::text::NOT_FOUND)?;
            match (method, parts.get(1).copied()) {
                ("POST", Some("toggle")) => {
                    st.accounts[idx].enabled = body["enabled"].as_bool().unwrap_or(true);
                    app.save(&st);
                }
                ("DELETE", None) => {
                    // Claude Code still holds it: it would come straight back as new.
                    if st.active_id.as_deref() == Some(id) {
                        return Err("Claude Code is signed in to this account now; switch to another first".into());
                    }
                    let a = st.accounts.remove(idx);
                    app.log(&mut st, format!("Removed {}", a.email));
                    app.save(&st);
                }
                _ => return Ok((404, r#"{"error":"not found"}"#.into(), "application/json")),
            }
        }
    }
    Ok((200, app.public_state(), "application/json"))
}

#[path = "server_desktop.rs"]
mod desktop_api;
