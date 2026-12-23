// The tray's three hooks: the state its widget and dashboard window show, the switches the
// widget's buttons ask for, and the dashboard window's requests, as the page makes them.

use crate::*;

impl App {
    pub(crate) fn tray_hooks(self: &Arc<Self>) -> (tray::StateFn, tray::ActFn, tray::CallFn) {
        let (a, b, c) = (self.clone(), self.clone(), self.clone());
        let act = move |act: tray::Act| match act {
            tray::Act::Cli(id) => b.activate(&id, text::BY_YOU),
            tray::Act::Desktop(uuid) => b.start_desktop_switch(Some(uuid)),
            tray::Act::CheckUpdate => b.check_update(),
            tray::Act::InstallUpdate => b.install_update(),
        };
        let call = move |method: &str, path: &str, body: &Value| answer(&c, method, path, body);
        (Arc::new(move || a.public_state()), Arc::new(act), Arc::new(call))
    }
}

use super::text;

// One request of the dashboard window, as server.rs answers the page's (server_route.rs):
// the answer's body, or the error it says. Blocking (a switch asks Anthropic): never on
// the tray thread.
pub(crate) fn answer(app: &Arc<App>, method: &str, path: &str, body: &Value) -> Result<String, String> {
    let r = crate::server::route::route(app, method, path, body);
    if method != "GET" {
        app.changed();
    }
    match r {
        Ok((code, text, _)) if code < 300 => Ok(text),
        Ok((code, text, _)) => Err(error_of(&text).unwrap_or_else(|| format!("Error {code}"))),
        Err(e) => Err(e),
    }
}

// {"error": "..."} → its message.
fn error_of(text: &str) -> Option<String> {
    serde_json::from_str::<Value>(text).ok()?["error"].as_str().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_answer_gives_its_message() {
        assert_eq!(error_of(r#"{"error":"not found"}"#).as_deref(), Some("not found"));
        assert_eq!(error_of("{}"), None);
        assert_eq!(error_of("oops"), None);
    }
}
