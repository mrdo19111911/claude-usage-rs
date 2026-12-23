// One card per account (docs/specs/account-cards.md): the "Usage over time" section is
// gone; each card holds its two logins as equal peers, its 5-hour and weekly charts over
// their windows, and its bars.

use super::asset;

fn page() -> &'static str {
    asset("/").unwrap().0
}

fn js(name: &str) -> &'static str {
    asset(&format!("/js/{name}")).unwrap_or_else(|| panic!("{name} served")).0
}

#[test]
fn one_section_of_cards_replaces_the_chart_and_the_two_lists() {
    let p = page();
    let accts = p.find("id=\"accts\"").expect("the Claude accounts section");
    assert!(p.find("id=\"cards\"").expect("the cards") > accts);
    for gone in ["Usage over time", "id=\"chart\"", "id=\"range\"", "id=\"cliRows\"", "id=\"deskRows\""] {
        assert!(!p.contains(gone), "{gone} is gone");
    }
    for gone in ["list_cli.js", "list_desk.js"] {
        assert!(!p.contains(gone), "{gone} not loaded");
        assert!(asset(&format!("/js/{gone}")).is_none(), "{gone} not served");
    }
    let (chart, card, main) = (p.find("js/chart.js").unwrap(), p.find("js/card.js").unwrap(), p.find("js/main.js").unwrap());
    assert!(chart < card && card < main, "chart.js, then card.js, then main.js");
}

#[test]
fn the_two_logins_are_equal_peers() {
    let c = js("card.js");
    // One function draws both, so they share size, layout and parts.
    let f = c.find("function login(").expect("one login() for both");
    let calls = c.matches("login('code'").count() + c.matches("login('desk'").count();
    assert_eq!(calls, 2, "called once for Claude CLI, once for Claude Desktop");
    let body = &c[f..f + c[f..].find("\n}").unwrap()];
    for part in ["class=\"login ", "class=\"switch\"", "✓ In use"] {
        assert!(body.contains(part), "login() draws {part}");
    }
    let css = asset("/style.css").unwrap().0;
    assert!(css.contains(".logins { display: grid; grid-template-columns: 1fr 1fr"), "two equal columns");
}

#[test]
fn every_account_action_is_on_the_card() {
    let c = js("card.js");
    for a in ["data-activate", "data-signin", "data-dswitch", "data-dfirst", "data-toggle", "data-dauto", "data-remove", "data-dremove", "d.auto"] {
        assert!(c.contains(a), "card.js has {a}");
    }
    let m = js("main.js");
    assert!(m.contains("e.target.dataset.dauto"), "the Desktop switch is wired");
    assert!(m.contains("/api/desktop/${uuid}/auto"), "it posts to the Desktop auto route");
}

#[test]
fn each_chart_spans_its_window_up_to_the_reset() {
    let c = js("chart.js");
    for s in ["5 * H", "7 * 24 * H", "resetsAt - span", "getDate()", "steady use", "now", "Tracked since", "weekThreshold"] {
        assert!(c.contains(s), "chart.js has {s}");
    }
}

#[test]
fn a_window_whose_reset_passed_shows_zero() {
    let b = asset("/js/base.js").unwrap().0;
    assert!(b.contains("function effWin(w)") && b.contains("w = effWin(w);"), "bars use the effective %");
    assert!(js("chart.js").contains("effWin(week ? a.usage.week : a.usage.five)"), "charts too");
}

#[test]
fn cards_sit_two_to_a_row_on_a_wide_screen() {
    let css = asset("/style.css").unwrap().0;
    assert!(css.contains("#cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 500px), 1fr))"), "two columns, one on a phone");
    // A chart half as wide keeps its text readable: a smaller drawing, not a scaled one.
    let c = js("chart.js");
    assert!(c.contains("function winChart(a, k, now, W = 300)") && c.contains("const Ht = 104"), "compact chart");
}

#[test]
fn ticks_have_faint_columns_and_now_is_a_red_dashed_line() {
    let c = js("chart.js");
    assert!(c.contains("y1=\"${T}\" y2=\"${y(0)}\" stroke=\"var(--grid)\""), "a faint column at each tick");
    assert!(c.contains("stroke=\"var(--red)\" stroke-dasharray=\"4 3\""), "now: red, dashed");
}

#[test]
fn plan_status_and_checks_sit_on_the_right_of_the_email() {
    let c = js("card.js");
    let w = c.find("function who(").unwrap();
    let body = &c[w..w + c[w..].find("\n}").unwrap()];
    let (l, r) = (body.find("class=\"who-l\"").expect("left: email"), body.find("class=\"who-r\"").expect("right: plan, state, checks"));
    assert!(l < r && body[r..].contains("checkLine(a)") && body[r..].contains("a.plan"));
    assert!(asset("/style.css").unwrap().0.contains(".who-r { text-align: right;"));
}

#[test]
fn the_reset_is_a_green_line_with_its_time_under_the_axis() {
    let c = js("chart.js");
    // A known reset: a green line at the window's end, "reset" on top, its time below.
    assert!(c.contains("const rx = x(end)"), "the reset sits at the window's end");
    assert!(c.contains("x1=\"${rx}\" x2=\"${rx}\" y1=\"${T - 4}\" y2=\"${y(0)}\" stroke=\"var(--green)\" stroke-width=\"2\""), "a green line");
    assert!(c.contains(">reset</text>"), "labelled reset");
    assert!(c.contains("const rlab = week ? `${day(end)} ${hhmm(end)}` : hhmm(end)"), "its time under the axis");
    // A tick label that would sit under the reset's time is left out (its column stays).
    assert!(c.contains("x(t) < rx - rw"), "no tick label under the reset's");
}

