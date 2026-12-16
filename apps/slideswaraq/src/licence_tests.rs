//! The licence lock with a signed test licence: an ended one opens presentations for reading only, with one last
//! save and PDF export, and the owner's never locks.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use base64::{Engine, engine::general_purpose::STANDARD};
use p256::ecdsa::{Signature, SigningKey, signature::Signer};
use serde_json::json;
use waraq_licence::net::NoNetwork;
use waraq_licence::token::{b64url, format_day};
use waraq_licence::ui::{AppName, Gate, Lang};
use waraq_licence::{Config, Licence};

use super::*;

const DAY: i64 = 86_400;

fn scratch(name: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("slideswaraq-licence-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A gate whose saved licence is `plan`, ending `end_days` from today (None = no end).
fn gate_with(plan: &str, end_days: Option<i64>) -> Gate {
    let key = SigningKey::from_slice(&[7u8; 32]).unwrap();
    let public = key.verifying_key().to_encoded_point(false);
    let mut config = Config::new("slides", env!("CARGO_PKG_VERSION"));
    config.data_dir = scratch("data");
    config.bypass = false;
    config.test_key = None;
    config.public_key = STANDARD.encode(&public.as_bytes()[1..]);
    let licence = Licence::with_transport(config, Arc::new(NoNetwork));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let today = now.div_euclid(DAY);
    let end = end_days.map(|days| format_day(today + days));
    let payload = json!({ "v": 1, "sub": "name@example.com", "name": "Someone", "deviceId": licence.device_id(),
        "products": { "slides": { "plan": plan, "start": format_day(today - 200), "end": end } },
        "iat": now - 60, "checkBy": null });
    let body = b64url(payload.to_string().as_bytes());
    let signature: Signature = key.sign(body.as_bytes());
    assert!(licence.accept(&format!("{body}.{}", b64url(&signature.to_bytes()))));
    let mut gate = Gate::with_licence(Arc::new(licence), AppName::new("SlidesWaraq", "عروض ورق"));
    let ctx = egui::Context::default();
    for _ in 0..200 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            gate.show(ui, Lang::Ar);
        });
        out.textures_delta.clear();
        if gate.settled() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(gate.settled());
    gate
}

/// The app with one open presentation, then the lock put in place.
fn app_with(plan: &str, end_days: Option<i64>) -> (SlideApp, Rc<RefCell<Gate>>) {
    let install = InstallSpec::new(ShellInfo::default(), Arc::new(waraq::window::system::SystemWindows));
    let (platform, _panels) = desktop_platform(install, Location::Memory, Wake::none(), None);
    let mut app = SlideApp::new(&egui::Context::default(), platform).unwrap();
    app.run("file.new", json!({})).unwrap();
    let gate = Rc::new(RefCell::new(gate_with(plan, end_days)));
    app.set_licensing(Box::new(Lock(gate.clone())));
    (app, gate)
}

fn shapes(app: &SlideApp) -> usize {
    app.session.active().unwrap().doc.slides[0].shapes.len()
}

#[test]
fn an_ended_licence_reads_saves_once_and_exports_pdf_only() {
    let (mut app, gate) = app_with("1y", Some(-20));
    assert!(gate.borrow().is_read_only());
    assert!(gate.borrow().window_title(&app.window_title_base(), Lang::Ar).ends_with("(غير مرخّص)"));
    let before = shapes(&app);
    assert!(app.run("shape.insert", json!({"preset": "rect", "rect": [10, 10, 100, 100]})).is_err());
    assert!(app.run("edit.undo", json!({})).is_err());
    assert!(app.run("file.new", json!({})).is_err());
    assert_eq!(shapes(&app), before, "nothing was drawn");

    let dir = scratch("files");
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
    app.run("file.export", json!({"path": path("copy.pdf"), "format": "pdf"})).unwrap();
    assert!(app.run("file.export", json!({"path": path("copy.pptx"), "format": "pptx"})).is_err());
    app.run("file.save", json!({"path": path("last.pptx")})).unwrap();
    assert!(app.run("file.save", json!({"path": path("again.pptx")})).is_err(), "one last save only");
    assert!(!dir.join("again.pptx").exists());
}

#[test]
fn the_owner_is_never_read_only() {
    let (mut app, gate) = app_with("owner", None);
    assert!(!gate.borrow().is_read_only());
    assert!(!app.session.read_only);
    assert!(!gate.borrow().window_title(&app.window_title_base(), Lang::Ar).contains("غير مرخّص"));
    let before = shapes(&app);
    app.run("shape.insert", json!({"preset": "rect", "rect": [10, 10, 100, 100]})).unwrap();
    assert_eq!(shapes(&app), before + 1);
    let dir = scratch("owner");
    for name in ["a.pptx", "b.pptx"] {
        app.run("file.save", json!({"path": dir.join(name).to_string_lossy()})).unwrap();
    }
}
