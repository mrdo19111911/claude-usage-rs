// The state JSON's smaller parts (data.rs): events, updates, Gemini, the usage log.

use serde::Deserialize;

#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Event {
    pub(crate) t: i64,
    pub(crate) msg: String,
}

// "idle", "checking", "upToDate", "available", "downloading", "installing", "error".
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Update {
    pub(crate) status: String,
    pub(crate) latest: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) checked_at: Option<i64>,
    pub(crate) error: Option<String>,
}

// A saved Gemini key (never the key itself): its model, quick model, the key's models.
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Gemini {
    pub(crate) key_end: String,
    pub(crate) model: String,
    pub(crate) fast_model: Option<String>,
    pub(crate) models: Vec<String>,
    pub(crate) command: String,
}

// The Gemini guide's clipboard watch: "waiting", "checking", "error".
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct GeminiWatch {
    pub(crate) state: String,
    pub(crate) error: Option<String>,
    pub(crate) until: i64,
}

#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct UsageLog {
    pub(crate) lines: i64,
    pub(crate) since: Option<i64>,
    pub(crate) bytes: i64,
}
