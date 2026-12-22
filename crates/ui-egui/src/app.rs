pub(crate) mod catalog;
pub(crate) mod scheme;

use super::services::Services;
use super::state::{FilePlace, FilePurpose, LocatedPlace, RECENT_MAX, ViewMode};
#[cfg(not(target_arch = "wasm32"))]
use super::updates_ui;
use super::{
    AnimPreview, FileTarget, HashMap, InputTarget, Perf, Platform, Session, SlideApp, Target, UiRequest, Value, backstage, dialogs, doc_window, json,
    media, menus, preview, qat, ribbon, show, sorter, status, toast,
};
use waraq::ui::contract::{Bind, CommandSet as _, Tracked};
use waraq::ui::runtime::commands::{CommandGate, CommandInput};
use waraq::ui::runtime::env::{Scale, WindowKey};
use waraq::ui::runtime::frame::FrameInput;
use waraq::ui::runtime::windows::WindowHost;
use waraq::ui::shell::{AppShell, PageKind, Slot, SlotSize, embed};

mod clipboard;
mod commands;
mod control;
pub(crate) mod files;
mod frame;
mod input;
mod keys;
mod playback;

pub(crate) use commands::GRID_SPACING_RANGE;
pub(crate) use control::AgentInput;
pub(crate) use files::FileOperation;
#[cfg(test)]
pub(crate) use files::web_image_files;
pub(crate) use keys::QAT_CLAIMS;
pub use keys::key_name;
pub(crate) use playback::second_display;

/// How long a transient status message stays visible.
const STATUS_LINGER_MS: f64 = 6000.0;

/// A startup failure while installing the runtime or building the command catalogue.
#[derive(Debug)]
#[non_exhaustive]
pub enum AppError {
    /// The runtime could not be installed.
    Install(waraq::ui::runtime::InstallError),
    /// The initial command catalogue could not be built.
    Catalog(String),
}

impl From<waraq::ui::runtime::InstallError> for AppError {
    fn from(error: waraq::ui::runtime::InstallError) -> Self {
        Self::Install(error)
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Install(error) => write!(f, "{error}"),
            Self::Catalog(error) => f.write_str(error),
        }
    }
}

impl std::error::Error for AppError {}

/// The app's font stack: the embedded waraq-fonts faces, egui's monochrome emoji face as the fallback for every
/// family (the comment reactions and other emoji text) and Hack for symbols such as ◀. Every window that draws the
/// app's text installs this one.
pub(crate) fn ui_fonts() -> waraq::ui::fonts::UiFonts<'static> {
    let faces: Vec<_> = slideswaraq_fonts::WARAQ_FONTS
        .iter()
        .map(|face| waraq::ui::fonts::EmbeddedFace {
            family: face.family,
            style: face.style,
            scripts: face.scripts,
            index: 0,
            bytes: face.bytes,
            role: None,
        })
        .collect();
    // waraq-fonts has no emoji face.
    let mut emoji = waraq::ui::fonts::Emoji::default();
    emoji.monochrome = waraq::ui::fonts::noto_emoji();
    waraq::ui::fonts::UiFonts::new(&waraq::ui::fonts::I18nScripts)
        .waraq_faces(&faces)
        .emoji(emoji)
        .egui_face("Hack", &[waraq::ui::fonts::FontRef::proportional()])
}

/// The settings store options for `location`: the portable or configured folder, and the legacy files.
fn settings_options(location: waraq::settings::Location) -> waraq::settings::OpenOptions<crate::settings::DeckSettings> {
    let mut options = waraq::settings::OpenOptions::<crate::settings::DeckSettings>::new(location);
    #[cfg(not(target_arch = "wasm32"))]
    {
        use waraq::settings::Settings as _;
        let portable = waraq::settings::Portable {
            markers: crate::settings::DeckSettings::PORTABLE_MARKERS,
            dir: crate::settings::DeckSettings::PORTABLE_DIR,
        };
        let resolved = waraq::settings::paths::resolve_named(
            crate::settings::DeckSettings::APP_ID,
            crate::settings::DeckSettings::FOLDER_NAME,
            &portable,
            &options.location,
            &options.probe,
        );
        if let Some(dir) = resolved.dir {
            options.location = waraq::settings::Location::Dir(dir.clone());
            options.legacy = crate::settings::legacy(&dir);
        } else {
            options.location = waraq::settings::Location::Memory;
        }
    }
    #[cfg(target_arch = "wasm32")]
    if options.location != waraq::settings::Location::Memory {
        options.legacy = crate::settings::legacy(std::path::Path::new(""));
    }
    options
}

