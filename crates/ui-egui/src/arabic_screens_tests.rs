//! Pictures of the Arabic interface (and one English for comparison), for a person to review before a release. Writes PNG files into
//! `SLIDESWARAQ_ARABIC_SCREENS`; does nothing when it is unset.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use serde_json::json;
use slideswaraq_engine::Session;

use crate::test_harness::harness_with;
use crate::{Services, SlideApp};

fn window(language: &str) -> Harness<'static, SlideApp> {
    window_in(language, None, 1.0)
}

/// The window in `language`, drawn light or dark (`None` leaves the default) at `scale` times the display's points.
fn window_in(language: &str, dark: Option<bool>, scale: f32) -> Harness<'static, SlideApp> {
    window_sized(language, dark, scale, egui::vec2(1440.0, 900.0), true)
}

/// [`window_in`] at `size` points; `document` false opens no presentation (the start screen).
fn window_sized(language: &str, dark: Option<bool>, scale: f32, size: egui::Vec2, document: bool) -> Harness<'static, SlideApp> {
    let mut session = if document { Session::with_new() } else { Session::new() };
    if document {
        session.execute("slide.layout", &json!({"layout": "blank"})).unwrap();
        session
            .execute("shape.insert", &json!({"preset": "rect", "rect": [80, 120, 800, 220], "text": "عروض ورق: مرحباً بالعالم ١٢٣ 2026\nSlidesWaraq (PPTX)"}))
            .unwrap();
    }
    let mut h = harness_with(session, Services::default(), Harness::builder().with_size(size).with_pixels_per_point(scale).with_step_dt(1.0 / 60.0), |platform| {
        platform.host = waraq::host::Host::builder(waraq::host::AppInfo { id: "slideswaraq", name: "SlidesWaraq", version: env!("CARGO_PKG_VERSION") })
            .files(Arc::new(waraq::host::ScriptedFiles::new()))
            .i18n(crate::i18n::host_i18n())
            .commands(crate::i18n::host_commands())
            .build();
    });
    // The pictures show the Windows build the gate reviews: dialog footers, chords and chrome follow the shell's OS,
    // and on this Linux runner they drew Cancel before OK, unlike the shipped program.
    waraq::ui::testing::windows::set_os(&h.ctx, waraq::host::target::Os::Windows);
    h.run_steps(3);
    h.state_mut().run("app.language", json!({"language": language})).unwrap();
    if let Some(dark) = dark {
        h.state_mut().run("view.dark", json!({"on": dark})).unwrap();
    }
    // Home shows recent and pinned files and File › Account a signed-in account; none of the paths exists.
    h.state_mut().ui.recent = vec!["C:/عروض/تقرير الربع.pptx".into(), "C:/عروض/خطة المشروع.pptx".into()];
    h.state_mut().ui.pinned = vec!["C:/عروض/خطة المشروع.pptx".into()];
    h.state_mut().set_account(crate::AccountInfo {
        signed_in: true,
        name: "مستخدم ورق".into(),
        email: "user@example.com".into(),
        days_left: Some(28),
        end: Some("2027-01-13".into()),
        owner: false,
    });
    h.run_steps(4);
    h
}

