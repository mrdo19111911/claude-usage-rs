// calc.rs's tests: the window's arithmetic.

use super::*;

fn field_at(id: FieldId, y: i32) -> FieldSpot {
    FieldSpot { id, r: Rect::xywh(100, y, 60, 30), text: "5".into() }
}

fn hit_at_rect(r: Rect) -> Hit {
    Hit { r, t: Target::None, tip: None }
}

#[test]
fn the_scroll_stays_inside_the_page() {
    assert_eq!(clamp_top(-50, 2000, 800), 0);
    assert_eq!(clamp_top(500, 2000, 800), 500);
    assert_eq!(clamp_top(1500, 2000, 800), 1200);
    // The page got shorter than the window: back to the top.
    assert_eq!(clamp_top(300, 600, 800), 0);
}

#[test]
fn scroll_bar_commands() {
    assert_eq!(bar_top(SB_LINEDOWN, 100, 40, 700, 0, 2000), 140);
    assert_eq!(bar_top(SB_LINEUP, 100, 40, 700, 0, 2000), 60);
    assert_eq!(bar_top(SB_PAGEDOWN, 100, 40, 700, 0, 2000), 800);
    assert_eq!(bar_top(SB_PAGEUP, 100, 40, 700, 0, 2000), -600);
    assert_eq!(bar_top(SB_THUMBTRACK, 100, 40, 700, 555, 2000), 555);
    assert_eq!(bar_top(SB_THUMBPOSITION, 100, 40, 700, 556, 2000), 556);
    assert_eq!(bar_top(SB_TOP, 100, 40, 700, 0, 2000), 0);
    assert_eq!(bar_top(SB_BOTTOM, 100, 40, 700, 0, 2000), 2000);
    assert_eq!(bar_top(SB_ENDSCROLL, 100, 40, 700, 0, 2000), 100);
}

#[test]
fn a_wheel_notch_is_a_browser_s_step() {
    // Three lines a notch (Windows' default): 100 CSS px, scaled; down is positive.
    assert_eq!(wheel_px(-120, 3, 1.0, 800), 100);
    assert_eq!(wheel_px(120, 3, 1.0, 800), -100);
    assert_eq!(wheel_px(-120, 3, 1.5, 800), 150);
    assert_eq!(wheel_px(-240, 6, 1.0, 800), 400);
    // A touchpad's small steps still move.
    assert!(wheel_px(-12, 3, 1.0, 800) > 0);
    // "One screen at a time".
    assert_eq!(wheel_px(-120, u32::MAX, 1.0, 800), 800);
}

#[test]
fn boxes_are_made_for_new_spots_and_dropped_for_gone_ones() {
    let a = FieldId::Setting("threshold");
    let b = FieldId::Setting("lowMin");
    let c = FieldId::Rename("u1".into());
    let spots = [field_at(a.clone(), 10), field_at(c.clone(), 50), field_at(c.clone(), 90)];
    let (gone, new) = edit_plan(&[a.clone(), b.clone()], &spots);
    assert_eq!(gone, vec![1], "b's spot is gone");
    assert_eq!(new, vec![1], "c is new, made once");
    assert_eq!(edit_plan(&[], &[]), (vec![], vec![]));
    let (gone, new) = edit_plan(&[a, b, c], &[]);
    assert_eq!((gone, new), (vec![0, 1, 2], vec![]));
}

#[test]
fn a_box_sits_inside_its_frame_and_hides_under_the_bar_or_below() {
    let r = Rect::xywh(100, 500, 60, 30);
    // Scrolled by 200: at y 300 in the window, a 20 px line centred, 6 px in.
    assert_eq!(edit_place(r, 200, 64, 800, 6, 20), Some(Rect::xywh(106, 305, 48, 20)));
    assert_eq!(edit_place(r, 450, 64, 800, 6, 20), None, "under the top bar");
    assert_eq!(edit_place(r, 0, 64, 400, 6, 20), None, "below the window");
    assert!(edit_place(r, 0, 64, 510, 6, 20).is_some(), "partly in view: clipped by the window");
    // A line taller than the frame is cut to fit.
    assert_eq!(edit_place(r, 0, 64, 800, 6, 40).unwrap().h(), 28);
}

