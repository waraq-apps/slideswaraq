//! SlidesWaraq's presentation frontend over the engine and Waraq's window shell.
//!
//! Ribbon actions, shortcuts, the palette and automation share [`SlideApp::run`].
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

/// Interface text in the current language: `tl!("Insert")`. See [`i18n`].
#[macro_export]
macro_rules! tl {
    ($s:expr) => {
        $crate::i18n::t($s)
    };
}

/// SlidesWaraq's identity for the update prompt and installed application menu.
#[cfg(not(target_arch = "wasm32"))]
pub const UPDATE_APP: waraq::update::app::App = waraq::update::app::App {
    icon_png: Some(include_bytes!("../../../assets/app-icon/hicolor/128x128/apps/com.waraqapps.slideswaraq.png")),
    accent: Some([0xf0, 0x7a, 0x1e]),
    ..waraq::update::suite::SLIDESWARAQ
};

/// Agents in the open window through the Waraq Hub's switch (desktop).
#[cfg(not(target_arch = "wasm32"))]
pub mod agents;
pub mod backstage;
pub mod canvas;
mod licensing;
pub mod confined_files;
pub mod control;
pub mod dialogs;
pub mod doc_window;
pub mod eyedropper;
pub mod flavor;
pub mod i18n;
pub mod icons;
pub mod media;
pub mod menus;
pub mod opening;
pub mod os_window;
pub mod panels;
/// Platform choices supplied by native and browser entry points.
pub mod platform;
pub mod presenter;
/// Presenter content shared with the browser popup.
pub mod presenter_view;
#[cfg(not(target_arch = "wasm32"))]
pub mod printing;
pub mod ribbon;
pub mod settings;
pub mod show;
pub mod sorter;
pub mod status;
pub mod textures;
pub mod theme;
/// Document thumbnail sources shared by the editor and show views.
pub mod thumb_source;
pub mod toast;
pub mod uifonts;

mod app;
mod icon_sheet;
mod services;
mod state;

use std::collections::HashMap;

use slideswaraq_engine::{Session, Target, UiRequest};
use slideswaraq_model::{LayoutId, MasterId, SlideId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[cfg(test)]
use app::web_image_files;
pub use app::{AppError, key_name, window_name};
use canvas::preview;
pub use canvas::squiggles;
#[cfg(not(target_arch = "wasm32"))]
use dialogs::updates_ui;
pub use panels as panes;
pub use panels::{animtimeline, fillui, notes, selpane, thumbs};
pub use platform::Platform;
pub use ribbon::qat;
pub use services::Services;
use state::FilePlace;
pub use state::{Brightness, RECENT_MAX, UiState, ViewMode, ZOOM_RANGE};

/// The presentation and stable place captured when a file request started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FileTarget {
    Absent,
    Document { doc: u64, place: FilePlace },
}

/// A ticket keeps its operation and destination even when the active document changes.
struct PendingFile {
    ticket: waraq::host::PickId,
    operation: app::FileOperation,
    target: FileTarget,
}

/// Measurements exposed by the window's performance display.
pub struct Perf {
    /// Time spent laying out and painting the app, in milliseconds.
    pub frame_ms: f64,
    /// Time spent rendering the slide picture, in milliseconds.
    pub render_ms: f64,
}

/// Playhead for the in-canvas animation preview.
struct AnimPreview {
    uid: u64,
    slide: usize,
    /// Editing replaces this slide and ends its preview.
    slide_ptr: usize,
    started: Option<f64>,
    from: f64,
    elapsed: f64,
    held: Option<f64>,
    timeline: slideswaraq_anim::Timeline,
}

/// The app identity to which the runtime's injected input belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InputTarget {
    documents: usize,
    active: Option<u64>,
    slide: Option<usize>,
    view: ViewMode,
    zoom: Option<u32>,
    canvas: Option<[u32; 4]>,
    canvas_scale: u32,
    dialog: Option<waraq::ui::dialog::DialogId>,
    palette_open: bool,
    palette_state: Option<egui::Id>,
    backstage: Option<egui::Id>,
    ribbon_tab: egui::Id,
    ribbon_collapsed: bool,
    ribbon_scroll: u64,
    show: Option<show::ShowInputState>,
    opening: Option<u64>,
}

