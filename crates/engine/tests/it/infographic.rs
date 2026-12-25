//! Insert > Infographic, through the same commands the panels and the automation interface use:
//! insert, change the figures, undo, save, reopen, the PowerPoint format, damaged data.

use std::collections::HashSet;

use serde_json::{Value, json};
use slideswaraq_engine::Session;
use slideswaraq_engine::cmd::{base64_decode, base64_encode};
use slideswaraq_model::{Shape, ShapeId, ShapeKind};
use waraq_infographics::{ALL, Kind};

const TAG: &str = "waraq.infographic.v1";

/// A new deck whose first slide holds nothing, so the only shapes are the ones a test makes.
fn new_session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).expect("new deck");
    let d = s.doc_mut().expect("doc");
    let p = std::sync::Arc::make_mut(&mut d.doc);
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes.clear();
    s
}

fn shapes(s: &Session) -> &[Shape] {
    &s.doc().expect("doc").doc.slides[0].shapes
}

fn children(sh: &Shape) -> &[Shape] {
    match &sh.kind {
        ShapeKind::Group { children, .. } => children,
        _ => &[],
    }
}

fn ids(sh: &Shape, out: &mut Vec<u32>) {
    out.push(sh.id.0);
    for c in children(sh) {
        ids(c, out);
    }
}

fn text_of(sh: &Shape, out: &mut String) {
    if let Some(t) = &sh.text {
        out.push_str(&t.text());
        out.push('\n');
    }
    for c in children(sh) {
        text_of(c, out);
    }
}

fn all_text(sh: &Shape) -> String {
    let mut t = String::new();
    text_of(sh, &mut t);
    t
}

