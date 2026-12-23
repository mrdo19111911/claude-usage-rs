use super::*;

// One px per character; a field is as wide as asked, a check 2, a swatch 1, a gap as given.
fn lay(spans: &[Span], width: i32) -> Vec<Vec<Piece>> {
    wrap(spans, width, |s, _| s.chars().count() as i32, |sp| match sp {
        Span::Field(_, _, w) => *w,
        Span::Check(..) => 2,
        Span::Swatch(_) => 1,
        Span::Gap(g) => *g,
        _ => 0,
    })
}

// Each line as text, boxes as [F] [C] [S], each piece at its x: "0:aaa bbb|8:[F]".
fn show(spans: &[Span], width: i32) -> Vec<String> {
    lay(spans, width)
        .iter()
        .map(|l| {
            let p: Vec<String> = l
                .iter()
                .map(|p| {
                    let s = match &spans[p.span] {
                        Span::Text(t, ..) | Span::Link(t, ..) => t[p.from..p.to].to_string(),
                        Span::Field(..) => "[F]".into(),
                        Span::Check(..) => "[C]".into(),
                        _ => "[S]".into(),
                    };
                    format!("{}:{s}", p.x)
                })
                .collect();
            p.join("|")
        })
        .collect()
}

fn t(s: &str) -> Span {
    Span::Text(s.into(), BODY, INK)
}

#[test]
fn wraps_at_spaces_and_drops_the_space_at_the_break() {
    assert_eq!(show(&[t("aaa bbb ccc")], 7), ["0:aaa bbb", "0:ccc"]);
    assert_eq!(show(&[t("aaa bbb ccc")], 11), ["0:aaa bbb ccc"]);
    // Leading and doubled spaces at a break vanish.
    assert_eq!(show(&[t(" aaa  bbb")], 4), ["0:aaa", "0:bbb"]);
}

#[test]
fn same_span_text_is_one_piece_with_its_width() {
    let l = lay(&[t("ab cd")], 10);
    assert_eq!(l, vec![vec![Piece { span: 0, from: 0, to: 5, x: 0, w: 5 }]]);
}

#[test]
fn a_word_longer_than_the_line_is_cut() {
    assert_eq!(show(&[t("abcdefghij")], 4), ["0:abcd", "0:efgh", "0:ij"]);
    // After other words it starts a line of its own, then goes on below.
    assert_eq!(show(&[t("ab cdefghij")], 5), ["0:ab", "0:cdefg", "0:hij"]);
    // Even one character too wide still goes (no endless loop).
    assert_eq!(show(&[t("abc")], 0), ["0:a", "0:b", "0:c"]);
}

#[test]
fn text_with_no_space_between_spans_stays_together() {
    let s = [t("aa "), t("bb"), t(".")];
    assert_eq!(show(&s, 5), ["0:aa", "0:bb|2:."]);
    assert_eq!(show(&s, 6), ["0:aa|3:bb|5:."]);
}

#[test]
fn breaks_end_lines_and_two_make_an_empty_one() {
    assert_eq!(show(&[t("a"), Span::Break, t("b")], 10), ["0:a", "0:b"]);
    assert_eq!(show(&[t("a"), Span::Break, Span::Break, t("b")], 10), ["0:a", "", "0:b"]);
    // A last break adds no line.
    assert_eq!(show(&[t("a"), Span::Break], 10), ["0:a"]);
    assert!(lay(&[], 10).is_empty());
}

#[test]
fn fields_and_checks_are_unbreakable_boxes() {
    let f = Span::Field(FieldId::Setting("x"), "5".into(), 5);
    let s = [t("every "), f.clone(), t(" min")];
    assert_eq!(show(&s, 20), ["0:every|6:[F]|12:min"]);
    assert_eq!(show(&s, 10), ["0:every", "0:[F]|6:min"]);
    // A box wider than the line still goes, alone.
    assert_eq!(show(&[t("ab"), Span::Field(FieldId::Setting("x"), "".into(), 30)], 10), ["0:ab", "0:[F]"]);
    let c = Span::Check(true, Target::None);
    assert_eq!(show(&[c.clone(), t(" Auto-switch")], 20), ["0:[C]|3:Auto-switch"]);
    assert_eq!(show(&[c, t(" Auto-switch")], 8), ["0:[C]", "0:Auto-swi", "0:tch"]);
}

#[test]
fn gaps_space_and_break_but_stay_at_a_start() {
    let s = [Span::Gap(3), Span::Swatch(0), Span::Gap(2), t("ab")];
    assert_eq!(show(&s, 20), ["3:[S]|6:ab"]);
    assert_eq!(show(&s, 5), ["3:[S]", "0:ab"]);
}
