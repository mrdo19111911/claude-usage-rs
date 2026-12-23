use super::*;

#[test]
fn mix_blends_each_channel() {
    // style.css .login.here: the Claude Code colour at 9% over the card.
    assert_eq!(mix(CARD, CODE_C, 0.09), rgb(0x12, 0x21, 0x22));
    assert_eq!(mix(CARD, INK, 0.0), CARD);
    assert_eq!(mix(CARD, INK, 1.0), INK);
}

#[test]
fn rows_wrap_and_push_right() {
    let sz = [(50, 20), (50, 30), (40, 10)];
    let mut at = [(0, 0); 3];
    // All fit: the last sits at the right end, each centred on the row.
    let b = wrap_row(&sz, &mut at, 0, 200, 0, (10, 4), 2);
    assert_eq!(b, 30);
    assert_eq!(at, [(0, 5), (60, 0), (160, 10)]);
    // Too narrow for the last: it starts a row of its own, still at the right.
    let b = wrap_row(&sz, &mut at, 0, 115, 0, (10, 4), 2);
    assert_eq!(b, 30 + 4 + 10);
    assert_eq!(at[2], (75, 34));
}