/// Presentation sessions and the transient state of their window.
pub struct SlideApp {
    /// Shared services also installed on the window context.
    pub(crate) host: waraq::host::Host,
    control: Option<waraq::automation::control::ControlChannel>,
    /// The folders the control channel's requests may read and write: the agent folders while the
    /// channel is the agents link's ([`agents`]), `None` (anywhere) for `--control`.
    control_roots: Option<std::sync::Arc<slideswaraq_engine::file_access::AutomationRoots>>,
    /// The agent folders kept in force while input an agent queued is still to be handled: the
    /// commands its keys and clicks fire run in later passes ([`SlideApp::agent_scope`]).
    agent_input: Option<app::AgentInput>,
    /// The agents link while the Waraq Hub's switch may let agents in ([`SlideApp::with_agents`]).
    #[cfg(not(target_arch = "wasm32"))]
    agents: Option<Box<agents::Agents>>,
    autosave: Option<waraq::platform::autosave::Autosave>,
    notices: waraq::ui::notices::NoticeCenter,
    palette_open: bool,
    palette_recents: Vec<waraq::ui::runtime::commands::CommandRef>,
    palette_state: waraq::ui::patterns::panels::PaletteState,
    /// Guide selection scoped to the active document and its guide list.
    pub(crate) guide_selection: canvas::guides::GuideSelection,
    catalog: waraq::ui::runtime::commands::AppCatalog,
    injected_target: Option<InputTarget>,
    /// The frame a trackpad twist last turned the selection in; a repeat pass of that frame carries no
    /// twist and must not end the gesture.
    twist_frame: Option<u64>,
    /// The slide text editor that already asked for the keyboard; it asks once per edit session, so a
    /// later click on a ribbon control keeps its focus.
    clock: waraq::platform::clock::Clock,
    /// The token-size configuration keeps one identity across frames.
    root: waraq::ui::runtime::env::RootEnv,
    #[cfg(not(target_arch = "wasm32"))]
    opening_jobs: opening::OpeningJobs,
    /// Dialog requests and their active operations.
    pub(crate) dialogs: dialogs::DialogState,
    /// Format pane's transient expansion and focus state.
    pub format_pane: panels::format_shape::FormatPaneState,
    /// Animation pane's transient selection and focus state.
    pub anim_pane: panels::animation::AnimPaneState,
    /// Fill editor's active popover and stop selection.
    pub fill_editor: panels::fillui::FillEditorState,
    /// Comments pane's transient editing state.
    pub comments_pane: waraq::review::ui::CommentsPanelState,
    pane_menu: Option<(String, u64)>,
    smartart_focus: Option<usize>,
    slide_reveal: Option<SlideId>,
    /// Slide zoom insertion's pending choices.
    pub(crate) insert_zoom: ribbon::ZoomPick,
    /// Shape corner adjustments awaiting their command gesture.
    pub(crate) smooth_corners: HashMap<slideswaraq_model::ShapeId, (f64, f64)>,
    /// Answers to colour menus' host requests.
    pub host_answers: Vec<waraq::ui::runtime::requests::HostAnswer>,
    /// The open icon sheet's filter.
    pub(crate) icon_sheet: Option<String>,
    /// The editor canvas's authoritative view and geometry.
    pub canvas_view: waraq::behavior::CanvasView,
    /// The document picture and its rendered region.
    pub picture: canvas::picture::SlidePicture,
    /// Alignment of the next tab stop inserted with the ruler.
    pub ruler_tab_kind: waraq::text::ui::ruler::TabAlign,
    /// The open canvas context menu.
    pub(crate) canvas_menu: Option<canvas::context_menu::CanvasMenu>,
    /// Optional motion-mode request for the text editor host: `Some(false)` turns the caret blink off.
    pub(crate) caret_blink: Option<bool>,
    /// The input method context of the selected shape the canvas composes for (`text_host::show_selection_ime`).
    pub(crate) selection_ime: egui::ime_context::ImeContextTracker,
    /// Shape Fill's last command colour, initially Accent 1.
    pub last_fill: Value,
    /// Shape Outline's last command colour, initially Text 1.
    pub last_outline: Value,
    /// Table border pen parameters for `table.borders`.
    pub table_pen: Value,
    /// The open presentations and their engine state.
    pub session: Session,
    /// The browser presenter connection.
    pub services: Services,
    /// Persisted window preferences.
    pub ui: UiState,
    /// Spelling marks checked through the installed host's job service.
    pub squiggles: squiggles::Squiggles,
    /// The word looked up in the Thesaurus pane.
    pub thesaurus_query: String,
    /// The running slide show.
    pub show: Option<show::Show>,
    anim_preview: Option<AnimPreview>,
    reuse_target: Option<FileTarget>,
    /// Audio and video playback for editor and show commands.
    pub media: media::MediaHost,
    /// A transient status message and its monotonic timestamp in milliseconds.
    pub status: Option<(String, f64)>,
    /// A presentation being read in the background.
    pub opening: Option<opening::Opening>,
    fonts_noted: std::collections::HashSet<u64>,
    /// Frame and picture rendering measurements.
    pub perf: Perf,
    show_instance: u64,
    /// An eyedropper waiting for a sample from the slide.
    pub eyedropper: Option<eyedropper::Armed>,
    /// Whether the platform integrates its window controls into the title bar.
    pub integrated_titlebar: bool,
    /// Whether the window has the macOS inset frame, where the status bar also moves the window.
    pub inset_titlebar: bool,
    /// File view, or the start page when no presentation is open.
    pub backstage: Option<backstage::Backstage>,
    pending_urls: Vec<String>,
    /// The signed-in account, as the desktop shell reads it from the licence; File › Account shows it.
    account: Option<AccountInfo>,
    /// The licence lock, when the shell has one.
    licence: Option<Box<dyn Licensing>>,
    /// What a Quit runs once the work is settled, before the window closes; false keeps it open.
    before_quit: Option<Box<dyn FnOnce() -> bool>>,
    /// The title bar's update control: what it shows, and whether it was pressed.
    update_control: UpdateControl,
    /// File › Print: the printer controls and the jobs sent to the system spooler.
    #[cfg(not(target_arch = "wasm32"))]
    pub printing: printing::Printing,
    #[cfg(not(target_arch = "wasm32"))]
    updates_rt: updates_ui::Runtime,
    /// Selection pane: folded groups and the Shift-run anchor.
    pub selpane: selpane::State,
    pub(crate) align_to: Option<(Vec<slideswaraq_model::ShapeId>, bool)>,
    /// The second document window, while open.
    pub doc_window: Option<doc_window::DocWindow>,
    /// Slide Sorter's folded sections and inline editing state.
    pub sorter: sorter::State,
    recent_checked: HashMap<String, bool>,
    pending_files: Vec<PendingFile>,
    host_start: Option<u64>,
    store: waraq::settings::SettingsStore<settings::DeckSettings>,
    intake: Option<waraq::platform::open::FileIntake>,
    at_exit: Option<Box<dyn FnOnce()>>,
    left: bool,
}