#[test]
fn arabic_screens() {
    let Some(dir) = std::env::var_os("SLIDESWARAQ_ARABIC_SCREENS").map(std::path::PathBuf::from) else { return };
    let _gpu = crate::gpu_lock::gpu_lock();
    assert!(crate::i18n::Lang::from_code("ar").is_some(), "no Arabic catalog embedded");
    std::fs::create_dir_all(&dir).unwrap();
    let shot = |name: &str, command: Option<(&str, serde_json::Value)>| {
        let mut h = window(if name.ends_with("-en") { "en" } else { "ar" });
        if let Some((id, params)) = command {
            if let Err(e) = h.state_mut().run(id, params) {
                println!("{name}: {e}");
                return;
            }
            h.run_steps(5);
        }
        h.render().unwrap().save(dir.join(format!("{name}.png"))).unwrap();
    };
    shot("00-home-en", None);
    shot("01-home", None);
    for (name, tab) in [("02-insert", "Insert"), ("03-design", "Design"), ("04-transitions", "Transitions"), ("05-animations", "Animations"), ("06-view", "View")] {
        shot(name, Some(("view.tab", json!({"tab": tab}))));
    }
    shot("07-preferences", Some(("app.preferences", json!({}))));
    shot("08-about", Some(("app.about", json!({}))));
    shot("09-backstage", Some(("app.backstage", json!({}))));
    shot("10-shortcuts", Some(("app.keyboardShortcuts", json!({}))));
    shot("11-new-page", Some(("app.backstage", json!({"page": "new"}))));
    shot("12-info-page", Some(("app.backstage", json!({"page": "info"}))));
    shot("14-account-page", Some(("app.backstage", json!({"page": "account"}))));
    shot("15-backstage-en", Some(("app.backstage", json!({}))));
}

/// Runs frames for a while, so pictures drawn by workers (template thumbnails, the print preview) are in.
/// The status bar's language link is whole or absent: no control of the bar's other end lies over it (at 760 px it was
/// drawn under the Notes button and cut to «الإنجلـ»).
fn status_language_whole(h: &Harness<'static, SlideApp>, combo: &str) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};
    let window = h.ctx.content_rect();
    let in_bar = |rect: egui::Rect| rect.center().y > window.bottom() - 34.0;
    let links: Vec<egui::Rect> = h.query_all_by_role(Role::Link).map(|node| node.rect()).filter(|rect| in_bar(*rect)).collect();
    assert!(links.len() <= 1, "{combo}: one language link in the status bar, found {}", links.len());
    let Some(link) = links.first() else { return };
    assert!(window.contains_rect(*link), "{combo}: the language link {link:?} lies inside the window {window:?}");
    for role in [Role::Button, Role::ToggleButton, Role::CheckBox, Role::Slider, Role::SpinButton, Role::TextInput, Role::RadioButton] {
        for node in h.query_all_by_role(role) {
            let rect = node.rect();
            if in_bar(rect) && rect.intersects(link.shrink(1.0)) {
                panic!("{combo}: the language link {link:?} lies under {:?} ({role:?}) at {rect:?}", node.accesskit_node().label());
            }
        }
    }
}

