//! Picture Format ▸ Picture Styles: the ribbon row follows the window width.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use slideswaraq_engine::Session;
use slideswaraq_engine::cmd::picture_style::STYLES;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::{Services, SlideApp};

/// A blank slide with one selected picture, on the Picture Format tab, in a `width` px window.
pub(super) fn picture_format(width: f32) -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.layout", &json!({"layout": "blank"})).unwrap();
    // This fixture's pixels are generated here and belong to this test.
    let pixels = (0..4).flat_map(|_| [40, 120, 200, 255]).collect();
    let png = slideswaraq_render::Image { width: 2, height: 2, pixels }.to_png();
    let data = slideswaraq_engine::cmd::base64_encode(&png);
    let id = s.execute("insert.picture", &json!({"data": data, "name": "a.png", "rect": [200, 100, 400, 250]})).unwrap()["id"].clone();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    let mut h = crate::test_harness::harness_with(s, Services::default(), Harness::builder().with_size(egui::vec2(width, 900.0)), |_| {});
    h.state_mut().ui.tab = "Picture Format".into();
    h.run_steps(4);
    h
}

/// Picture Styles tiles in the ribbon row (the More menu is closed).
fn inline_styles(h: &Harness<'_, SlideApp>) -> usize {
    STYLES.iter().filter(|(_, label)| h.query_by_label(label).is_some()).count()
}

/// Whether the ribbon row overflows the window and shows its scroll arrow.
/// The arrow's name in either language, since the test run may load the Arabic words.
fn scrolls(h: &Harness<'_, SlideApp>) -> bool {
    h.query_all(egui_kittest::kittest::By::new().predicate(|node| {
        node.label().is_some_and(|l| l.starts_with("Scroll ribbon") || l.starts_with("تمرير"))
    }))
    .next()
    .is_some()
}

/// The right edge of the rightmost Picture Styles tile in the row.
fn styles_end(h: &Harness<'_, SlideApp>) -> f32 {
    STYLES.iter().filter_map(|(_, label)| h.query_by_label(label)).map(|node| node.rect().max.x).fold(f32::NEG_INFINITY, f32::max)
}

#[test]
fn a_resize_alone_settles_the_styles_row() {
    // No pointer event follows the resize, so only the app's own frames can bring the row to the new width. The row
    // reduces its groups from the end (`RibbonFit::Reduce`) rather than scrolling, so a window that is wide enough for
    // every group shows every style, and a narrower one still shows no scroll arrow.
    const NARROW: f32 = 1280.0;
    const WIDE: f32 = 2600.0;
    let mut h = picture_format(NARROW);
    h.run_ok();
    assert!(!scrolls(&h), "the Picture Format row folds its groups at {NARROW} px instead of scrolling");
    h.set_size(egui::vec2(WIDE, 900.0));
    assert!(h.run_ok().is_some(), "the app settles after a resize");
    assert!(!scrolls(&h), "the row scrolls after growing to {WIDE} px");
    assert!(inline_styles(&h) > 0, "the row shows styles at {WIDE} px");
    assert!(styles_end(&h) <= WIDE, "every style sits inside the {WIDE} px window");
    h.set_size(egui::vec2(NARROW, 900.0));
    assert!(h.run_ok().is_some(), "the app settles after shrinking");
    assert!(!scrolls(&h), "the row scrolls after shrinking to {NARROW} px");
}

/// Home at 1440 px, in English and in Arabic: the groups fold from the end, so neither scroll arrow shows (M9).
#[test]
fn home_fits_1440_without_a_scroll_arrow() {
    for lang in ["en", "ar"] {
        let mut h = crate::test_harness::harness_with(
            slideswaraq_engine::Session::with_new(),
            Services::default(),
            Harness::builder().with_size(egui::vec2(1440.0, 900.0)),
            |_| {},
        );
        h.state_mut().run("app.language", serde_json::json!({"language": lang})).unwrap();
        h.state_mut().ui.tab = "Home".into();
        h.run_steps(6);
        h.run_ok();
        // The chevrons' names in either language (the framework's words: "Scroll ribbon left/right", «تمرير…»).
        let arrows: Vec<String> = h
            .query_all(egui_kittest::kittest::By::new().predicate(|node| {
                node.label().is_some_and(|l| l.starts_with("Scroll ribbon") || l.starts_with("تمرير"))
            }))
            .filter_map(|node| egui_kittest::kittest::NodeT::accesskit_node(&node).label())
            .collect();
        assert!(arrows.is_empty(), "{lang}: Home at 1440 px shows {arrows:?}");
    }
}
