// dash.rs glob-imports the tray, act, model, types and ui together: a model name that is
// also one of theirs is an error only where it is used. Use every one here, as dash sees it.
// Known: `menu` (the interface's name) is also the tray's menu.rs fn: call it model::menu.

use super::super::*;

#[test]
fn model_names_are_unique_in_the_dashboard() {
    let _: Option<(Civil, Eff, NameTone, Mark, ErrInfo, Row<'static>, MenuItem, Panels<'static>, Login, Bit, UpdBit)> = None;
    let _: Option<(DashModel, UseWin, Scoped, AcctUse, Acct, Desktop, DeskAcct, Prefs, Event, Update, Gemini, GeminiWatch, UsageLog)> = None;
    let _ = (civil, local_civil, local_offset, same_day, hhmm, time_left, reset_label, ago_text, weekday, month_day, day_month, clock_text, thousands, fixed1);
    let _ = (eff_win, name_tone, status, error_info, check_line, rows, summary);
    let _ = (desk_name, account_name, until_line, log_text, gem_free, diag, js_json);
    let _ = (request, confirm, setting_value, setting, field_limits, commit, usage_hint);
    let _ = (panels, add_buttons, code_note, desk_note, desk_wait, card_in_use, remove_act, name_tip, cli_login, desk_login);
    let _ = (bar_left, pane_left, pane_est, chip_tip, table_rows, table_time);
    let _ = (field_text, check_on, check_act, event_line, log_line, upd_line, upd_offer, upd_busy, upd_click, gem_all_free, gem_command, parse);
    let _ = super::menu;
    let _ = (ORANGE, UNTIL_TIP, SWITCH_KEYS, POLL_KEYS, SETTINGS_ROWS, SETTINGS_ADV_ROW, FIELDS, say::APP);
}
