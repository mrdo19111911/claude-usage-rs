// "In use now" (index.html's first card, sides.js renderSides): the Claude Code and the
// Claude Desktop panels side by side (.sides: gap 14px, 14px down; one column under 760px),
// or one panel across both when the two apps use one account ("Both").

use super::*;

pub(super) fn part(f: &mut Frame, m: &DashModel, ui: &UiState, y: i32) -> i32 {
    section(f, y, false, |f, l, r, y| {
        let y = f.heading(l, y, say::IN_USE_NOW);
        let sub = [Span::Text(say::IN_USE_SUB.into(), NOTE, MUTE)];
        let y = f.flow(l, y + f.px(6), r - l, &sub, 1.45) + f.px(14);
        both_sides(f, m, ui, l, r, y)
    })
}

// The menu's first line (what the page's select shows); None: nowhere to switch to.
fn first(k: MenuKind, m: &DashModel) -> Option<String> {
    crate::tray::dash::model::menu(k, m).into_iter().next().map(|i| i.label)
}

fn both_sides<'a>(f: &mut Frame, m: &'a DashModel, ui: &UiState, l: i32, r: i32, y: i32) -> i32 {
    let p = panels(m);
    // sideBody: the charts of an account with figures (not in table view), else the bars.
    let table = ui.is_open("table");
    let charts = |a: Option<&'a Acct>| a.and_then(|a| a.usage.as_ref().filter(|_| !table).map(|u| (a, u)));
    let code_ctl = |tag| Ctl { tag, note: code_note(m), menu: MenuKind::SwitchCli, first: first(MenuKind::SwitchCli, m), busy: false };
    let desk_ctl = |tag| {
        let first = if p.found { first(MenuKind::SwitchDesk, m) } else { None };
        Ctl { tag, note: desk_note(m), menu: MenuKind::SwitchDesk, first, busy: !p.found || m.desktop.switching }
    };
    let code_tag = (say::CODE, CODE_C);
    let desk_tag = (say::DESK, DESK_C);
    let cur_use = p.cur.and_then(|a| a.usage.as_ref());
    if p.same {
        let ctls = [code_ctl(Some(code_tag)), desk_ctl(Some(desk_tag))];
        let s = SidePanel { tags: &[code_tag, desk_tag], sub: say::BOTH_SUB, email: p.cur.map(|a| a.email.clone()), charts: charts(p.cur), bars: cur_use, ctls: &ctls };
        return panel(f, m, ui, &s, l, r, y, None);
    }
    let cc = [code_ctl(None)];
    let code = SidePanel { tags: &[code_tag], sub: say::CODE_SUB, email: p.cur.map(|a| a.email.clone()), charts: charts(p.cur), bars: cur_use, ctls: &cc };
    let dc = [desk_ctl(None)];
    let desk = SidePanel {
        tags: &[desk_tag],
        sub: say::DESK_SUB,
        email: p.dcur.map(desk_name),
        charts: charts(p.da),
        bars: p.dcur.and_then(|d| d.usage.as_ref()),
        ctls: &dc,
    };
    let gap = f.px(14);
    if narrow(f) {
        let b = panel(f, m, ui, &code, l, r, y, None);
        return panel(f, m, ui, &desk, l, r, b + gap, None);
    }
    // One grid row: both panels as tall as the taller.
    let mid = l + (r - l - gap) / 2;
    let h1 = f.measure(|f| panel(f, m, ui, &code, l, mid, y, None)) - y;
    let h2 = f.measure(|f| panel(f, m, ui, &desk, mid + gap, r, y, None)) - y;
    let h = Some(h1.max(h2));
    panel(f, m, ui, &code, l, mid, y, h);
    panel(f, m, ui, &desk, mid + gap, r, y, h)
}
