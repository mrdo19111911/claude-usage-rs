// The pointer on a chart (chart.js mousemove): a line at the time it points to and, over
// everything, the tooltip with the figure in force then or where the pace leads. Shown at
// once, as on the page (not after the 500 ms rest of a title tooltip).

use super::*;

// The hover line's grey (#777).
const CROSS: u32 = rgb(0x77, 0x77, 0x77);

// With the pointer in `r` (the chart's box), the line and the tooltip.
pub(super) fn hover(f: &mut Frame, r: Rect, pen: &Pen, c: &Chart, col: u32) {
    let Some((mx, _)) = f.mouse.filter(|_| f.hover(r)) else { return };
    let Some((cx, tip)) = pick(c, (mx as f32 - pen.l) / pen.s) else { return };
    pen.rule(f, (cx, PAD_T), (cx, c.g.y(0.0)), (CROSS, 255), 1.0, Stroke::Solid);
    let [head, say] = tip_text(c, &tip);
    // .tip: padding 9px each side, 1px border; the key 10px wide with 5px after it.
    let w = f.text_w(&head, TIP).max(f.px(15) + f.text_w(&say, TIP)) + f.px(20);
    // chart.js: 14px right of the pointer, kept 6px inside the pane; 4px under its top.
    let x = (mx + f.px(14)).min(r.r - w - f.px(6));
    let lines = vec![vec![Span::Text(head, TIP, MUTE)], vec![Span::Swatch(col), Span::Text(say, TIP, INK)]];
    f.tooltip(x, r.t + f.px(4), lines);
}