/// The window and taskbar name before the window exists: «عروض ورق» when the saved (or default) interface language is Arabic.
pub fn window_name(location: waraq::settings::Location, english: &'static str) -> String {
    let (store, _) = waraq::settings::SettingsStore::open_with(settings_options(location));
    let saved = store.get().clone().sanitized();
    if crate::i18n::Lang::from_pref(&saved.ui.language).code() == "ar" { "عروض ورق".to_string() } else { english.to_string() }
}

impl SlideApp {
    /// Installs one window's runtime, fonts, host services and persisted preferences.
    pub fn new(ctx: &egui::Context, platform: Platform) -> Result<Self, AppError> {
        let Platform { mut install, host, settings: location, intake, audio_out, control, frame, at_exit } = platform;
        install.jobs = Some(host.jobs_shared().clone());
        let fonts = ui_fonts().ui_language(host.language_code());
        embed::install(ctx, install, &fonts)?;
        host.clone().install(ctx);

        let options = settings_options(location);
        let (store, report) = waraq::settings::SettingsStore::open_with(options);
        // PLAN: assumed DeckSettings { ui: UiState, prefs: Prefs } (shell-w12)
        let saved = store.get().clone().sanitized();
        let mut session = Session::default();
        session.prefs = saved.prefs;
        let catalog = catalog::build(&session, 1).map_err(AppError::Catalog)?;
        let wake_ctx = ctx.clone();
        let wake = waraq::host::Wake::new(move || wake_ctx.request_repaint());
        let intake = intake.or_else(|| Some(waraq::platform::open::FileIntake::new(wake.clone()).0));
        let notices = waraq::ui::notices::NoticeCenter::new().wake(wake.clone());
        let squiggles = crate::squiggles::Squiggles::new(host.jobs_shared().clone(), wake.clone());
        #[cfg(not(target_arch = "wasm32"))]
        // PLAN: assumed OpeningJobs::new(Arc<dyn Jobs>, Wake) -> OpeningJobs (shell-w3)
        let opening_jobs = crate::opening::OpeningJobs::new(host.jobs_shared().clone(), wake);
        let mut app = Self {
            host,
            control,
            control_roots: None,
            agent_input: None,
            #[cfg(not(target_arch = "wasm32"))]
            agents: None,
            autosave: None,
            notices,
            palette_open: false,
            palette_recents: Vec::new(),
            palette_state: Default::default(),
            guide_selection: Default::default(),
            catalog,
            injected_target: None,
            twist_frame: None,
            clock: Default::default(),
            root: crate::theme::root_env(),
            #[cfg(not(target_arch = "wasm32"))]
            opening_jobs,
            dialogs: Default::default(),
            format_pane: Default::default(),
            anim_pane: Default::default(),
            fill_editor: Default::default(),
            comments_pane: Default::default(),
            pane_menu: None,
            smartart_focus: None,
            slide_reveal: None,
            insert_zoom: Default::default(),
            smooth_corners: Default::default(),
            host_answers: Vec::new(),
            icon_sheet: None,
            canvas_view: waraq::behavior::CanvasView::new(egui::Rect::NOTHING, waraq::behavior::kurbo::Point::ZERO, 1.0),
            picture: Default::default(),
            ruler_tab_kind: Default::default(),
            canvas_menu: None,
            caret_blink: None,
            selection_ime: Default::default(),
            last_fill: json!("accent1"),
            last_outline: json!("tx1"),
            table_pen: json!({"width": 1.0}),
            session,
            services: Services::default(),
            ui: saved.ui,
            squiggles,
            thesaurus_query: String::new(),
            show: None,
            anim_preview: None,
            reuse_target: None,
            media: media::MediaHost::new(audio_out),
            status: None,
            opening: None,
            fonts_noted: Default::default(),
            perf: Perf { frame_ms: 0.0, render_ms: 0.0 },
            show_instance: 0,
            eyedropper: None,
            integrated_titlebar: !matches!(frame, waraq::window::policy::Frame::Native),
            inset_titlebar: matches!(frame, waraq::window::policy::Frame::Inset(_)),
            backstage: None,
            pending_urls: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            print_previews: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            updates_rt: Default::default(),
            selpane: Default::default(),
            align_to: None,
            doc_window: None,
            sorter: Default::default(),
            recent_checked: HashMap::new(),
            account: None,
            licence: None,
            before_quit: None,
            update_control: Default::default(),
            pending_files: Vec::new(),
            host_start: None,
            store,
            intake,
            at_exit,
            left: false,
        };
        for error in report.section_errors {
            app.notify(format!("{}: {}", error.section, error.message));
        }
        Ok(app)
    }