fn settle(h: &mut Harness<'static, SlideApp>) {
    for _ in 0..30 {
        h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
}

/// Every language, light and dark, at 100% and 150%: the pictures the design gate checks.
#[test]
fn gate_screens() {
    let Some(dir) = std::env::var_os("SLIDESWARAQ_GATE_SCREENS").map(std::path::PathBuf::from) else { return };
    let _gpu = crate::gpu_lock::gpu_lock();
    std::fs::create_dir_all(&dir).unwrap();
    let screens: [(&str, Option<(&str, serde_json::Value)>); 9] = [
        ("home", None),
        ("settings", Some(("app.preferences", json!({})))),
        ("account", Some(("app.backstage", json!({"page": "account"})))),
        ("about", Some(("app.about", json!({})))),
        ("save-prompt", Some(("app.dialog", json!({"id": "close"})))),
        ("info", Some(("app.backstage", json!({"page": "info"})))),
        ("new", Some(("app.backstage", json!({"page": "new"})))),
        // File › Print: the printer list, Print and Save as PDF.
        ("print", Some(("app.backstage", json!({"page": "print"})))),
        // The Keyboard Shortcuts editor: most of its words come from waraq-i18n (0.20.12 lost them).
        ("shortcuts", Some(("app.dialog", json!({"id": "shortcuts"})))),
    ];
    for (language, dark, scale) in [
        ("ar", false, 1.0),
        ("ar", true, 1.0),
        ("en", false, 1.0),
        ("en", true, 1.0),
        ("ar", false, 1.5),
        ("ar", true, 1.5),
        ("en", false, 1.5),
        ("en", true, 1.5),
    ] {
        let combo = format!("{language}-{}-{}", if dark { "dark" } else { "light" }, (scale * 100.0) as u32);
        for (name, command) in &screens {
            let mut h = window_in(language, Some(dark), scale);
            if let Some((id, params)) = command {
                if let Err(e) = h.state_mut().run(id, params.clone()) {
                    println!("{combo}/{name}: {e}");
                    continue;
                }
                h.run_steps(5);
            }
            // The New page's template pictures and the print preview are drawn by workers: wait for them, so the
            // gate sees the pictures and not their empty frames (0.20.16 gate).
            if matches!(*name, "new" | "print") {
                settle(&mut h);
            }
            h.render().unwrap().save(dir.join(format!("{combo}-{name}.png"))).unwrap();
            // The lower part of the Settings list, scrolled to its end.
            if *name == "settings" {
                h.hover_at(egui::pos2(720.0, 450.0));
                h.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -40_000.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                });
                h.run_steps(10);
                h.render().unwrap().save(dir.join(format!("{combo}-settings-lower.png"))).unwrap();
            }
        }
        // The start screen: the window with no presentation open.
        let mut h = window_sized(language, Some(dark), scale, egui::vec2(1440.0, 900.0), false);
        h.run_steps(5);
        h.render().unwrap().save(dir.join(format!("{combo}-start.png"))).unwrap();
        // The same screen with «Pinned» chosen: the chosen list must show as chosen.
        let (lists, pinned) = if language == "ar" { ("الملفات الأخيرة والمثبتة", "المثبتة") } else { ("Recent and pinned files", "Pinned") };
        h.get_by_role_and_label(egui::accesskit::Role::RadioGroup, lists).get_by_label(pinned).click();
        // The pointer leaves the choice, so the picture shows its word, not the arrow over it.
        h.hover_at(egui::pos2(10.0, 890.0));
        h.run_steps(5);
        h.render().unwrap().save(dir.join(format!("{combo}-start-pinned.png"))).unwrap();
        // The Comments pane open on two comments, one resolved.
        let mut h = window_in(language, Some(dark), scale);
        let comment = if language == "ar" { ["راجع الأرقام في هذه الشريحة", "تمت معالجته"] } else { ["Check the figures on this slide", "Resolved one"] };
        for text in comment {
            h.state_mut().run("comment.add", json!({"text": text})).unwrap();
        }
        h.state_mut().run("comment.resolve", json!({"index": 1, "resolved": true})).unwrap();
        h.state_mut().run("view.pane", json!({"pane": "comments"})).unwrap();
        h.run_steps(5);
        h.render().unwrap().save(dir.join(format!("{combo}-comments.png"))).unwrap();
        // A narrow window: the ribbon's groups fold and the panes share less room.
        let mut h = window_sized(language, Some(dark), scale, egui::vec2(820.0, 700.0), true);
        h.run_steps(5);
        h.render().unwrap().save(dir.join(format!("{combo}-narrow.png"))).unwrap();
        status_language_whole(&h, &combo);
        // 760 px, as the exe check's window: the status bar's language whole or absent, and File › Print with its
        // preview under the settings.
        let mut h = window_sized(language, Some(dark), scale, egui::vec2(760.0, 700.0), true);
        h.run_steps(5);
        h.render().unwrap().save(dir.join(format!("{combo}-narrow-760.png"))).unwrap();
        status_language_whole(&h, &combo);
        h.state_mut().run("app.backstage", json!({"page": "print"})).unwrap();
        settle(&mut h);
        h.render().unwrap().save(dir.join(format!("{combo}-print-760.png"))).unwrap();
        // The same page scrolled to its end: the preview under the settings, with its pager on one line.
        h.hover_at(egui::pos2(300.0, 400.0));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -40_000.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        settle(&mut h);
        // The pointer leaves the preview, so its tooltip does not cover the pager.
        h.hover_at(egui::pos2(10.0, 60.0));
        h.run_steps(5);
        h.render().unwrap().save(dir.join(format!("{combo}-print-760-lower.png"))).unwrap();
        // Every ribbon tab, the selected shape's contextual tabs included: every icon of the set at the ribbon's sizes.
        let probe = window_in(language, Some(dark), scale);
        let tabs = crate::ribbon::tab_ids(probe.state());
        drop(probe);
        for (at, tab) in tabs.iter().enumerate() {
            let mut h = window_in(language, Some(dark), scale);
            h.state_mut().ui.tab = tab.clone().into();
            h.run_steps(5);
            let name = tab.to_lowercase().replace(' ', "-");
            h.render().unwrap().save(dir.join(format!("{combo}-tab-{at:02}-{name}.png"))).unwrap();
        }
        menu_screens(&dir, &combo, language, dark, scale);
        // The right-click menu on the slide's shape, with its icons and the mini toolbar above it.
        let mut h = window_in(language, Some(dark), scale);
        let at = egui::pos2(720.0, 450.0);
        h.event(egui::Event::PointerMoved(at));
        h.step();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
            h.step();
        }
        h.run_steps(4);
        h.render().unwrap().save(dir.join(format!("{combo}-context-menu.png"))).unwrap();
        menu_contrast(&mut h, dark, language == "ar", &combo);
    }
}

