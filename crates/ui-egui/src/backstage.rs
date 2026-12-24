//! The File tab replaces the editor until the user returns to the presentation.
//! With no document it is the start screen, showing the same Home page.
//!
//! A side menu in the app's colour, on the reading start, picks a page (Home, New, Open, Info, Save As,
//! Print, Export, Account); About,
//! Save, Close, Options and Waraq Programs act at once. Every action runs an existing command through
//! [`SlideApp::run`] or one of the app's file helpers ([`SlideApp::export_as`],
//! [`SlideApp::print_pdf`], [`SlideApp::save_as_dialog`]); the state here is UI-only and never
//! saved. Recent presentations are listed by path: nothing on disk is read until one is picked.

use waraq::menu::ribbon::{BackLook, BackstageEntry, BackstageEvent, BackstageView};
use waraq::ui::contract::{BodyCx, Gap, Show as _, ShowContainer as _};
use waraq::ui::display::Text;
use waraq::ui::layout_components::Stack;
use waraq::ui::style::TypeRole;
use egui::Ui;
use serde_json::{Value, json};

use crate::SlideApp;
use crate::icons::Icon;

mod account;
mod files;
mod info;
mod recent;
mod side;
pub(crate) mod print;

pub use account::AccountInfo;
use account::account;
pub use files::split_path;
use files::{home, new_page, open_page};
pub use info::SAVE_TYPES;
use info::{PROPERTIES, commit_props, info, save_as};
use print::{export, print};
pub use print::{print_page_size, print_params, print_slides};

/// A page of the File tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    /// Start page and recent presentations.
    Home,
    /// Blank presentations, themes and templates.
    New,
    /// File browsing and recent presentations.
    Open,
    /// Presentation metadata and properties.
    Info,
    /// A destination and format for saving.
    SaveAs,
    /// Print settings and page previews.
    Print,
    /// Copies in other formats.
    Export,
    /// The signed-in account and its licence.
    Account,
}

impl Page {
    /// Every File page accepted by the automation command.
    pub const ALL: [Page; 8] =
        [Page::Home, Page::New, Page::Open, Page::Info, Page::SaveAs, Page::Print, Page::Export, Page::Account];

    /// The id `app.backstage {page}` takes.
    pub fn id(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::New => "new",
            Page::Open => "open",
            Page::Info => "info",
            Page::SaveAs => "saveAs",
            Page::Print => "print",
            Page::Export => "export",
            Page::Account => "account",
        }
    }

    /// Resolve a File page id.
    pub fn parse(id: &str) -> Option<Page> {
        let id = id.trim();
        Page::ALL.into_iter().find(|p| p.id().eq_ignore_ascii_case(id))
    }

    /// Side-menu label and page heading.
    pub fn label(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::New => "New",
            Page::Open => "Open",
            Page::Info => "Info",
            Page::SaveAs => "Save As",
            Page::Print => "Print",
            Page::Export => "Export",
            Page::Account => "Account",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Home => Icon::Home,
            Page::New => Icon::NewFile,
            Page::Open => Icon::OpenFolder,
            Page::Info => Icon::Info,
            Page::SaveAs => Icon::SaveAs,
            Page::Print => Icon::Print,
            Page::Export => Icon::Export,
            Page::Account => Icon::Account,
        }
    }

    /// Pages about the open presentation (hidden on the start screen).
    pub fn needs_doc(self) -> bool {
        matches!(self, Page::Info | Page::SaveAs | Page::Print | Page::Export)
    }
}

/// A side-menu entry: a page, or an action that runs at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Nav {
    /// Shows a File page.
    Page(Page),
    /// Saves the active presentation.
    Save,
    /// Requests closing the active presentation.
    Close,
    /// Opens preferences above the File view.
    Options,
    /// Opens Help > About.
    About,
    /// Opens the Waraq programs' page in the browser.
    Apps,
}

impl Nav {
    fn label(self) -> &'static str {
        match self {
            Nav::Page(p) => p.label(),
            Nav::Save => "Save",
            Nav::Close => "Close",
            Nav::Options => "Options",
            Nav::About => "About",
            Nav::Apps => "Waraq Programs",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Nav::Page(p) => p.icon(),
            Nav::Save => Icon::Save,
            Nav::Close => Icon::File,
            Nav::Options => Icon::Settings,
            Nav::About => Icon::Help,
            Nav::Apps => Icon::Grid,
        }
    }
}

/// The side menu's visual groups, in their keyboard order.
pub fn entries(has_doc: bool) -> (Vec<Nav>, Vec<Nav>, Vec<Nav>) {
    let first = vec![Nav::Page(Page::Home), Nav::Page(Page::New), Nav::Page(Page::Open)];
    let document = if has_doc {
        vec![Nav::Page(Page::Info), Nav::Save, Nav::Page(Page::SaveAs), Nav::Page(Page::Print), Nav::Page(Page::Export), Nav::Close]
    } else {
        Vec::new()
    };
    (first, document, vec![Nav::Page(Page::Account), Nav::Options, Nav::About, Nav::Apps])
}