#[cfg(test)]
mod animpane_tests;
#[cfg(test)]
mod arabic_screens_tests;
#[cfg(test)]
mod browsetheme_tests;
#[cfg(test)]
mod collection_scroll_tests;
#[cfg(test)]
mod compare_tests;
#[cfg(test)]
#[path = "datetime_tests.rs"]
mod datetime_tests;
#[cfg(test)]
mod eyedropper_tests;
#[cfg(test)]
mod field_frame_tests;
#[cfg(test)]
mod gpu_lock;
#[cfg(test)]
mod host_save_tests;
#[cfg(test)]
mod huge_deck_tests;
#[cfg(test)]
mod ime_tests;
#[cfg(test)]
mod inbox_tests;
#[cfg(test)]
mod last_color_tests;
#[cfg(test)]
mod presenter_tests;
#[cfg(test)]
mod reflection_pane_tests;
#[cfg(test)]
mod replacefonts_tests;
#[cfg(test)]
mod reuse_picker_tests;
#[cfg(test)]
mod ribbon_names_tests;
#[cfg(test)]
mod slide_size_tests;
#[cfg(test)]
mod split_button_tests;
#[cfg(test)]
pub(crate) mod test_harness;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod texture_limit_tests;
#[cfg(test)]
mod thumb_source_tests;
#[cfg(test)]
mod ui_soak_tests;
#[cfg(test)]
mod units_tests;

/// Set by the Licence command; the desktop shell takes it and opens its account window.
static LICENCE_REQUEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the Licence command ran since the last call.
pub fn take_licence_request() -> bool {
    LICENCE_REQUEST.swap(false, std::sync::atomic::Ordering::Relaxed)
}

pub use backstage::AccountInfo;

/// What the title bar's update control shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateState {
    /// Nothing is waiting: a press asks for a check.
    #[default]
    Idle,
    /// A check is running.
    Checking,
    /// An update is ready: a press restarts into it.
    Available,
}

#[derive(Default)]
struct UpdateControl {
    state: UpdateState,
    clicked: bool,
}
pub use licensing::Licensing;

/// Waraq's own site: File › Waraq Programs.
pub const WARAQ_SITE: &str = "https://waraqapps.com";

/// The Waraq Slides logo as a raster for pictures (the shared SVG renderer does not draw the logo's embedded image):
/// 128 x 128 straight-alpha RGBA, exported from the official master.
pub(crate) fn brand_mark() -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([128, 128], include_bytes!("../../../assets/app-icon/slideswaraq-mark-128.rgba"))
}