/// WCAG relative luminance of an sRGB pixel.
fn luminance(p: [u8; 4]) -> f64 {
    let lin = |c: u8| {
        let c = c as f64 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[2])
}

/// WCAG contrast ratio of two luminances.
fn contrast(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The right-click menu reads in the window's own theme: its background is light in light and dark in dark, the
/// enabled row labels stand at least 4.5:1 from it, and the search box is the menu's own shade, not the other theme's.
fn menu_contrast(h: &mut Harness<'_, SlideApp>, dark: bool, rtl: bool, combo: &str) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};
    let shot = h.render().unwrap();
    let ppp = h.ctx.pixels_per_point();
    let px = |x: f32, y: f32| -> [u8; 4] {
        let (x, y) = ((x * ppp) as u32, (y * ppp) as u32);
        shot.get_pixel(x.min(shot.width() - 1), y.min(shot.height() - 1)).0
    };
    let rows: Vec<egui::Rect> = h
        .query_all_by_role(Role::MenuItem)
        .filter(|node| !node.accesskit_node().is_disabled())
        .map(|node| node.rect())
        .filter(|rect| rect.width() > 200.0)
        .take(3)
        .collect();
    assert!(!rows.is_empty(), "{combo}: the right-click menu shows enabled rows");
    for row in &rows {
        let bg_at = if rtl { row.left() + 4.0 } else { row.right() - 4.0 };
        let bg = luminance(px(bg_at, row.center().y));
        assert_eq!(bg < 0.5, dark, "{combo}: the menu background follows the theme");
        let (from, to) = if rtl { (row.right() - 100.0, row.right() - 36.0) } else { (row.left() + 36.0, row.left() + 100.0) };
        let mut best = 1.0f64;
        let mut x = from;
        while x < to {
            let mut y = row.top() + 3.0;
            while y < row.bottom() - 3.0 {
                best = best.max(contrast(luminance(px(x, y)), bg));
                y += 0.5;
            }
            x += 0.5;
        }
        assert!(best >= 4.5, "{combo}: a menu label stands only {best:.2}:1 from its background");
    }
    let first = rows[0];
    let search = h
        .query_all_by_role(Role::TextInput)
        .map(|node| node.rect())
        .filter(|rect| rect.bottom() <= first.top() + 2.0 && first.top() - rect.bottom() < 40.0 && rect.width() > 150.0)
        .next()
        .expect("the search box above the menu rows");
    let inside = luminance(px(if rtl { search.left() + 8.0 } else { search.right() - 8.0 }, search.center().y));
    assert_eq!(inside < 0.5, dark, "{combo}: the search box is drawn in the window's theme");
}

/// The file-name part of a button's label: lower-case letters and digits, words joined by `-`.
fn slug(label: &str) -> String {
    let mut out = String::new();
    for c in label.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// Every drop-down of every ribbon tab, opened and shot (playbook M10): `menu-<tab>-<nn>-<button>-<combo>.png`. The
/// contextual tabs come from a picture, a table, a diagram and a chart inserted over the slide's shape. Each tab's
/// buttons are listed in `<combo>-menus.txt` for the menu inventory. The button's number and name come from the
/// English interface, so the Arabic and English shots of one menu share a name.
fn menu_screens(dir: &std::path::Path, combo: &str, language: &str, dark: bool, scale: f32) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};
    // A small landscape drawn here (sky, sun, hills), so the Picture Format galleries show what each choice does to a
    // real picture; a flat colour hides blur, line drawing and saturation alike.
    let (w, h) = (160u32, 100u32);
    let pixels = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            let hill = 0.62 + 0.08 * (fx * 9.0).sin() + 0.05 * (fx * 23.0).cos();
            let sun = ((fx - 0.72).powi(2) * 2.6 + (fy - 0.28).powi(2)).sqrt() < 0.11;
            let [r, g, b] = if fy > hill {
                let shade = 1.0 - (fy - hill) * 1.4;
                [(40.0 * shade) as u8, (140.0 * shade) as u8, (60.0 * shade) as u8]
            } else if sun {
                [250, 200, 60]
            } else {
                [(90.0 + 110.0 * fy) as u8, (150.0 + 70.0 * fy) as u8, 235]
            };
            [r, g, b, 255]
        })
        .collect();
    let png = slideswaraq_render::Image { width: w, height: h, pixels }.to_png();
    // The picture the galleries are drawn from really is the landscape (sky top-left, hill bottom-left).
    let decoded = slideswaraq_render::decode_image(&png).expect("the gate picture decodes");
    let (sky, hill) = (decoded.get_pixel(4, 4).0, decoded.get_pixel(4, h - 4).0);
    eprintln!("gate picture: {} bytes, {}x{}, sky {sky:?}, hill {hill:?}", png.len(), decoded.width(), decoded.height());
    assert!(sky[2] > 200 && hill[1] > hill[0], "the gate picture is the drawn landscape: sky {sky:?}, hill {hill:?}");
    let objects: [Option<(&str, serde_json::Value)>; 5] = [
        None,
        Some(("insert.picture", json!({"data": slideswaraq_engine::cmd::base64_encode(&png), "name": "a.png", "rect": [100, 300, 400, 200]}))),
        Some(("insert.table", json!({"rows": 2, "cols": 2, "rect": [80, 300, 600, 160]}))),
        Some(("insert.smartArt", json!({"kind": "process", "items": ["Plan", "Build", "Ship"]}))),
        Some(("insert.chart", json!({}))),
    ];
    let open = |language: &str, object: &Option<(&str, serde_json::Value)>| {
        let mut h = window_in(language, Some(dark), scale);
        if let Some((id, params)) = object {
            let mut params = params.clone();
            // The diagram's own words in the picture's language: an Arabic window shows Arabic boxes.
            if language == "ar" && *id == "insert.smartArt" {
                params["items"] = json!(["تخطيط", "بناء", "إطلاق"]);
            }
            h.state_mut().run(id, params).unwrap();
            h.run_steps(3);
        }
        h
    };
    let popups = |h: &Harness<'_, SlideApp>| -> Vec<String> {
        h.query_all_by_role(Role::Button)
            .filter(|node| {
                let node = node.accesskit_node();
                node.has_popup().is_some() && !node.is_disabled()
            })
            .filter_map(|node| node.accesskit_node().label())
            .collect()
    };
    // Every name and value the interface exposes: a menu's own words are what its opening adds.
    let texts = |h: &Harness<'_, SlideApp>| -> std::collections::BTreeSet<String> {
        h.query_all(egui_kittest::kittest::By::new().predicate(|_| true))
            .flat_map(|node| {
                let node = node.accesskit_node();
                [node.label().map(|text| text.to_string()), node.value().map(|text| text.to_string())]
            })
            .flatten()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
            .collect()
    };
    let mut done = std::collections::HashSet::new();
    let mut list = String::new();
    // `<combo>-menu-text.txt`: one line per word a menu shows, `menu-<tab>-<nn>-<button><TAB>text`, for the Latin-text
    // check of the Arabic menus (scripts/check-arabic-latin.py).
    let mut words = String::new();
    for object in &objects {
        let probe = open("en", object);
        let tabs = crate::ribbon::tab_ids(probe.state());
        drop(probe);
        for tab in tabs {
            if !done.insert(tab.clone()) {
                continue;
            }
            let tab_name = slug(&tab);
            // The English names, in the order the buttons stand.
            let mut english = open("en", object);
            english.state_mut().ui.tab = tab.clone().into();
            english.run_steps(3);
            let names = popups(&english);
            drop(english);
            list.push_str(&format!("[{tab}]\n"));
            for (n, name) in names.iter().enumerate() {
                // The toolbar's own menu is the same on every tab: Home shows it.
                if n == 0 && name == "Customize Quick Access Toolbar" && tab != "Home" {
                    continue;
                }
                // A fresh window for each menu, so a button that runs (New Slide) leaves the next one as it was; the
                // n-th button that opens a popup is pressed, the arrow half of a split button among them.
                let mut h = open(language, object);
                h.state_mut().ui.tab = tab.clone().into();
                h.run_steps(3);
                let found = {
                    let nodes: Vec<_> = h
                        .query_all_by_role(Role::Button)
                        .filter(|node| {
                            let node = node.accesskit_node();
                            node.has_popup().is_some() && !node.is_disabled()
                        })
                        .collect();
                    nodes.get(n).map(|button| (button.accesskit_node().label().unwrap_or_default(), button.rect()))
                };
                let Some((label, bounds)) = found else { continue };
                let before = texts(&h);
                // The press goes where the arrow of a split button is (under a tall button's icon, at the end of a
                // small one), so the menu opens rather than the button's own command running.
                let rtl = language == "ar";
                let at = if bounds.height() > 40.0 {
                    egui::pos2(bounds.center().x, bounds.bottom() - 6.0)
                } else if rtl {
                    egui::pos2(bounds.left() + 5.0, bounds.center().y)
                } else {
                    egui::pos2(bounds.right() - 5.0, bounds.center().y)
                };
                h.event(egui::Event::PointerMoved(at));
                h.step();
                for pressed in [true, false] {
                    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                    h.step();
                }
                h.run_steps(5);
                let slug = slug(name);
                list.push_str(&format!("{n:02}\t{slug}\t{label}\n"));
                for text in texts(&h).difference(&before) {
                    words.push_str(&format!("menu-{tab_name}-{n:02}-{slug}\t{}\n", text.replace(['\n', '\t'], " ")));
                }
                h.render().unwrap().save(dir.join(format!("menu-{tab_name}-{n:02}-{slug}-{combo}.png"))).unwrap();
            }
        }
    }
    // The point-editing menu on a segment: Straight and Curved Segment are one-of rows (radio items).
    {
        let mut h = window_in(language, Some(dark), scale);
        h.state_mut().run("shape.insert", json!({"preset": "rect", "rect": [200, 380, 300, 120]})).unwrap();
        h.state_mut().run("shape.editPoints", json!({"on": true})).unwrap();
        h.run_steps(3);
        let at = h.state().canvas_view.to_screen(slideswaraq_geom::Point::new(500.0, 440.0));
        let before = texts(&h);
        h.event(egui::Event::PointerMoved(at));
        h.step();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
            h.step();
        }
        h.run_steps(5);
        list.push_str("[Edit Points]\n00\tsegment\tSegment\n");
        for text in texts(&h).difference(&before) {
            words.push_str(&format!("menu-edit-points-00-segment\t{}\n", text.replace(['\n', '\t'], " ")));
        }
        h.render().unwrap().save(dir.join(format!("menu-edit-points-00-segment-{combo}.png"))).unwrap();
    }
    std::fs::write(dir.join(format!("{combo}-menus.txt")), list).unwrap();
    std::fs::write(dir.join(format!("{combo}-menu-text.txt")), words).unwrap();
}