/// Print page: which slides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintScope {
    /// Every eligible slide.
    All,
    /// The active slide, including a hidden slide.
    Current,
    /// Slides named by the range field.
    Custom,
}

/// Export page: the chosen task on the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTask {
    /// A PDF copy of the presentation.
    Pdf,
    /// A PDF with several slides per page.
    Handouts,
    /// A copy in a selected presentation, text or picture format.
    FileType,
}

/// The File tab's state while it is open.
#[derive(Clone, Debug)]
pub struct Backstage {
    /// Identity of this File view, preserved across page changes.
    pub(crate) instance: std::sync::Arc<()>,
    /// The page displayed in this view.
    pub page: Page,
    /// The open presentations (count, active) when it opened: a change closes it.
    pub docs: (usize, Option<u64>),
    /// Requests focus on the shown entry for one pass; a second pass keeps only the resulting framework focus.
    pub(crate) focus_shown: bool,
    /// Search text on Home, New and Open.
    pub query: String,
    /// Home shows the pinned files rather than the recent ones.
    pinned_tab: bool,
    /// When each listed file was last changed, asked once per view.
    modified: std::collections::HashMap<String, Option<u64>>,
    /// Info: property drafts while a field is being edited.
    props: Vec<String>,
    /// Which slides the print preview and output include.
    pub print_scope: PrintScope,
    /// A one-based slide range when the scope is custom.
    pub print_range: String,
    /// `slides`, `notes`, or `h1`…`h9` (handouts with that many slides a page).
    pub print_layout: &'static str,
    /// Includes hidden slides when printing a range or the whole deck.
    pub print_hidden: bool,
    /// Draws a frame around slides in printed output.
    pub print_frame: bool,
    /// Notes and handouts: a paper id from [`slideswaraq_engine::cmd::file::PAPERS`] and its orientation.
    pub print_paper: &'static str,
    /// Uses landscape paper for notes and handouts.
    pub print_landscape: bool,
    /// Zero-based page displayed by the print preview.
    pub preview_page: usize,
    /// The selected export task.
    pub export: ExportTask,
    /// Export › Change File Type / Save As: the chosen type (an [`SAVE_TYPES`] id).
    pub file_type: &'static str,
    /// Slides per page for an exported handout.
    pub handouts_per_page: u8,
    /// Includes hidden slides in exported PDFs.
    pub pdf_hidden: bool,
    /// Export › Change File Type › PNG: leave the slide background out (#784).
    pub png_transparent: bool,
}

impl Backstage {
    /// Construct the Backstage view at a page with the current document identity, so a replaced deck
    /// can be detected.
    pub fn new(page: Page, docs: (usize, Option<u64>)) -> Backstage {
        Backstage {
            instance: std::sync::Arc::new(()),
            page,
            docs,
            focus_shown: false,
            query: String::new(),
            pinned_tab: false,
            modified: std::collections::HashMap::new(),
            props: vec![String::new(); PROPERTIES.len()],
            print_scope: PrintScope::All,
            print_range: String::new(),
            print_layout: "slides",
            print_hidden: false,
            print_frame: true,
            print_paper: "letter",
            print_landscape: false,
            preview_page: 0,
            export: ExportTask::Pdf,
            file_type: "pptx",
            handouts_per_page: 3,
            pdf_hidden: false,
            png_transparent: false,
        }
    }

    /// Show `page`, as a click in the side menu does.
    pub fn go(&mut self, page: Page) {
        if self.page != page {
            self.query.clear();
            self.preview_page = 0;
        }
        self.page = page;
    }
}

/// What a click asked for, applied after drawing.
#[derive(Default)]
struct Outcome {
    close: bool,
    page: Option<Page>,
}

/// Runs a side-menu action. Returns the page to show, or None to close the view (Some(current)
/// leaves it as it is).
fn act(app: &mut SlideApp, nav: Nav, current: Page) -> Option<Page> {
    match nav {
        Nav::Page(p) => Some(p),
        Nav::Save => {
            let files = app.host.files();
            let web = files.browser_saves() && !files.saves_to_page();
            let has_path = app.session.active().is_some_and(|d| d.path.is_some());
            if !has_path && !web {
                // An untitled presentation needs a destination before an in-place save is possible.
                return Some(Page::SaveAs);
            }
            app.save();
            let saved = app.session.active().is_some_and(|d| !d.is_dirty());
            if saved || web { None } else { Some(current) }
        }
        Nav::Close => {
            app.close_presentation();
            Some(current)
        }
        Nav::Options => {
            let _ = app.run("app.preferences", json!({}));
            Some(current)
        }
        Nav::About => {
            let _ = app.run("app.about", json!({}));
            Some(current)
        }
        Nav::Apps => {
            app.open_url(crate::WARAQ_SITE);
            Some(current)
        }
    }
}

/// The side menu's entries, captioned in the interface language each pass (the [`Nav`] keys stay English).
fn view_entries(group: Vec<Nav>) -> Vec<BackstageEntry<'static, Nav>> {
    group
        .into_iter()
        .map(|nav| match nav {
            Nav::Page(_) => BackstageEntry::page(nav, tl!(nav.label()), nav.icon().id()),
            _ => BackstageEntry::action(nav, tl!(nav.label()), nav.icon().id()),
        })
        .collect()
}

