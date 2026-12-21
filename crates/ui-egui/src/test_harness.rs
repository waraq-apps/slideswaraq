use std::sync::Arc;

use crate::{Platform, Services, Session, SlideApp};

/// Builds the production window on its own context with isolated settings and file picks.
pub(crate) fn harness(session: Session, services: Services) -> egui_kittest::Harness<'static, SlideApp> {
    harness_with(session, services, egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_step_dt(1.0 / 60.0), |_| {})
}

/// The production window with the trial's own frame body, for trials that wrap the window's pass
/// (inspection records, a discarded first pass). Derefs to the window.
pub(crate) struct Framed {
    app: SlideApp,
    frame: Box<dyn FnMut(&mut SlideApp, &mut egui::Ui)>,
}

impl std::ops::Deref for Framed {
    type Target = SlideApp;
    fn deref(&self) -> &SlideApp {
        &self.app
    }
}

impl std::ops::DerefMut for Framed {
    fn deref_mut(&mut self) -> &mut SlideApp {
        &mut self.app
    }
}

impl eframe::App for Framed {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        SlideApp::raw_input_hook(&mut self.app, ctx, raw);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        (self.frame)(&mut self.app, ui);
    }
}

/// Builds the production window on the harness's own context, running `frame` as each pass.
pub(crate) fn harness_framed(
    session: Session,
    services: Services,
    builder: egui_kittest::HarnessBuilder<Framed>,
    frame: impl FnMut(&mut SlideApp, &mut egui::Ui) + 'static,
) -> egui_kittest::Harness<'static, Framed> {
    builder.build_eframe(move |cc| Framed { app: window(cc, session, services, |_| {}), frame: Box::new(frame) })
}

/// Builds on the caller's size and clock, allowing shared file scripts or control services.
pub(crate) fn harness_with(
    session: Session,
    services: Services,
    builder: egui_kittest::HarnessBuilder<SlideApp>,
    adjust: impl FnOnce(&mut Platform),
) -> egui_kittest::Harness<'static, SlideApp> {
    builder.build_eframe(move |cc| window(cc, session, services, adjust))
}

fn window(cc: &mut eframe::CreationContext<'_>, session: Session, services: Services, adjust: impl FnOnce(&mut Platform)) -> SlideApp {
    // Test threads are reused: a new window starts in English whatever language the last test on this thread chose.
    crate::i18n::set_current(crate::i18n::Lang::EN);
    {
        let host =
            waraq::host::Host::builder(waraq::host::AppInfo { id: "slideswaraq", name: crate::flavor::app_name(), version: crate::flavor::version() })
                .files(Arc::new(waraq::host::ScriptedFiles::new()))
                .build();
        let clipboard = waraq::platform::clipboard::Clipboard::new(waraq::platform::clipboard::MemoryClipboard::default());
        let mut platform = Platform {
            install: waraq::ui::runtime::InstallSpec::new(Default::default(), Arc::new(waraq::window::system::SystemWindows))
                .app_id("slideswaraq")
                .clipboard(clipboard),
            host,
            settings: waraq::settings::Location::Memory,
            intake: None,
            audio_out: None,
            control: None,
            frame: waraq::window::policy::Frame::Native,
            at_exit: None,
        };
        adjust(&mut platform);
        let mut app = SlideApp::new(&cc.egui_ctx, platform).unwrap_or_else(|error| panic!("test window installation failed: {error}"));
        app.session = session;
        app.services = services;
        // The product starts in Arabic; tests drive the interface by its English labels, and a test of
        // another language switches to it (with the catalogs from waraq-i18n present, "ar" really is Arabic).
        app.ui.language = "en".into();
        let generation = app.catalog.generation().wrapping_add(1);
        app.catalog = super::app::catalog::build(&app.session, generation).unwrap_or_else(|error| panic!("test command catalogue failed: {error}"));
        app
    }
}

impl eframe::App for SlideApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        SlideApp::raw_input_hook(self, ctx, raw);
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        SlideApp::logic(self, ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        SlideApp::ui(self, ui);
    }
}