/// The Arabic save question is all Arabic: only the file name, isolated between FSI and PDI, may hold Latin letters
/// (0.20.10 showed the library's new English sentence with «العرض التقديمي» wedged inside it).
#[test]
fn the_arabic_save_question_has_no_english() {
    let mut h = window("ar");
    h.state_mut().session.execute("file.properties", &json!({"title": "Quarterly Plan"})).unwrap();
    h.state_mut().run("app.dialog", json!({"id": "close"})).unwrap();
    h.run_steps(5);
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    let question = h
        .query_all_by_label_contains("حفظ التغييرات")
        .find_map(|node| node.accesskit_node().label().map(|label| label.to_string()))
        .expect("the Arabic save question is open");
    let question = question.as_str();
    // The library isolates every filled-in value (the kind word and the file name) between FSI (U+2068) and PDI
    // (U+2069), the name maybe twice over; the text outside every isolate must be Arabic, and the name is one of them.
    let (mut depth, mut outside, mut isolated, mut current) = (0usize, String::new(), Vec::new(), String::new());
    for c in question.chars() {
        match c {
            '\u{2068}' => depth += 1,
            '\u{2069}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    isolated.push(std::mem::take(&mut current));
                }
            }
            c if depth > 0 => current.push(c),
            c => outside.push(c),
        }
    }
    assert!(!outside.chars().any(|c| c.is_ascii_alphabetic()), "Latin letters outside the file name: {question:?}");
    // The name the title bar shows («عرض تقديمي 1» for a new Arabic deck), not the English default.
    let name = crate::i18n::doc_title(&h.state().session.active().unwrap().title());
    assert!(isolated.iter().any(|part| *part == name), "the file name {name:?} is isolated: {question:?}");
    assert!(question.trim_end().ends_with('؟'), "an Arabic question mark ends it: {question:?}");
}