#[test]
fn the_5_hour_chart_shows_the_pace_of_the_last_20_minutes() {
    // docs/specs/account-cards.md, "Pace line": least squares over the checks of the last
    // 20 min, the carried "now" figure left out; 5-hour chart only.
    let c = js("chart.js");
    assert!(c.contains("const PACE_MS = 20 * 60000"), "20 minutes");
    assert!(c.contains("function pace(history, k, start, now)"), "a pace from the history");
    assert!(c.contains("p[0] >= Math.max(start, now - PACE_MS) && p[0] <= now"), "the window's checks of the last 20 min only");
    assert!(c.contains("if (pts.length < 2 || !d) return null"), "2 checks or more");
    assert!(c.contains("return s > 0 ? s : null"), "rising only");
    // Unchanged for the last 10 min: use has paused, the pace from before is stale.
    assert!(c.contains("FLAT_MS = 10 * 60000"));
    assert!(c.contains("if (flat.length >= 2 && flat.every(p => p[k] === flat[0][k])) return null"), "no line after 10 min unchanged");
    assert!(c.contains("if (!week && end > now && w.u < 100)"), "5-hour chart, a known reset, not yet full");
    assert!(c.contains("te < end ? `~${hhmm(te)}` : `~${Math.round(ue)}%`"), "a short label at its end");
    // Hover right of now: the expectation in full.
    assert!(c.contains("const f = c.proj && sx > c.x(c.proj.now) ? c.proj : null"), "right of now");
    assert!(c.contains("`used up at ${hhmm(f.te)} (in ${inm})`"), "when the limit is expected");
    assert!(c.contains("`about ${Math.round(f.ue)}% used when it resets (${hhmm(f.end)})`"), "or the % at the reset");
}

#[test]
fn the_auto_switch_setting_says_which_app_each_threshold_is_for() {
    // Asked 2026-11-07: "Auto-switch at 95% 5-hour, 99% weekly" read as if Claude Desktop
    // moved there too, and the Desktop panel said auto-switch never changes it.
    let at = crate::switch::desktop_auto::DESKTOP_AT;
    let p = page();
    assert!(p.contains("Switch Claude Code when 5-hour use reaches <input type=\"number\" id=\"threshold\""), "the thresholds are Claude Code's");
    assert!(p.contains(&format!("Claude Desktop switches at {at}% of either")), "and Desktop's is said");
    let s = js("sides.js");
    assert!(s.contains(&format!("at {at}% (5-hour or weekly)")), "the Desktop panel says when");
    assert!(!s.contains("auto-switch never changes it"));
}

#[test]
fn the_in_use_now_panels_show_both_charts() {
    // docs/specs/account-cards.md, "Charts in In use now": the two panes of the card in
    // place of the bars; bars only with no history (Desktop-only account) or in table view.
    let s = js("sides.js");
    assert!(s.contains("function sideBody(a, u, now)"), "one body for both panels");
    assert!(s.contains("if (a && a.usage && !tableView) return `<div class=\"panes\">${pane(a, 1, now, W, 'sides')}${pane(a, 2, now, W, 'sides')}</div>`"), "5-hour and weekly charts");
    assert!(s.contains("return u ? usageBars(u) : ''"), "else the bars");
    assert!(s.contains("S.accounts.find(a => a.uuid && a.uuid === dcur.uuid)"), "Desktop's account: the CLI login with its uuid");
    assert!(s.contains("if (hovering || $('#sides').contains(document.activeElement)) return"), "no redraw under the pointer");
    let c = js("chart.js");
    assert!(c.contains("for (const root of [$('#cards'), $('#sides')])"), "hover on the panels' charts too");
    assert!(c.contains("root.querySelectorAll('.tip')"), "each place hides its own tooltips");
    // At phone width the switch menu's long options pushed the panel off the screen.
    let css = asset("/style.css").unwrap().0;
    assert!(css.contains(".side { min-width: 0;"), "a panel shrinks to its column");
}

#[test]
fn a_chart_drawn_in_both_places_keeps_its_own_geometry() {
    // docs/specs/account-cards.md, "Charts in In use now": the account in use is drawn in
    // its panel and on its card, at two widths; hover reads the one under the pointer.
    let card = js("card.js");
    assert!(card.contains("function pane(a, k, now, W, at = 'cards')"), "where it is drawn; the cards by default");
    assert!(card.contains("charts[`${at}${a.id}:${k}`] = c;"), "kept by place and account");
    assert!(!card.contains("charts = {}"), "drawing the cards does not drop the panels' charts");
    assert!(js("chart.js").contains("const c = charts[root.id + svg.dataset.key];"), "read by the place hovered");
}

#[test]
fn cards_at_100_go_last_after_desktop_only_ones() {
    let r = asset("/js/rows.js").unwrap().0;
    assert!(r.contains("some(w => effWin(w).u >= 100)"), "100% of either limit, a passed reset as 0");
    assert!(r.contains("rows.filter(r => !full(r)).concat(rows.filter(full))"), "full ones last, order kept");
}

#[test]
fn the_check_schedule_is_set_by_the_app_not_a_setting() {
    // docs/specs/check-schedule.md: no "check every N s" (pollSeconds) any more; help says the rule.
    assert!(!page().contains("pollSeconds") && !js("main.js").contains("pollSeconds") && !js("settings.js").contains("pollSeconds"));
    let help = asset("/help.html").unwrap().0;
    assert!(help.contains("every 15 minutes") && help.contains("checks every minute"), "help explains the schedule");
}
