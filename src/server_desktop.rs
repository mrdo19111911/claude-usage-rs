// The page's requests about one saved Claude Desktop account: /api/desktop/<uuid>/<what>
// (server.rs hands them here).

use crate::*;

type Answer = (u16, String, &'static str);

fn not_found() -> Answer {
    (404, r#"{"error":"not found"}"#.into(), "application/json")
}

/// Ok(None): done, the page gets the state back; Ok(Some): this answer instead.
pub(super) fn answer(app: &Arc<App>, method: &str, path: &str, body: &Value) -> Result<Option<Answer>, String> {
    let parts: Vec<&str> = path.trim_start_matches("/api/desktop/").split('/').collect();
    let uuid = parts[0];
    if !desktop::valid_account_id(uuid) {
        return Ok(Some(not_found()));
    }
    let wrong = crate::switch::text::SOMETHING_WRONG;
    match (method, parts.get(1).copied()) {
        ("POST", Some("switch")) => app.start_desktop_switch(Some(uuid.to_string()))?,
        ("POST", Some("auto")) => app.set_desktop_auto(uuid, body["enabled"].as_bool().ok_or(wrong)?)?,
        // ✎ on its card (docs/specs/desktop-names.md): "" goes back to the automatic name.
        ("POST", Some("name")) => app.set_desktop_label(uuid, body["label"].as_str().ok_or(wrong)?)?,
        ("DELETE", None) => {
            // Not the real saved sign-ins from the demo, nor under a running switch.
            if app.demo || app.switching.load(Ordering::SeqCst) {
                return Err("Claude Desktop is switching accounts; try again when it is done.".into());
            }
            if app.desktop_dir.as_deref().and_then(desktop::signed_in).as_deref() == Some(uuid) {
                return Err("Claude Desktop is signed in to this account now; switch away first".into());
            }
            app.desktop_store.forget(uuid)?;
            let mut st = app.st.lock().unwrap();
            st.desktop.retain(|d| d.uuid != uuid);
            app.log(&mut st, "Claude Desktop: removed a saved account".into());
            app.save(&st);
        }
        _ => return Ok(Some(not_found())),
    }
    Ok(None)
}