/// A semibold Arabic run is set heavier than a regular one with the real fonts and stack (the menu heading «دخول»
/// drew at regular weight in the 0.20.12 gate). Prints both chains, for tracing which face draws the glyphs.
#[test]
fn arabic_semibold_is_set_heavier() {
    if std::env::var_os("WARAQ_FONTS_DIR").is_none() {
        return;
    }
    let mut h = window("ar");
    h.run_steps(3);
    let semibold = egui::FontFamily::Name("semibold".into());
    let chains = h.ctx.fonts(|fonts| {
        let families = &fonts.definitions().families;
        [egui::FontFamily::Proportional, semibold.clone()].map(|family| format!("{family:?}: {:?}", families.get(&family)))
    });
    let width = |h: &Harness<'_, SlideApp>, family: egui::FontFamily| {
        h.ctx.fonts_mut(|fonts| fonts.layout_no_wrap("دخول المقطع".into(), egui::FontId::new(14.0, family), egui::Color32::WHITE).size().x)
    };
    let (regular, heavy) = (width(&h, egui::FontFamily::Proportional), width(&h, semibold));
    println!("arabic semibold: regular {regular} semibold {heavy}\n{}\n{}", chains[0], chains[1]);
    assert!((heavy - regular).abs() > 0.1, "semibold Arabic is set at the regular weight ({regular} = {heavy})\n{}\n{}", chains[0], chains[1]);
}