    /// Removes temporary PDFs created for printing.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn cleanup_print_previews(&mut self) {
        self.print_previews.cleanup();
    }

    /// Holds the close request until dirty presentations have passed the closing guard.
    pub fn close_decision(&mut self) -> embed::CloseDecision {
        let dirty: Vec<_> = self.session.documents().iter().filter(|doc| doc.is_dirty()).map(|doc| doc.uid).collect();
        if !dirty.is_empty() && !self.quit_allowed() {
            // A guard left over from an earlier Close or Quit that has settled asks nothing, so holding on it kept the
            // window open with no prompt and the close took several clicks: only a live guard is left to ask.
            if !self.closing_live() {
                self.show = None;
                self.start_closing(waraq::quit::CloseScope::Quit, dirty);
            }
            embed::CloseDecision::Hold
        } else {
            embed::CloseDecision::Close
        }
    }

    /// Quits as File > Exit does, asking about unsaved presentations; once they are settled
    /// `hand_off` runs, and the window closes only if it returns true. A cancel drops it.
    pub fn quit_then(&mut self, hand_off: impl FnOnce() -> bool + 'static) {
        self.before_quit = Some(Box::new(hand_off));
        self.open_dialog("quit", serde_json::json!({}));
    }

    /// Completes the platform exit record, settings, update and preview cleanup once.
    pub fn leave(&mut self) {
        if std::mem::replace(&mut self.left, true) {
            return;
        }
        if let Some(at_exit) = self.at_exit.take() {
            at_exit();
        }
        self.sync_settings();
        if let Err(error) = self.store.flush() {
            log::error!("Could not save settings: {error}");
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.start_pending_update();
            self.cleanup_print_previews();
        }
    }

    /// Displays a transient message in the status bar.
    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), self.clock.now() * 1000.0));
    }

    /// Enables the desktop's automatic release check.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn enable_update_checks(&mut self) {
        updates_ui::enable(self);
    }

    /// Starts the prepared update helper after settings have been saved.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_pending_update(&mut self) {
        updates_ui::start_pending_update(self);
    }

    /// Posts a notice through the next shell pass, including over the File and show pages.
    pub fn notify(&mut self, msg: impl Into<String>) {
        self.notices.enqueue(waraq::ui::notices::PostedNotice::new(msg));
    }

    /// Returns a status message only while its six-second linger is active.
    pub(crate) fn fresh_status(&self) -> Option<&str> {
        let (msg, at) = self.status.as_ref()?;
        (self.clock.now() * 1000.0 - at < STATUS_LINGER_MS).then_some(msg.as_str())
    }

    /// The document count and active uid distinguish document replacement from index changes.
    pub(crate) fn docs_key(&self) -> (usize, Option<u64>) {
        (self.session.documents().len(), self.session.active().map(|d| d.uid))
    }

    /// Whether the File view is open over a presentation.
    pub fn backstage_open(&self) -> bool {
        self.backstage.is_some() && self.session.active().is_some()
    }

    /// Opens the File view on `page`, retaining its state across page navigation.
    pub fn open_backstage(&mut self, page: backstage::Page) {
        let key = self.docs_key();
        match &mut self.backstage {
            Some(b) => b.go(page),
            None => {
                // The File view takes the keyboard as it opens, so Escape returns from it and typing never reaches the
                // slide behind it, however it was opened (the shared File view answers Escape only with focus inside).
                let mut opened = backstage::Backstage::new(page, key);
                opened.focus_shown = true;
                self.backstage = Some(opened);
            }
        }
    }

    /// Returns to the presentation; the start page stays when nothing is open.
    pub fn close_backstage(&mut self) {
        if self.session.active().is_some() {
            self.backstage = None;
        }
    }

    fn sync_backstage(&mut self) {
        let key = self.docs_key();
        let has_doc = self.session.active().is_some();
        let stale = self.backstage.as_ref().is_some_and(|b| b.docs != key);
        if has_doc && stale {
            self.backstage = None;
        } else if !has_doc && (stale || self.backstage.is_none()) {
            self.backstage = Some(backstage::Backstage::new(backstage::Page::Home, key));
        }
    }

    /// Supplies commands and root values once before the frame's first input pass.
    /// Additional layout passes read that input and apply only their own events.
    pub fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Commands the keys and clicks an agent queued fire here, held to its folders.
        let roots = self.agent_scope();
        slideswaraq_engine::file_access::confine(roots.as_ref(), || self.input_pass(ctx, raw));
    }

    fn input_pass(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // The language is per thread: set it before this pass builds any label (catalog, menus, the libs' frame), not
        // only in the ui pass, so a window never draws in the language another window last left on this thread.
        crate::i18n::set_current(crate::i18n::Lang::from_pref(&self.ui.language));
        self.withdraw_if_retargeted(ctx);
        if !Self::root_viewport_admitted(ctx) {
            return;
        }
        if WindowHost::of(ctx).injected_idle() {
            self.drain_control(ctx);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(intake) = &self.intake {
            let dropped = std::mem::take(&mut raw.dropped_files)
                .into_iter()
                .map(|file| waraq::platform::open::DroppedFile {
                    path: Some(file.path().to_owned()),
                    name: file.path().file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
                    bytes: None,
                })
                .collect();
            intake.sender().dropped(dropped);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = raw;
        embed::before_input(ctx, |output| {
            for fired in &output.fired {
                self.fire(ctx, fired);
            }
            let states = Tracked::new(catalog::command_states(self));
            let commands = CommandInput::new()
                .catalog(self.catalog.clone())
                .states(&states)
                .gate(CommandGate::new(self.session.active().is_some(), |has_doc, command| {
                    *has_doc
                        || *command == waraq::ui::runtime::commands::CommandRef::from(waraq::menu::ribbon::BackstageCommands::Back)
                        || catalog::START_SCREEN.contains(&command.id.as_str())
                }))
                .paste_reads_clipboard(true);
            let commands = match crate::dialogs::shortcuts::current(&self.ui.shortcut_keys) {
                Some(overrides) => commands.overrides(overrides),
                None => commands,
            };
            // PLAN: plan error: InterfaceScale::apply is absent; runtime::frame::set_input applies this root Scale.
            let mut root = self.root.clone().scale(Scale::new(self.ui.ui_scale));
            root.mode = match self.ui.brightness {
                crate::Brightness::Auto => waraq::theme::ModeChoice::System,
                crate::Brightness::Light => waraq::theme::ModeChoice::Light,
                crate::Brightness::Dark => waraq::theme::ModeChoice::Dark,
            };
            root.direction = if crate::i18n::Lang::from_pref(&self.ui.language).rtl() { waraq::i18n::Direction::Rtl } else { waraq::i18n::Direction::Ltr };
            root.values.set(waraq::ui::primitives::FlagMark::Wave);
            root.values.set(super::state::editor_zoom_scheme(ctx.pixels_per_point()));
            let mut input = FrameInput::new(root).commands(commands);
            input.host = waraq::host::Host::try_of_ctx(ctx);
            input
        });
    }

    /// Pumps background work even while the window is hidden, then runs its one close path.
    pub fn logic(&mut self, ctx: &egui::Context) {
        let roots = self.agent_scope();
        slideswaraq_engine::file_access::confine(roots.as_ref(), || self.logic_pass(ctx));
    }

    fn logic_pass(&mut self, ctx: &egui::Context) {
        crate::i18n::set_current(crate::i18n::Lang::from_pref(&self.ui.language));
        if !Self::root_viewport_admitted(ctx) {
            return;
        }
        self.tick_hidden_show(ctx, web_time::Instant::now());
        if WindowHost::of(ctx).injected_idle() {
            self.drain_intake(ctx);
            self.poll_opening();
            #[cfg(not(target_arch = "wasm32"))]
            updates_ui::tick(self, ctx);
            self.take_file_answers();
        }
        // AutoRecover writes the app's own folder, also while an agent's input is handled.
        slideswaraq_engine::file_access::unconfined(|| self.autosave_if_due(ctx));
        self.tick_media_clock(ctx);
        // Exit work must finish before the platform quits inside this callback.
        embed::logic(ctx, || {
            let decision = self.close_decision();
            if decision == embed::CloseDecision::Close {
                self.leave();
            } else {
                // The prompt the hold starts is drawn on the next pass at once, not at the next input.
                ctx.request_repaint();
            }
            decision
        });
    }

    /// Lays out the title, ribbon, status and document, or the one active full-window page.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let roots = self.agent_scope();
        slideswaraq_engine::file_access::confine(roots.as_ref(), || self.ui_pass(ui));
        self.settle_agent_input(ui.ctx());
    }

    fn ui_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !Self::root_viewport_admitted(&ctx) {
            return;
        }
        // The language every label this pass draws is looked up in (Preferences › Language).
        let lang = crate::i18n::Lang::from_pref(&self.ui.language);
        crate::i18n::set_current(lang);
        self.session.read_only = self.licence.as_ref().is_some_and(|licence| licence.read_only());
        // waraq-ui draws its own words and `Word` labels in the host's language: a new host on a switch.
        let host_lang = crate::i18n::host_lang(lang);
        if self.host.i18n().is_some() && self.host.lang() != host_lang {
            self.host = self.host.with_lang(host_lang);
            self.host.clone().install(&ctx);
        }
        let started = waraq::platform::clock::monotonic_ms();
        self.media.sync_video_textures(&ctx);
        self.sync_backstage();
        self.keyboard(&ctx);
        self.sync_backstage();
        // The preview clock reads the frame's time once, in the pass that receives the frame's input; a rerun pass of
        // the same frame shows the same moment.
        if self.show.is_some() {
            self.anim_preview = None;
        } else if ctx.current_pass_index() == 0 && self.tick_anim_preview(ctx.input(|i| i.time)) {
            ctx.request_repaint();
        }
        let show_page = self.show.is_some();
        let page_kind = match (self.show.as_ref(), self.session.active()) {
            (Some(show), Some(doc)) => show.page_kind(&doc.doc, self.services.presenter.is_some()),
            _ => PageKind::BelowTitle,
        };
        let page_scope = if show_page { show::SHOW_SCOPE } else { waraq::menu::ribbon::BackstageCommands::SCOPE };
        let editor = !show_page && self.backstage.is_none() && self.session.active().is_some();
        AppShell::new(WindowKey::main())
            .title_bar(|_| None, |ui, cx, app| ribbon::title_bar(app, ui, cx))
            .top(Slot::new("ribbon").label("Ribbon").visible(editor).size(SlotSize::Content), |_| None, |ui, _, app| {
                ribbon::show(app, ui);
                app.licence_notice(ui);
            })
            .status(editor, |_| None, |ui, _, app| status::status_bar(app, ui))
            .page(
                show_page || self.backstage.is_some(),
                page_scope,
                |_| None,
                |ui, cx, app| {
                    if app.show.is_some() {
                        show::ui(app, ui, cx);
                    } else {
                        backstage::page(app, ui, cx);
                    }
                    app.shell_body_end(ui);
                },
            )
            .page_kind(page_kind)
            .body(|ui, _, app| {
                if app.session.active().is_some() {
                    match app.ui.view {
                        ViewMode::Sorter => sorter::show(app, ui),
                        ViewMode::NotesPage => sorter::notes_page(app, ui),
                        _ => crate::panels::show_editor(app, ui),
                    }
                }
                app.shell_body_end(ui);
            })
            .show(ui, self);
        self.perf.frame_ms = waraq::platform::clock::monotonic_ms() - started;
        self.issue_captures(ui);
    }

    fn shell_body_end(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.opening_ui(ui);
        // PLAN: assumed doc_window::show(&mut SlideApp, &mut Ui) (shell-w3)
        doc_window::show(self, ui);
        toast::note_missing_fonts(self);
        if self.palette_open {
            let entries = menus::palette_entries(&self.session);
            let env = waraq::ui::runtime::env::Env::of(ui);
            let view = env.view();
            let index = waraq::ui::menu::search::SearchIndex::new(
                &view,
                &entries,
                &waraq::ui::menu::search::Synonyms::of(&view.words::<waraq::ui::menu::search::SearchWords>()),
            );
            let out = waraq::ui::patterns::panels::CommandPalette::new(tl!("Command Palette"), &entries, &index, Bind::bound(&mut self.palette_open))
                .state(Bind::bound(&mut self.palette_state))
                .recents(Bind::bound(&mut self.palette_recents))
                .show(ui);
            if let Some(command) = out.refused {
                self.palette_open = false;
                self.set_status(waraq::ui::runtime::commands::resolve(&ctx, command).hint.as_deref().unwrap_or("Command unavailable"));
            }
        }
        if let Some(filter) = self.icon_sheet.clone()
            && !crate::icon_sheet::window(ui, &filter)
        {
            self.icon_sheet = None;
        }
        self.drain_requests();
        dialogs::pump(self, &ctx);
        self.sync_settings();
        let now = web_time::Instant::now();
        let saved = self.store.tick(now);
        if let Some(deadline) = saved.next_deadline {
            ctx.request_repaint_after(deadline.saturating_duration_since(now));
        }
        if let waraq::settings::SaveStatus::Failed(error) = saved.status {
            self.set_status(format!("Could not save settings: {error}"));
        }
        self.notices.clone().show(ui);
        for url in std::mem::take(&mut self.pending_urls) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
    }

    fn sync_settings(&mut self) {
        self.store.update(|saved| {
            saved.ui.clone_from(&self.ui);
            saved.prefs.clone_from(&self.session.prefs);
        });
    }

    /// OS arrivals wait for injected input to finish so a late file cannot retarget its events. Taking the queue
    /// empties it once; additional layout passes neither poll this queue nor replay its arrivals.
    fn drain_intake(&mut self, ctx: &egui::Context) {
        use waraq::platform::open::Intake;
        let arrivals = self.intake.as_ref().map(|intake| intake.take()).unwrap_or_default();
        for arrival in arrivals {
            match arrival {
                Intake::Open(paths) => {
                    let mut names = Vec::new();
                    for path in paths {
                        if let Some(path) = path.to_str() {
                            names.push(path.to_owned());
                        } else {
                            self.set_status("The file path is not valid Unicode; rename the file and open it again.");
                        }
                    }
                    self.open_from_system(&names);
                }
                Intake::Dropped { files, .. } => {
                    for file in files {
                        let bytes = match (file.bytes, file.path) {
                            (Some(bytes), _) => Ok(bytes.to_vec()),
                            (None, Some(path)) => match path.to_str() {
                                Some(path) => slideswaraq_engine::io::read_file_with(
                                    path,
                                    |path| self.host.files().read_metadata(std::path::Path::new(path)).map_err(|error| error.to_string()),
                                    |path| self.host.files().read(std::path::Path::new(path)).map_err(|error| error.to_string()),
                                ),
                                None => Err("The dropped file path is not valid Unicode".into()),
                            },
                            (None, None) => Err("The dropped file has no readable content".into()),
                        };
                        match bytes {
                            Ok(bytes) => self.open_or_insert_bytes(&file.name, bytes),
                            Err(error) => self.set_status(error),
                        }
                    }
                }
                Intake::Bytes { name, bytes, .. } => self.open_or_insert_bytes(&name, bytes.to_vec()),
                Intake::Quit => {
                    WindowHost::of(ctx).act(egui::ViewportId::ROOT, waraq::ui::runtime::windows::WindowAction::Close);
                }
                Intake::OpenFor { action, .. } => self.set_status(format!("Unsupported system file action: {action}")),
            }
        }
    }

    /// The canvas region in screen points, absent before its first layout.
    pub fn canvas_rect(&self) -> Option<egui::Rect> {
        let rect = self.canvas_view.rect;
        (rect.is_finite() && rect.is_positive()).then_some(rect)
    }

    /// The slide's screen bounds derived from the active document and canvas transform.
    pub fn slide_rect(&self) -> Option<egui::Rect> {
        self.canvas_rect()?;
        let doc = &self.session.active()?.doc;
        let size = doc.slide_size;
        let corners = self.canvas_view.quad(waraq::behavior::kurbo::Rect::new(0.0, 0.0, size.width, size.height));
        Some(egui::Rect::from_points(&corners))
    }

    /// Screen points per slide point, from the canvas's authoritative view.
    pub fn canvas_scale(&self) -> f32 {
        self.canvas_view.zoom as f32
    }

    fn root_viewport_admitted(ctx: &egui::Context) -> bool {
        ctx.viewport_id() == egui::ViewportId::ROOT
    }

    /// Reveals a file without blocking layout; a failure uses the window's notice policy and wake.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn reveal_file(&mut self, path: std::path::PathBuf) {
        let notices = self.notices.clone();
        self.host.jobs_shared().spawn(
            "reveal file",
            Box::new(move || {
                if let Err(error) = waraq::platform::open::reveal(&path) {
                    notices.enqueue(waraq::ui::notices::PostedNotice::new(error));
                }
            }),
        );
    }

    /// Gives Help ▸ Check for Updates the Hub's check, which the desktop shell's update bar owns.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_update_check(&mut self, check: impl FnMut(&egui::Context) -> bool + 'static) {
        self.updates_rt.hub_check = Some(Box::new(check));
    }

    /// Puts the licence lock in place.
    pub fn set_licensing(&mut self, licence: Box<dyn crate::Licensing>) {
        self.session.read_only = licence.read_only();
        self.licence = Some(licence);
    }

    /// The window title without the lock's mark: the presentation and the app's name.
    pub fn window_title_base(&self) -> String {
        let name = crate::i18n::product_name();
        match self.session.active() {
            Some(doc) => format!("{} — {name}", crate::i18n::doc_title(&doc.title())),
            None => name.to_string(),
        }
    }

    /// Whether the presentation `uid` may be written: always while licensed, once more after that.
    pub(crate) fn licence_lets_save(&mut self, uid: u64) -> bool {
        // Named by the open presentation, not its path: Save As would otherwise count as another document.
        let Some(licence) = self.licence.as_mut() else {
            return true;
        };
        let may = licence.may_save(&format!("presentation:{uid}"));
        if !may {
            licence.show_card();
            self.set_status(tl!("The licence has ended: this presentation was already saved one last time."));
        }
        may
    }

    /// Draws the lock's red bar, when there is something to say.
    pub(crate) fn licence_notice(&mut self, ui: &mut egui::Ui) {
        if let Some(licence) = self.licence.as_mut() {
            licence.notice_bar(ui);
        }
    }

    /// Draws the copyright and version line.
    pub(crate) fn licence_footer(&mut self, ui: &mut egui::Ui) {
        if let Some(licence) = self.licence.as_mut() {
            licence.footer(ui);
        }
    }

    /// What the title bar's update control shows; the desktop shell sets it each frame from the update bar.
    pub fn set_update_state(&mut self, state: crate::UpdateState) {
        self.update_control.state = state;
    }

    /// Whether the update control was pressed since the last call.
    pub fn take_update_click(&mut self) -> bool {
        std::mem::take(&mut self.update_control.clicked)
    }

    /// What File › Account tells; the desktop shell sets it from the licence.
    pub fn set_account(&mut self, account: crate::AccountInfo) {
        self.account = Some(account);
    }

    /// Opens a URL after the shell's controls have finished the pass.
    pub fn open_url(&mut self, url: &str) {
        self.pending_urls.push(url.to_owned());
    }
}
