use super::*;

#[test]
fn copy_says_copied_for_its_own_text_until_the_time() {
    let mut ui = UiState { now: 1_000, ..UiState::default() };
    assert_eq!(copy_label(&ui, "cgemini"), "Copy");
    ui.copied = Some(("cgemini".into(), 2_500));
    assert_eq!(copy_label(&ui, "cgemini"), "Copied");
    assert_eq!(copy_label(&ui, "other"), "Copy");
    ui.now = 2_500;
    assert_eq!(copy_label(&ui, "cgemini"), "Copy");
}