#[test]
fn a_move_needs_a_frame_when_the_spot_under_it_changes() {
    let hits = [hit_at_rect(Rect::xywh(0, 0, 100, 50)), hit_at_rect(Rect::xywh(50, 0, 100, 50))];
    let live = [Rect::xywh(0, 200, 300, 100)];
    // The later spot wins where they overlap.
    assert_eq!(hit_index(&hits, Some((60, 10))), Some(1));
    assert_eq!(hit_index(&hits, Some((10, 10))), Some(0));
    assert_eq!(hit_index(&hits, None), None);
    assert!(!needs_frame(&hits, &live, Some((10, 10)), Some((20, 20))), "same spot");
    assert!(!needs_frame(&hits, &live, Some((10, 100)), Some((20, 120))), "no spot either time");
    assert!(needs_frame(&hits, &live, Some((10, 10)), Some((60, 10))), "another spot");
    assert!(needs_frame(&hits, &live, Some((10, 10)), None), "left the window");
    assert!(needs_frame(&hits, &live, Some((10, 210)), Some((11, 210))), "in a chart");
    assert!(needs_frame(&hits, &live, Some((10, 210)), Some((10, 150))), "just left a chart");
}

#[test]
fn tab_goes_round_the_boxes() {
    assert_eq!(tab_to(0, 3, false), 1);
    assert_eq!(tab_to(2, 3, false), 0);
    assert_eq!(tab_to(0, 3, true), 2);
    assert_eq!(tab_to(0, 1, true), 0);
}

#[test]
fn the_smallest_window_follows_the_dpi() {
    assert_eq!(min_size(96), (480, 360));
    assert_eq!(min_size(144), (720, 540));
    assert_eq!(min_size(0), (480, 360));
}

#[test]
fn the_sign_in_answer_gives_its_page() {
    assert_eq!(login_url_of(r#"{"url":"https://claude.ai/oauth?x=1"}"#).as_deref(), Some("https://claude.ai/oauth?x=1"));
    assert_eq!(login_url_of("{}"), None);
    assert_eq!(login_url_of("oops"), None);
}

#[test]
fn a_move_repaints_only_what_it_changes() {
    let link = |r| Hit { r, t: Target::Link("https://example.com".into()), tip: None };
    // A link over two lines, a spot with a tooltip, a chart.
    let hits = [link(Rect::xywh(300, 0, 80, 20)), link(Rect::xywh(0, 20, 50, 20)), hit_at_rect(Rect::xywh(0, 100, 40, 20))];
    let live = [Rect::xywh(0, 200, 300, 100)];
    let over = [Rect::xywh(500, 500, 90, 40)];
    let ls: Vec<Rect> = link_rects(&hits, 1).collect();
    assert_eq!(ls, vec![hits[0].r, hits[1].r], "both lines of the link");
    assert_eq!(link_rects(&hits, 2).collect::<Vec<_>>(), vec![hits[2].r], "a tooltip spot alone");
    // Onto the link: its lines, and the old tooltip box.
    assert_eq!(hover_dirty(&hits, &live, &over, Some((10, 60)), Some((10, 25))), vec![over[0], hits[0].r, hits[1].r]);
    // Inside a chart: the chart (once for each end in it).
    assert_eq!(hover_dirty(&hits, &live, &[], Some((10, 210)), Some((20, 220))), vec![live[0], live[0]]);
    // From the tooltip spot out of the window.
    assert_eq!(hover_dirty(&hits, &live, &[], Some((10, 110)), None), vec![hits[2].r]);
    assert!(hover_dirty(&hits, &live, &[], Some((10, 60)), Some((12, 62))).is_empty(), "nothing changes");
}

#[test]
fn boxes_inside_and_cut_to_the_picture() {
    let a = Rect::new(0, 0, 100, 50);
    assert!(holds(a, Rect::new(10, 10, 100, 50)) && !holds(a, Rect::new(10, 10, 101, 50)));
    assert_eq!(clip_to(Rect::new(-5, 40, 120, 70), 100, 60), Some(Rect::new(0, 40, 100, 60)));
    assert_eq!(clip_to(Rect::new(100, 0, 120, 10), 100, 60), None);
}