/// Shows the File view as the shell's page body.
pub(crate) fn page(app: &mut SlideApp, ui: &mut Ui, cx: &mut BodyCx<'_>) {
    let Some(mut bs) = app.backstage.take() else {
        return;
    };
    let has_doc = app.session.active().is_some();
    if !has_doc && bs.page.needs_doc() {
        bs.go(Page::Home);
    }
    let (first, document, bottom) = entries(has_doc);
    let first = view_entries(first);
    let document = view_entries(document);
    let bottom = view_entries(bottom);
    // Measuring does not consume the request: the real pass takes it once.
    let focus_shown = !waraq::ui::runtime::measure::active(ui.ctx()) && std::mem::take(&mut bs.focus_shown);
    let mut out = Outcome::default();
    // The window's mode as the framework resolved it; egui's own visuals don't follow it.
    let dark = waraq::ui::runtime::env::Env::of(ui).view().mode() == waraq::theme::Mode::Dark;
    app.licence_notice(ui);
    let shown = Stack::new()
        .theme(side::menu(dark))
        .fill()
        .show(ui, |ui, cx| {
            // Built here: the stack may run this twice, to measure and then to draw.
            let view = BackstageView::new(Nav::Page(bs.page))
                .back(has_doc)
                .back_look(BackLook::Glyph)
                .group(&first)
                .group(&document)
                .bottom(&bottom)
                .focus_shown(focus_shown);
            view.show(ui, cx, |ui, _| {
                Stack::new().theme(side::page(dark)).fill_width().gap(Gap::PageSection).show(ui, |ui, cx| {
                    // Drawn here, in the page's colours; the view's own heading would take the menu's.
                    let _ = Text::new(tl!(bs.page.label())).role(TypeRole::Title).show(ui);
                    // The Print page says a print job's outcome under its controls: not twice.
                    #[cfg(not(target_arch = "wasm32"))]
                    let said_below = bs.page == Page::Print && app.fresh_status().is_some_and(|m| app.printing.line().as_deref() == Some(m));
                    #[cfg(target_arch = "wasm32")]
                    let said_below = false;
                    if let Some(message) = app.fresh_status().filter(|_| !said_below) {
                        let _ = Text::new(message.to_owned()).tone(waraq::theme::variant::Tone::Accent).show(ui);
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                    }
                    match bs.page {
            Page::Home => home(app, ui, cx, &mut bs, &mut out),
            Page::New => new_page(app, ui, cx, &mut bs),
            Page::Open => open_page(app, ui, cx, &mut bs),
            // PLAN: assumed info(app, ui, cx, bs) (shell-w8)
            Page::Info => info(app, ui, cx, &mut bs),
            // PLAN: assumed save_as(app, ui, cx, bs, out) (shell-w8)
            Page::SaveAs => save_as(app, ui, cx, &mut bs, &mut out),
            // PLAN: assumed print(app, ui, cx, bs) (shell-w8)
            Page::Print => print(app, ui, cx, &mut bs),
            // PLAN: assumed export(app, ui, cx, bs) (shell-w8)
            Page::Export => export(app, ui, cx, &mut bs),
            Page::Account => account(app, ui),
                    }
                    if matches!(bs.page, Page::Home | Page::Account) {
                        app.licence_footer(ui);
                    }
                });
            })
        })
        .inner;
    match shown.and_then(|shown| shown.event) {
        Some(BackstageEvent::Show(Nav::Page(page))) => bs.go(page),
        Some(BackstageEvent::Act(nav)) => {
            commit_props(app, &bs);
            match act(app, nav, bs.page) {
                Some(page) => out.page = Some(page),
                None => out.close = true,
            }
        }
        Some(BackstageEvent::Back) => out.close = has_doc,
        _ => {
            // Escape returns to the presentation even when the keyboard is still on the slide behind the File view
            // (the shared view answers Escape only with focus inside it); a dialog or menu on top takes it first.
            // Plain Escape arrives as the window's routed Cancel intent, not as a key event.
            if has_doc
                && !waraq::ui::runtime::measure::active(ui.ctx())
                && !crate::dialogs::modal_open(ui.ctx())
                && !egui::Popup::is_any_open(ui.ctx())
                && waraq::ui::runtime::keys::with_window_intents(ui.ctx(), false, |intents| {
                    intents.take(waraq::ui::runtime::keys::Intent::Cancel)
                })
            {
                out.close = true;
            }
        }
    }
    if let Some(page) = out.page {
        bs.go(page);
    }
    // A page command can replace the deck or open another File view during the callback.
    if out.close && has_doc {
        if app.backstage.as_ref().is_none_or(|current| std::sync::Arc::ptr_eq(&current.instance, &bs.instance)) {
            app.close_backstage();
        }
    } else if app.backstage.is_none() && app.docs_key() == bs.docs {
        app.backstage = Some(bs);
    }
}

#[cfg(test)]
mod tests;
