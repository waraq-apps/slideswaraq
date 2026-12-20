//! Pictures of the Arabic interface (and one English for comparison), for a person to review before a release. Writes PNG files into
//! `SLIDESWARAQ_ARABIC_SCREENS`; does nothing when it is unset.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use egui_kittest::Harness;
use serde_json::json;
use slideswaraq_engine::Session;

use crate::test_harness::harness_with;
use crate::{Services, SlideApp};

fn window(language: &str) -> Harness<'static, SlideApp> {
    window_in(language, None, 1.0)
}

/// The window in `language`, drawn light or dark (`None` leaves the default) at `scale` times the display's points.
fn window_in(language: &str, dark: Option<bool>, scale: f32) -> Harness<'static, SlideApp> {
    let mut session = Session::with_new();
    session.execute("slide.layout", &json!({"layout": "blank"})).unwrap();
    session
        .execute("shape.insert", &json!({"preset": "rect", "rect": [80, 120, 800, 220], "text": "عروض ورق: مرحباً بالعالم ١٢٣ 2026\nSlidesWaraq (PPTX)"}))
        .unwrap();
    let mut h = harness_with(session, Services::default(), Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_pixels_per_point(scale).with_step_dt(1.0 / 60.0), |platform| {
        platform.host = waraq::host::Host::builder(waraq::host::AppInfo { id: "slideswaraq", name: "SlidesWaraq", version: env!("CARGO_PKG_VERSION") })
            .files(Arc::new(waraq::host::ScriptedFiles::new()))
            .i18n(crate::i18n::host_i18n())
            .commands(crate::i18n::host_commands())
            .build();
    });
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

/// Every language, light and dark, at 100% and 150%: the pictures the design gate checks.
#[test]
fn gate_screens() {
    let Some(dir) = std::env::var_os("SLIDESWARAQ_GATE_SCREENS").map(std::path::PathBuf::from) else { return };
    let _gpu = crate::gpu_lock::gpu_lock();
    std::fs::create_dir_all(&dir).unwrap();
    let screens: [(&str, Option<(&str, serde_json::Value)>); 7] = [
        ("home", None),
        ("settings", Some(("app.preferences", json!({})))),
        ("account", Some(("app.backstage", json!({"page": "account"})))),
        ("about", Some(("app.about", json!({})))),
        ("save-prompt", Some(("app.dialog", json!({"id": "close"})))),
        ("info", Some(("app.backstage", json!({"page": "info"})))),
        ("new", Some(("app.backstage", json!({"page": "new"})))),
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
            h.render().unwrap().save(dir.join(format!("{combo}-{name}.png"))).unwrap();
        }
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
    }
}