fn has_arabic(t: &str) -> bool {
    t.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

fn insert(s: &mut Session, kind: Kind, rtl: bool) -> ShapeId {
    let out = s.execute("insert.infographic", &json!({"kind": kind.id(), "rtl": rtl})).expect("insert.infographic");
    ShapeId(out["id"].as_u64().expect("id") as u32)
}

fn payload_json(sh: &Shape) -> Value {
    let (_, v) = sh.tags.iter().find(|t| t.0 == TAG).expect("the group has its tag");
    serde_json::from_str(v).expect("payload json")
}

/// A label in the figures to change: the longest text value.
fn longest_string<'a>(v: &'a mut Value, best: &mut Option<&'a mut Value>) {
    match v {
        Value::String(s) => {
            if best.as_ref().is_none_or(|b| b.as_str().unwrap_or("").len() < s.len()) {
                *best = Some(v);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| longest_string(x, best)),
        Value::Object(o) => o.values_mut().for_each(|x| longest_string(x, best)),
        _ => {}
    }
}

fn changed_figures(sh: &Shape, new_word: &str) -> Value {
    let mut data = payload_json(sh)["data"].clone();
    let mut best = None;
    longest_string(&mut data, &mut best);
    *best.expect("a text value in the figures") = json!(new_word);
    data
}

fn save(s: &mut Session, format: &str) -> Vec<u8> {
    let out = s.execute("file.saveBytes", &json!({"format": format})).expect("save");
    base64_decode(out["data"].as_str().expect("data")).expect("base64")
}

fn open(bytes: &[u8], name: &str) -> Session {
    let mut s = Session::new();
    s.execute("file.openBytes", &json!({"name": name, "data": base64_encode(bytes)})).expect("open");
    s
}

#[test]
fn every_design_inserts_as_one_tagged_group_inside_the_slide() {
    let mut problems = Vec::new();
    for kind in ALL {
        let mut s = new_session();
        let id = insert(&mut s, kind, false);
        let list = shapes(&s);
        let [g] = list else {
            problems.push(format!("{}: {} shapes on the slide", kind.id(), list.len()));
            continue;
        };
        if g.id != id || children(g).is_empty() || g.tags.iter().all(|t| t.0 != TAG) {
            problems.push(format!("{}: not a tagged group with content", kind.id()));
        }
        if s.doc().expect("doc").selection.shapes != vec![id] {
            problems.push(format!("{}: the new group is not selected", kind.id()));
        }
        let size = s.doc().expect("doc").doc.slide_size;
        match g.xfrm {
            Some(x) if x.x >= 0.0 && x.y >= 0.0 && x.x + x.w <= size.width + 0.5 && x.y + x.h <= size.height + 0.5 => {}
            other => problems.push(format!("{}: frame {other:?} is not inside the slide", kind.id())),
        }
        let mut all = Vec::new();
        ids(g, &mut all);
        if all.iter().collect::<HashSet<_>>().len() != all.len() {
            problems.push(format!("{}: ids repeat", kind.id()));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_arabic_version_is_arabic_and_the_english_one_is_not() {
    let mut s = new_session();
    insert(&mut s, Kind::KpiCards, false);
    insert(&mut s, Kind::KpiCards, true);
    let list = shapes(&s);
    assert!(!has_arabic(&all_text(&list[0])), "English group holds Arabic");
    assert!(has_arabic(&all_text(&list[1])), "Arabic group holds no Arabic");
    assert_eq!(payload_json(&list[1])["lang"], "ar");
}

#[test]
fn changing_the_figures_keeps_the_object_and_is_one_undo_step() {
    let mut s = new_session();
    let id = insert(&mut s, Kind::HBars, false);
    // Something the user did to the object: moved it, named it.
    {
        let d = s.doc_mut().expect("doc");
        let p = std::sync::Arc::make_mut(&mut d.doc);
        let sh = &mut std::sync::Arc::make_mut(&mut p.slides[0]).shapes[0];
        sh.name = "My figures".into();
        if let Some(x) = sh.xfrm.as_mut() {
            x.x += 13.0;
            x.rot = 10.0;
        }
    }
    let before = shapes(&s)[0].clone();
    let before_text = all_text(&before);
    let data = changed_figures(&before, "Zebra quartz");
    s.execute("infographic.data", &json!({"id": id.0, "data": data})).expect("change the figures");

    let after = &shapes(&s)[0];
    assert_eq!(after.id, id, "the id changed: animations and links would be lost");
    assert_eq!(after.name, "My figures");
    // The engine refits a group's frame to its children after an edit, so the corner may move by the
    // drawing's padding; the object itself stays where it was and keeps its turn.
    let (old, new) = (before.xfrm.expect("a frame"), after.xfrm.expect("a frame"));
    assert_eq!(new.rot, old.rot, "turned");
    let (cx, cy) = (old.x + old.w / 2.0, old.y + old.h / 2.0);
    assert!(cx >= new.x && cx <= new.x + new.w && cy >= new.y && cy <= new.y + new.h, "the object moved away from where it was");
    assert!(all_text(after).contains("Zebra quartz"), "the new figures are not shown");
    assert_eq!(shapes(&s).len(), 1);
    let new_text = all_text(after);

    s.execute("edit.undo", &json!({})).expect("undo");
    assert_eq!(all_text(&shapes(&s)[0]), before_text, "one undo must bring the old figures back");
    s.execute("edit.redo", &json!({})).expect("redo");
    assert_eq!(all_text(&shapes(&s)[0]), new_text);

    // Undo of the insert removes the group and nothing else.
    s.execute("edit.undo", &json!({})).expect("undo the change");
    s.execute("edit.undo", &json!({})).expect("undo the insert");
    assert!(shapes(&s).is_empty(), "undo of the insert left something behind");
}

#[test]
fn the_group_survives_saving_and_reopening_in_both_formats_and_stays_editable() {
    let mut s = new_session();
    let id = insert(&mut s, Kind::KpiCards, true);
    let first = shapes(&s)[0].clone();
    let want = payload_json(&first);
    for (format, name) in [("slideswaraq", "a.slideswaraq"), ("pptx", "a.pptx")] {
        let bytes = save(&mut s, format);
        let mut t = open(&bytes, name);
        let g = &shapes(&t)[0];
        assert_eq!(payload_json(g), want, "{format}: the data changed");
        assert_eq!(children(g).len(), children(&first).len(), "{format}: children lost");
        t.execute("infographic.data", &json!({"id": g.id.0, "theme": "dark"}))
            .unwrap_or_else(|e| panic!("{format}: cannot edit after reopening: {e}"));
        assert_eq!(payload_json(&shapes(&t)[0])["theme"], "dark");
        // Saving twice gives the same data again.
        let again = open(&save(&mut t, format), name);
        assert_eq!(payload_json(&shapes(&again)[0])["theme"], "dark", "{format}: second save");
    }
    let _ = id;
}

#[test]
fn the_pptx_carries_the_tag_as_an_add_in_part() {
    let mut s = new_session();
    insert(&mut s, Kind::Timeline, false);
    let bytes = save(&mut s, "pptx");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).expect("zip");
    let mut found = false;
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        if f.name().starts_with("ppt/tags/") {
            let mut t = String::new();
            std::io::Read::read_to_string(&mut f, &mut t).expect("tag part");
            found |= t.contains(TAG);
        }
    }
    assert!(found, "no tags part names {TAG}");
}

#[test]
fn a_damaged_or_missing_tag_leaves_an_ordinary_group_and_a_clear_message() {
    let mut s = new_session();
    insert(&mut s, Kind::KpiCards, false);
    for what in ["garbage", "removed"] {
        {
            let d = s.doc_mut().expect("doc");
            let p = std::sync::Arc::make_mut(&mut d.doc);
            let sh = &mut std::sync::Arc::make_mut(&mut p.slides[0]).shapes[0];
            sh.tags = if what == "garbage" { vec![(TAG.to_string(), r#"{"v":1,"kind":"kpi_ca"#.into())] } else { vec![] };
        }
        let bytes = save(&mut s, "pptx");
        let mut t = open(&bytes, "damaged.pptx");
        let g = &shapes(&t)[0];
        assert!(!children(g).is_empty(), "{what}: the group lost its children");
        let before = g.clone();
        let err = t.execute("infographic.data", &json!({"id": g.id.0, "theme": "dark"})).expect_err("editing a damaged group must be refused");
        assert!(!err.to_string().is_empty());
        assert_eq!(shapes(&t)[0], before, "{what}: a refused edit changed the group");
        // It still saves.
        save(&mut t, "pptx");
    }
}

#[test]
fn a_group_from_another_program_is_not_touched() {
    let mut s = new_session();
    let one = s.execute("shape.insert", &json!({"preset": "rect"})).expect("a shape")["id"].as_u64().expect("id");
    let two = s.execute("shape.insert", &json!({"preset": "ellipse"})).expect("a shape")["id"].as_u64().expect("id");
    s.execute("arrange.group", &json!({"ids": [one, two]})).expect("group");
    let g = shapes(&s)[0].clone();
    assert!(matches!(g.kind, ShapeKind::Group { .. }));
    assert!(s.execute("infographic.data", &json!({"id": g.id.0, "theme": "dark"})).is_err());
    assert_eq!(shapes(&s)[0], g);
}

#[test]
fn nonsense_input_is_a_message_and_not_a_crash() {
    let mut s = new_session();
    assert!(s.execute("insert.infographic", &json!({})).is_err(), "no kind");
    assert!(s.execute("insert.infographic", &json!({"kind": "no_such_design"})).is_err());
    assert!(s.execute("insert.infographic", &json!({"kind": "kpi_cards", "data": "nonsense"})).is_err());
    assert!(s.execute("insert.infographic", &json!({"kind": "kpi_cards", "data": [1, 2]})).is_err());
    assert!(shapes(&s).is_empty(), "a refused insert left something behind");
    let big = "x".repeat(5 << 20);
    assert!(s.execute("insert.infographic", &json!({"kind": "kpi_cards", "data": {"cards": [{"label": big}]}})).is_err());
}
