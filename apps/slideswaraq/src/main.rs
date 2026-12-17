//! SlidesWaraq desktop app.
//!
//! Usage: `slideswaraq [--control <port>] [--control-token <token> | --control-token-file <path>] [--sample] [--show] [files…]`
//! A PowerPoint Show (`.ppsx`) given last starts its slide show, as a double-click does in PowerPoint.
//! `slideswaraq --help` prints the flags and exits. `slideswaraq --version` prints the version and exits.
//!
//! `--control <port>` (or `SLIDESWARAQ_CONTROL_PORT`) starts an authenticated localhost JSON-lines server.
//! Supply `--control-token` or `--control-token-file`, or use the per-launch token printed to stderr.
//! After authentication, a request and reply look like:
//! `{"id":1,"method":"ui.inspect","params":{}}` → `{"id":1,"ok":true,"result":…}`.
//! See `slideswaraq_ui_egui::control` for the methods.
//!
//! `log` records go to standard error and `<settings dir>/logs/slideswaraq.log` (`RUST_LOG` sets the
//! levels); see [`waraq::platform::logs`].
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod agent_settings;
mod app_dirs;
mod audio;
#[cfg(test)]
mod build_channel;
mod build_flavor;
#[cfg(all(unix, not(target_os = "macos")))]
mod display;
mod launch_profile;
#[cfg(test)]
mod licence_tests;
mod nightly_session;
mod platform_dir;
mod process_identity;
mod profile_root;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use waraq::automation::args::{ControlOptions, EnvNames, FlagNames, OptionsError, Source, USAGE_EXIT_CODE, control_port};
use waraq::automation::control::ControlChannel;
use waraq::automation::server::{Listening, ServerLimits, listen_with};
use waraq::behavior::placement::Defaults;
use waraq::dialogs::service::{FilePanels, FileService};
use waraq::host::target::{Backend, ShellInfo};
use waraq::host::{AppInfo, Host, Wake};
use waraq::platform::clipboard::{Clipboard, ClipboardImage, SystemClipboard};
use waraq::platform::logs::{self, LogNames};
use waraq::platform::open::FileIntake;
use waraq::settings::Location;
use waraq::ui::runtime::InstallSpec;
use waraq::ui::runtime::env::SystemReader;
use waraq::ui::runtime::windows::WindowHost;
use waraq::ui::shell::app::{AppSpec, native_options};
use waraq::ui::shell::embed;
use waraq::window::Prefix;
use waraq::window::policy::{Frame, TitleBarPref, decide_for};
use slideswaraq_ui_egui::{Platform, SlideApp};

const NAMES: LogNames = LogNames::new("slideswaraq");
const PREFIX: Prefix = Prefix::new("SLIDESWARAQ");
const ICON_128: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/128x128/apps/com.waraqapps.slideswaraq.png");

struct App {
    app: SlideApp,
    panels: FilePanels,
    _control: Option<Listening>,
    /// The licence lock; absent in tests.
    gate: Option<Rc<RefCell<waraq_licence::ui::Gate>>>,
    /// «يتوفر إصدار جديد»: a newer version on waraqapps.com, checked once a day in the background; the Hub
    /// installs it. Absent in tests.
    update_bar: Option<Rc<RefCell<waraq_update_notice::ui::UpdateBar>>>,
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.logic(ctx);
    }
    /// Forward native raw input to the wrapped application once per frame, then hand the framework
    /// runtime this frame's root values.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // egui-winit's WindowEvent::Focused arm emits WindowFocused. Only this pass's events
        // trigger a refresh; a second pass with no input cannot repeat the activation.
        if raw.events.iter().any(|event| matches!(event, egui::Event::WindowFocused(true))) {
            waraq::font_catalog::app::on_activated();
        }
        self.app.raw_input_hook(ctx, raw);
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        #[cfg(not(target_arch = "wasm32"))]
        embed::before_ui(ui.ctx(), frame);
        if let Some(gate) = self.gate.as_ref() {
            let mut gate = gate.borrow_mut();
            let lang = licence_lang();
            if gate.show(ui, lang) == waraq_licence::ui::Access::Blocked {
                return;
            }
            if slideswaraq_ui_egui::take_licence_request() {
                gate.open_account();
            }
            // «تقرير — عروض ورق (غير مرخّص)»
            gate.sync_title(ui.ctx(), &self.app.window_title_base(), lang);
            let status = gate.status();
            self.app.set_account(slideswaraq_ui_egui::AccountInfo {
                signed_in: status.signed_in(),
                name: status.name.clone(),
                email: status.email.clone(),
                days_left: status.days_left,
                end: status.end.clone(),
                owner: status.owner,
            });
        }
        if let Some(bar) = self.update_bar.as_ref() {
            let state = {
                let bar = bar.borrow();
                if bar.notice().is_some() {
                    slideswaraq_ui_egui::UpdateState::Available
                } else if bar.status() == waraq_update_notice::ui::CheckStatus::Checking {
                    slideswaraq_ui_egui::UpdateState::Checking
                } else {
                    slideswaraq_ui_egui::UpdateState::Idle
                }
            };
            self.app.set_update_state(state);
            let lang = waraq_update_notice::ui::Lang::from_tag(slideswaraq_ui_egui::i18n::current().code());
            // With the Hub the bar offers a restart: settle the work, hand over, close.
            let action = bar.borrow_mut().show(ui, lang);
            // The title bar's update control: restart into a ready update, else ask for a check.
            let pressed = self.app.take_update_click();
            let restart = matches!(action, waraq_update_notice::ui::BarAction::Restart) || (pressed && bar.borrow().notice().is_some() && bar.borrow().hub());
            if pressed && !restart {
                // The same check as Help: through the Hub when there is one, else the updater's dialog.
                let _ = self.app.run("app.checkUpdates", serde_json::json!({}));
            }
            if restart {
                let cfg = bar.borrow().config().clone();
                self.app.quit_then(move || waraq_update_notice::hand_to_hub(&cfg));
            }
        }
        self.app.ui(ui);
        self.panels.pump(Some(frame));
    }
    fn on_exit(&mut self) {
        self.app.leave();
    }
}

/// The language the licence screens are drawn in: the interface's.
fn licence_lang() -> waraq_licence::ui::Lang {
    waraq_licence::ui::Lang::from_tag(slideswaraq_ui_egui::i18n::current().code())
}

/// The licence lock as the interface asks it.
struct Lock(Rc<RefCell<waraq_licence::ui::Gate>>);

impl slideswaraq_ui_egui::Licensing for Lock {
    fn read_only(&self) -> bool {
        self.0.borrow().is_read_only()
    }
    fn may_save(&mut self, document: &str) -> bool {
        self.0.borrow_mut().may_save(document)
    }
    fn show_card(&mut self) {
        self.0.borrow_mut().show_expired_card();
    }
    fn notice_bar(&mut self, ui: &mut egui::Ui) {
        self.0.borrow_mut().notice_bar(ui, licence_lang());
    }
    fn footer(&mut self, ui: &mut egui::Ui) {
        waraq_licence::ui::footer(ui, licence_lang(), env!("CARGO_PKG_VERSION"));
    }
}

fn desktop_platform(install: InstallSpec, settings: Location, wake: Wake, at_exit: Option<Box<dyn FnOnce()>>) -> (Platform, FilePanels) {
    let (service, panels) = FileService::new(wake);
    let host = Host::builder(AppInfo {
        id: "slideswaraq",
        name: slideswaraq_ui_egui::os_window::name_for(slideswaraq_ui_egui::os_window::identity()),
        version: env!("CARGO_PKG_VERSION"),
    })
    .icon_png(ICON_128)
    // An agent's request in the open window reaches only the agent folders, also through the window's own reads and writes.
    .files(Arc::new(slideswaraq_ui_egui::confined_files::ConfinedFiles::new(Arc::new(service))))
    .i18n(slideswaraq_ui_egui::i18n::host_i18n())
    .commands(slideswaraq_ui_egui::i18n::host_commands())
    .build();
    let frame = install.frame.as_ref().map_or(Frame::Native, |decision| decision.frame.clone());
    (Platform { install, host, settings, intake: None, audio_out: None, control: None, frame, at_exit }, panels)
}

/// Saves the agent settings in `dir` (created when missing), replacing the file in one step, so a
/// `slideswaraq-cli mcp` reading it at the same time sees the old or the new settings, never half.
fn write_agent_settings(dir: &std::path::Path, settings: &waraq::automation::agents::AgentSettings) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_vec_pretty(settings).map_err(std::io::Error::other)?;
    let partial = dir.join(format!("{}.{}.tmp", agent_settings::SETTINGS_FILE, std::process::id()));
    std::fs::write(&partial, text)?;
    std::fs::rename(&partial, dir.join(agent_settings::SETTINGS_FILE)).inspect_err(|_| {
        let _ = std::fs::remove_file(&partial);
    })
}

/// Agents in the open window (`slideswaraq_ui_egui::agents`): while the Waraq Hub's switch
/// names SlidesWaraq, the window serves agents on loopback and publishes the connection in its
/// settings folder `dir`, where `slideswaraq-cli mcp` finds it. A connection file a crashed run left
/// is removed first. With `--control` (`launched`, the server it started, or `None` when it
/// couldn't listen) that channel serves the whole run and the link stays off.
fn agents_link(ctx: &egui::Context, dir: std::path::PathBuf, control: bool, launched: Option<&Listening>) -> slideswaraq_ui_egui::agents::Agents {
    use waraq::automation::agents::{AgentSwitch, remove_stale_connection};
    use slideswaraq_ui_egui::agents::{Agents, LAUNCHER_APP_ID, SaveFn};
    remove_stale_connection(&dir);
    let switch = AgentSwitch::watch(LAUNCHER_APP_ID, {
        let ctx = ctx.clone();
        move || ctx.request_repaint()
    });
    let save_dir = dir.clone();
    let save: SaveFn = Box::new(move |settings| {
        write_agent_settings(&save_dir, settings).map_err(|e| format!("couldn't save the agent settings in {}: {e}", save_dir.display()))
    });
    let version = format!("SlidesWaraq {}", slideswaraq_ui_egui::flavor::version());
    let agents = Agents::new(Some(dir.clone()), version, switch, agent_settings::read_settings(&dir), save);
    if control { agents.launched_with_control(launched.map(|l| l.addr.port())) } else { agents }
}

fn decode_png(bytes: &[u8]) -> Option<ClipboardImage> {
    let rgba = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.into_rgba8();
    Some(ClipboardImage { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() })
}

const USAGE: &str = "\
Usage: slideswaraq [--control PORT] [--control-token TOKEN | --control-token-file PATH] [--sample] [--show] [FILE...]

  --control PORT           JSON control server on 127.0.0.1:PORT
  --control-token TOKEN    authenticate with a 64-character hexadecimal token
  --control-token-file PATH  read the control token from a file
  --sample                 open the sample presentation
  --show                   start the slide show
  --help, -h               print this help and exit
  --version, -V            print the version and exit

A PowerPoint Show (.ppsx) given last starts its slide show.
";

enum Startup {
    Help,
    Version,
    Run { control: ControlOptions, files: Vec<String>, sample: bool, show: bool },
}

/// `--help` and `--version` leave before the window and the log file.
fn startup(nightly: bool, args: impl IntoIterator<Item = String>) -> Result<Startup, String> {
    let mut flags = ControlOptions::default();
    let mut files = Vec::new();
    let mut sample = false;
    let mut show = false;
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            // The Nightly Launcher form: everything after the delimiter is a file.
            "--" => {
                files.extend(args.by_ref());
                break;
            }
            "--control" | "--control-token" | "--control-token-file" => {
                let value = args.next().ok_or_else(|| format!("a value is required for '{a}'"))?;
                match a.as_str() {
                    "--control" => {
                        let port =
                            control_port(&value).map_err(|_| OptionsError::NotAPort { value, shown: "--control <PORT>".into() }.to_string())?;
                        flags.port = Some(port);
                        flags.sources.port = Some(Source::Flag);
                    }
                    "--control-token" => {
                        flags.token = Some(value);
                        flags.sources.token = Some(Source::Flag);
                    }
                    _ => {
                        flags.token_file = Some(value.into());
                        flags.sources.token_file = Some(Source::Flag);
                    }
                }
            }
            "--sample" => sample = true,
            "--show" => show = true,
            "--version" | "-V" => return Ok(Startup::Version),
            "--help" | "-h" => return Ok(Startup::Help),
            // The process serial number older macOS adds when Finder launches the app.
            a if a.starts_with("-psn_") => {}
            _ => files.push(a),
        }
    }
    let names = EnvNames::for_app("SLIDESWARAQ");
    let control = if nightly {
        ControlOptions::merged(flags, ControlOptions::default())
    } else {
        ControlOptions::resolve(flags, &names).map_err(|e| e.to_string())?
    };
    control.check(&FlagNames::default(), &names).map_err(|e| e.to_string())?;
    Ok(Startup::Run { control, files, sample, show })
}

fn app_icon() -> Option<egui::IconData> {
    // The window icon follows the compiled channel, so a Nightly window is not the stable icon.
    #[cfg(slideswaraq_nightly_v1)]
    let png: &[u8] = include_bytes!("../../../assets/app-icon/slideswaraq-nightly.png");
    #[cfg(not(slideswaraq_nightly_v1))]
    let png: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/com.waraqapps.slideswaraq.png");
    eframe::icon_data::from_png_bytes(png).map_err(|e| log::warn!("app icon: {e}")).ok()
}

/// Select the immutable launch profile before any startup service or side effect.
fn prepare_launch() -> Option<Vec<std::ffi::OsString>> {
    // The trusted Launcher protocol (or direct nightly self-isolation) is decided before
    // logger/crash/update/font/prefs access.
    let argv: Vec<_> = std::env::args_os().skip(1).collect();
    // Preserve standalone version probes in environments without a resolvable profile directory.
    if build_flavor::COMPILED == build_flavor::BuildFlavor::NightlyV1
        && argv.len() == 1
        && argv.first().is_some_and(|arg| arg == "--version" || arg == "-V")
    {
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), "SlidesWaraq {}", build_flavor::version(build_flavor::COMPILED, slideswaraq_ui_egui::flavor::version()));
        return None;
    }
    let early = launch_profile::prepare(build_flavor::COMPILED, argv).unwrap_or_else(|error| {
        report_launch_profile_error(&error.to_string());
        std::process::exit(2)
    });
    // Plain `--version`, or the Launcher's `--launch-profile nightly-v1 --profile-root <dir>
    // [--] --version`: answered before process identity, IPC or any window.
    if build_flavor::COMPILED == build_flavor::BuildFlavor::NightlyV1 && early.is_version_query() {
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), "SlidesWaraq {}", build_flavor::version(build_flavor::COMPILED, slideswaraq_ui_egui::flavor::version()));
        return None;
    }
    if let Err(error) = initialize_nightly_process_identity() {
        report_launch_profile_error(&error.to_string());
        std::process::exit(2);
    }
    let identity = if early.profile.is_nightly() {
        slideswaraq_ui_egui::os_window::LaunchIdentity::NightlyV1
    } else {
        slideswaraq_ui_egui::os_window::LaunchIdentity::Stable
    };
    if let Err(error) = slideswaraq_ui_egui::os_window::select_identity(identity) {
        report_launch_profile_error(&error);
        std::process::exit(2);
    }

    Some(early.passthrough_args)
}

fn initialize_nightly_process_identity() -> Result<(), process_identity::IdentityError> {
    process_identity::initialize(
        build_flavor::COMPILED == build_flavor::BuildFlavor::NightlyV1,
        slideswaraq_ui_egui::os_window::id_for(slideswaraq_ui_egui::os_window::LaunchIdentity::NightlyV1),
    )
}

/// Whether a refusal may also open a native message box. Standard error always carries the reason;
/// this only adds a box where one renders without the app's event loop. Never on macOS: rfd's alert
/// there needs the AppKit run loop this start has not reached, so a refused nightly launch hung in
/// an invisible modal instead of exiting (GridWaraq Mac smoke, 2026-11-26).
fn refusal_dialog(flavor: build_flavor::BuildFlavor, desktop_session: bool, macos: bool) -> bool {
    build_flavor::needs_native_error(flavor, desktop_session) && !macos
}

fn report_launch_profile_error(error: &str) {
    eprintln!("SlidesWaraq launch profile: {error}");
    let desktop_session = cfg!(windows)
        || cfg!(target_os = "macos")
        || (cfg!(target_os = "linux") && ["DISPLAY", "WAYLAND_DISPLAY"].into_iter().any(|key| std::env::var_os(key).is_some_and(|v| !v.is_empty())));
    if refusal_dialog(build_flavor::COMPILED, desktop_session, cfg!(target_os = "macos")) {
        if let Err(error) = initialize_nightly_process_identity() {
            eprintln!("SlidesWaraq launch profile: {error}");
            return;
        }
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        let _ = rfd::MessageDialog::new()
            .set_title("SlidesWaraq Nightly")
            .set_description(error)
            .set_level(rfd::MessageLevel::Error)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}

/// Install logging, parse startup arguments and environment, launch the native app, and
/// propagate an eframe startup failure.
/// The log folder's name in the profile (and the config folder), which the profile check expects.
pub(crate) const LOG_DIR: &str = "logs";

fn main() -> eframe::Result {
    let Some(arguments) = prepare_launch() else { return Ok(()) };
    let nightly = launch_profile::current().is_nightly();
    // Nightly session health: the record names this window's owner and survives an abnormal end.
    let (watch, session_unavailable) = nightly_session::Session::begin_with_health(
        launch_profile::current().root(),
        slideswaraq_ui_egui::flavor::version(),
        option_env!("SLIDESWARAQ_BUILD_SHA"),
    )
    .unwrap_or_else(|error| {
        eprintln!("SlidesWaraq Nightly session state: {error}");
        (None, false)
    });
    let previous_unclean = watch.as_ref().is_some_and(nightly_session::Session::previous_unclean);
    let session: nightly_session::Shared = std::sync::Arc::new(std::sync::Mutex::new(watch));
    let notice_shown = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let exit_session = session.clone();
    let exit_notice = notice_shown.clone();
    // The engine's first Session chains its panic hook to the platform crash hook.
    let logger = logs::install(NAMES);
    logs::crash::install("SlidesWaraq", env!("CARGO_PKG_VERSION"), None);
    // Nightly is managed by Waraq Hub: no stable self-update helper runs in it.
    if !nightly
        && let Some(done) = waraq_update::self_update::finish(&slideswaraq_ui_egui::UPDATE_APP, &std::env::args_os().skip(1).collect::<Vec<_>>())
    {
        if let Err(e) = done {
            eprintln!("SlidesWaraq update helper failed: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let launch = startup(nightly, arguments.into_iter().map(|a| a.to_string_lossy().into_owned())).unwrap_or_else(|error| {
        eprintln!("error: {error}\nFor more information, try '--help'.");
        std::process::exit(USAGE_EXIT_CODE);
    });
    let (control, files, sample, show) = match launch {
        Startup::Help => {
            print!("{USAGE}");
            return Ok(());
        }
        Startup::Version => {
            println!("slideswaraq {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Startup::Run { control, files, sample, show } => (control, files, sample, show),
    };
    // An update the Hub has ready goes in before the window opens. Not when a file or a script asked
    // for this run: the Hub reopens the program without them. Nightly is the Hub's own to update.
    if files.is_empty()
        && control.port.is_none()
        && slideswaraq_ui_egui::os_window::identity() == slideswaraq_ui_egui::os_window::LaunchIdentity::Stable
        && waraq_update_notice::restart_into_staged_update(&waraq_update_notice::Config::new("slides", env!("CARGO_PKG_VERSION")))
    {
        return Ok(());
    }
    log::info!("SlidesWaraq {} ({} {})", slideswaraq_ui_egui::flavor::version(), std::env::consts::OS, std::env::consts::ARCH);

    // The log file lives under the settings directory; opened after the arguments, so `--help` and
    // `--version` leave no file behind. Records logged until now are written to it first.
    let log_dir = app_dirs::config_dir().map(|dir| dir.join(LOG_DIR));
    if let Some(logger) = logger {
        match log_dir.as_deref().map(|dir| logger.attach_dir(dir)) {
            Some(Ok(path)) => log::info!("log file {}", path.display()),
            Some(Err(e)) => log::warn!("no log file: {e}"),
            None => {
                logger.stderr_only();
                log::warn!("no log file: no settings directory (HOME, XDG_CONFIG_HOME or APPDATA is not set)");
            }
        }
    }
    logs::crash::install("SlidesWaraq", env!("CARGO_PKG_VERSION"), log_dir);
    #[cfg(all(unix, not(target_os = "macos")))]
    let backend = match display::choose_from_env() {
        display::Choice::X11 => Backend::X11,
        display::Choice::Default => Backend::from_env(),
        display::Choice::None => {
            // winit's own error says little to someone who started SlidesWaraq from a console.
            log::error!("no display: DISPLAY and WAYLAND_DISPLAY are not set");
            eprintln!("SlidesWaraq needs a graphical session: neither DISPLAY nor WAYLAND_DISPLAY is set.");
            Backend::from_env()
        }
    };
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    let backend = Backend::from_env();
    let decision = decide_for(PREFIX, backend, if cfg!(target_os = "macos") { TitleBarPref::Integrated } else { TitleBarPref::System });
    // The window and taskbar name come from the saved interface language, so they read «عروض ورق» from the first frame.
    let early_settings = if std::env::var_os("SLIDESWARAQ_NO_PREFS").is_some() {
        Location::Memory
    } else {
        app_dirs::config_dir().map_or(Location::Memory, Location::Dir)
    };
    let english_name = slideswaraq_ui_egui::os_window::name_for(slideswaraq_ui_egui::os_window::identity());
    let window_title: &'static str = if slideswaraq_ui_egui::os_window::identity() == slideswaraq_ui_egui::os_window::LaunchIdentity::Stable {
        Box::leak(slideswaraq_ui_egui::window_name(early_settings, english_name).into_boxed_str())
    } else {
        english_name
    };
    let spec = AppSpec::new(
        slideswaraq_ui_egui::os_window::app_id(),
        window_title,
        Defaults::new([1440.0, 900.0], [900.0, 560.0]),
    )
    .shell_info(ShellInfo::default().backend(backend))
    .frame(decision.clone());
    let mut options = native_options(&spec);
    options.viewport = options.viewport.with_drag_and_drop(true);
    if let Some(icon) = app_icon() {
        options.viewport = options.viewport.with_icon(icon);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if backend == Backend::X11 {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            b.with_x11();
        }));
    }
    // eframe supplies the display handle when the event loop exists.
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    waraq::gpu::configure(&mut setup);
    options.wgpu_options.wgpu_setup = eframe::egui_wgpu::WgpuSetup::CreateNew(setup);
    let context = Arc::new(OnceLock::<egui::Context>::new());
    let wake_context = context.clone();
    let wake = Wake::new(move || {
        if let Some(ctx) = wake_context.get() {
            ctx.request_repaint();
        }
    });
    let font_wake = wake.clone();
    waraq::font_catalog::app::start(waraq::font_catalog::app::AppFonts {
        dirs: waraq::font_catalog::office_font_dirs(&waraq::font_catalog::FontEnv::from_process()),
        on_change: Some(Arc::new(move |_| font_wake.wake())),
        ..Default::default()
    });
    // Installation precedes the event loop so Finder's launch event reaches the same intake.
    let (intake, _sender) = FileIntake::new(wake.clone());
    #[cfg(target_os = "macos")]
    let _apple = waraq::platform::open::apple_events::install(_sender.clone());
    let creator_notice = notice_shown.clone();
    let at_exit: Option<Box<dyn FnOnce()>> = Some(Box::new(move || {
        nightly_session::finish_once(&exit_session, exit_notice.load(std::sync::atomic::Ordering::Relaxed));
    }));
    let result = eframe::run_native(
        window_title,
        options,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            let _ = context.set(ctx.clone());
            #[cfg(any(target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly"))]
            let window_system = embed::listed_monitors(cc);
            #[cfg(not(any(target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
            // PLAN: plan error: SystemWindows is waraq::window::system::SystemWindows, supplied by AppSpec, not waraq::ui::runtime::SystemWindows.
            let window_system = spec.window_system;
            let appearance_wake = wake.clone();
            let install = InstallSpec::new(spec.shell_info, window_system)
                .placement(spec.placement)
                .system(SystemReader::start(move || appearance_wake.wake()))
                .app_id(spec.app_id)
                .frame(decision)
                .clipboard(Clipboard::new(SystemClipboard::new().decoder(decode_png)));
            let settings = if std::env::var_os("SLIDESWARAQ_NO_PREFS").is_some() {
                Location::Memory
            } else {
                app_dirs::config_dir().map_or(Location::Memory, Location::Dir)
            };
            let settings_location = settings.clone();
            let (mut platform, panels) = desktop_platform(install, settings, wake, at_exit);
            platform.intake = Some(intake);
            // The output device clocks media; disabling audio leaves playback silent.
            platform.audio_out =
                std::env::var_os("SLIDESWARAQ_NO_AUDIO").is_none().then(|| Box::new(audio::CpalOut::default()) as Box<dyn slideswaraq_media::AudioOut>);
            let mut listening = None;
            if let Some(port) = control.port {
                let token = control.server_token().unwrap_or_else(|error| {
                    eprintln!("error: {error}\nFor more information, try '--help'.");
                    std::process::exit(USAGE_EXIT_CODE);
                });
                eprintln!("slideswaraq: {}", control.token_notice(&token));
                let limits = ServerLimits::default().max_request(256 << 20).max_response(256 << 20);
                match listen_with(port, token, WindowHost::of(ctx), limits) {
                    Ok((rx, server)) => {
                        log::info!("control server listening on {}", server.addr);
                        platform.control = Some(ControlChannel::new(rx));
                        listening = Some(server);
                    }
                    Err(error) => log::error!("control server: {error}"),
                }
            }
            let mut app = SlideApp::new(ctx, platform)?;
            // A nightly and a run without preferences let no agents into the window.
            if !nightly && let Location::Dir(dir) = &settings_location {
                app.with_agents(agents_link(ctx, dir.clone(), control.port.is_some(), listening.as_ref()));
            }
            if !nightly {
                // Nightly is managed by Waraq Hub: no self-update prompt or stable feed.
                app.enable_update_checks();
            }
            // AutoRecover: reopen what a previous run left unsaved, then keep it current.
            if std::env::var_os("SLIDESWARAQ_NO_RECOVERY").is_none() {
                app.session.recovery_dir = app_dirs::recovery_dir();
                if let Ok(v) = app.session.execute("file.recovery.open", &serde_json::json!({}))
                    && let Some(n) = v.get("opened").and_then(|o| o.as_array()).map(Vec::len).filter(|n| *n > 0)
                {
                    app.set_status(format!("Recovered {n} unsaved presentation{} from the last session", if n == 1 { "" } else { "s" }));
                }
            }
            if let Some(dictionary) = app_dirs::user_dictionary() {
                slideswaraq_engine::spell::set_user_dictionary_path(dictionary);
            }
            if session_unavailable {
                app.set_status("Another SlidesWaraq Nightly window owns this profile: its session health is unavailable here.");
            } else if previous_unclean {
                app.set_status("SlidesWaraq Nightly closed unexpectedly last time.");
                creator_notice.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if sample && let Err(e) = slideswaraq_engine::sample::open_sample(&mut app.session) {
                log::error!("sample: {e}");
            }
            // A .ppsx opened last starts its slide show (#862).
            for (f, e) in app.open_from_system(&files) {
                log::error!("{f}: {e}");
            }
            if show {
                app.start_show(0, false);
            }
            // Once the licence ends, presentations still open for reading, printing and PDF export.
            let mut name = waraq_licence::ui::AppName::new("SlidesWaraq", "عروض ورق");
            if let Some(icon) = decode_png(ICON_128) {
                name = name.with_icon(icon.rgba, icon.width, icon.height);
            }
            let mut gate = waraq_licence::ui::Gate::start(waraq_licence::Config::new("slides", env!("CARGO_PKG_VERSION")), name);
            gate.show_expired_card();
            let gate = Rc::new(RefCell::new(gate));
            app.set_licensing(Box::new(Lock(gate.clone())));
            let update_bar = Rc::new(RefCell::new(waraq_update_notice::ui::UpdateBar::for_program("slides", env!("CARGO_PKG_VERSION"), ctx)));
            let asking = update_bar.clone();
            app.set_update_check(move |ctx| asking.borrow_mut().check_now(ctx));
            Ok(Box::new(App { app, panels, _control: listening, gate: Some(gate), update_bar: Some(update_bar) }))
        }),
    );
    // The exit hook normally finished it already; this covers a start that never created a window.
    nightly_session::finish_once(&session, notice_shown.load(std::sync::atomic::Ordering::Relaxed));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The egui 0.37 migration (#1350) left `clipboard` out of eframe's features. egui then
    /// simulated a clipboard inside the app: nothing pasted from other apps, and Ctrl+C/Ctrl+V
    /// lost text that went out as HTML. Keep the OS clipboard on.
    #[test]
    fn eframe_uses_the_os_clipboard() {
        let manifest = include_str!("../Cargo.toml");
        let eframe = manifest.lines().find(|l| l.starts_with("eframe = ")).unwrap_or_default();
        assert!(eframe.contains("\"clipboard\""), "eframe must enable the OS clipboard: {eframe}");
    }

    /// The delimiter is the Nightly Launcher's file list, never a file name of its own.
    #[test]
    fn the_delimiter_ends_the_flags_and_leaves_only_files() {
        let launch = startup(true, ["--", "--control", "deck.pptx"].map(str::to_string)).unwrap();
        assert!(matches!(&launch, Startup::Run { control, .. } if control.port.is_none()));
        if let Startup::Run { files, .. } = launch {
            assert_eq!(files, ["--control".to_string(), "deck.pptx".to_string()]);
        }
    }

    /// The desktop crate's build script and the UI crate's read the same channel switch.
    #[test]
    fn both_crates_agree_on_the_compiled_channel() {
        assert_eq!(build_flavor::COMPILED == build_flavor::BuildFlavor::NightlyV1, slideswaraq_ui_egui::flavor::is_nightly());
        assert_eq!(slideswaraq_ui_egui::os_window::name_for(slideswaraq_ui_egui::os_window::LaunchIdentity::NightlyV1), "SlidesWaraq Nightly");
    }

    /// Repeated exit paths must not finish a successor's Nightly record or start an update twice.
    #[test]
    fn leaving_runs_the_exit_hook_once() {
        let ctx = egui::Context::default();
        let runs = std::rc::Rc::new(std::cell::Cell::new(0));
        let counted = runs.clone();
        let install = InstallSpec::new(ShellInfo::default(), Arc::new(waraq::window::system::SystemWindows));
        let (platform, panels) = desktop_platform(install, Location::Memory, Wake::none(), Some(Box::new(move || counted.set(counted.get() + 1))));
        let mut app = App { app: SlideApp::new(&ctx, platform).unwrap(), panels, _control: None, gate: None, update_bar: None };
        assert_eq!(runs.get(), 0);
        app.app.leave();
        assert_eq!(runs.get(), 1);
        app.app.leave();
        eframe::App::on_exit(&mut app);
        assert_eq!(runs.get(), 1, "repeating the exit path must not repeat its hook");
    }

    #[test]
    fn finder_process_serial_number_is_not_a_file() {
        let launch = startup(true, ["-psn_0_1234567".to_string(), "talk.pptx".to_string()]).unwrap();
        assert!(matches!(launch, Startup::Run { .. }));
        if let Startup::Run { files, .. } = launch {
            assert_eq!(files, ["talk.pptx".to_string()]);
        }
    }

    /// The `<string>` values of every `<array>` that follows a `<key>{key}</key>` line.
    fn plist_strings(plist: &str, key: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut in_array = false;
        for line in plist.lines() {
            let line = line.trim();
            if line == format!("<key>{key}</key>") {
                in_array = true;
                continue;
            }
            if in_array {
                for part in line.split("<string>").skip(1) {
                    if let Some((s, _)) = part.split_once("</string>") {
                        out.push(s.to_string());
                    }
                }
                if line.ends_with("</array>") {
                    in_array = false;
                }
            }
        }
        out
    }

    /// Every desktop offers the same file types: macOS (`CFBundleTypeExtensions` and the native
    /// type's extension in `Info.plist.in`), Windows (`SupportedTypes` in `slideswaraq.wxs`) and
    /// Linux (`MimeType` in the desktop file). A format added to one installer must reach the
    /// others, and each must be one Finder, Explorer or the file manager can hand to SlidesWaraq.
    #[test]
    fn every_desktop_offers_the_same_file_types() {
        let plist = include_str!("../../../packaging/macos/Info.plist.in");
        let wxs = include_str!("../../../packaging/windows/slideswaraq.wxs");
        let desktop = include_str!("../../../packaging/linux/com.waraqapps.slideswaraq.desktop");

        let mut mac = plist_strings(plist, "CFBundleTypeExtensions");
        // The native type is declared by its UTI; its extension is in the exported type.
        mac.extend(plist_strings(plist, "public.filename-extension").into_iter().filter(|e| e == "slideswaraq"));
        mac.sort();
        mac.dedup();
        assert!(mac.iter().any(|e| e == "pptx") && mac.iter().any(|e| e == "slideswaraq"), "Info.plist.in: {mac:?}");
        // Every document type names a content type too, so "Change All" in Finder's Get Info works.
        let names = plist.matches("<key>CFBundleTypeName</key>").count();
        let content_types = plist.matches("<key>LSItemContentTypes</key>").count();
        assert!(names > 0 && names == content_types, "{names} document types, {content_types} with LSItemContentTypes");

        let mut win: Vec<String> = wxs
            .lines()
            .filter(|l| l.contains("SupportedTypes\" Name=\"."))
            .filter_map(|l| l.split("Name=\".").nth(1)?.split('"').next().map(str::to_string))
            .collect();
        win.sort();

        // One MIME type covers all three PowerPoint 97-2003 extensions.
        let mime_exts = |m: &str| -> Option<&[&str]> {
            Some(match m {
                "application/x-slideswaraq" => &["slideswaraq"],
                "application/vnd.openxmlformats-officedocument.presentationml.presentation" => &["pptx"],
                "application/vnd.openxmlformats-officedocument.presentationml.template" => &["potx"],
                "application/vnd.openxmlformats-officedocument.presentationml.slideshow" => &["ppsx"],
                "application/vnd.ms-powerpoint" => &["ppt", "pot", "pps"],
                _ => return None,
            })
        };
        let mut linux: Vec<String> = desktop
            .lines()
            .find_map(|l| l.strip_prefix("MimeType="))
            .unwrap_or_default()
            .split(';')
            .filter(|m| !m.is_empty())
            // An unknown MIME type shows up in the diff.
            .flat_map(|m| mime_exts(m).map_or_else(|| vec![m.to_string()], |e| e.iter().map(|x| x.to_string()).collect()))
            .collect();
        linux.sort();

        assert_eq!(mac, win, "macOS and Windows offer different file types");
        assert_eq!(mac, linux, "macOS and Linux offer different file types");
    }

    /// #1114: a shortcut that names an MSI `<Icon>` shows a blank icon once an update deletes the
    /// cached copy of it, and a taskbar pin (a copy of the shortcut) is never repaired. Shortcuts
    /// take the icon embedded in `slideswaraq.exe`; only `ARPPRODUCTICON` uses the MSI `<Icon>`.
    #[test]
    fn windows_shortcuts_use_the_icon_embedded_in_the_exe() {
        let wxs = include_str!("../../../packaging/windows/slideswaraq.wxs");
        let shortcuts: Vec<&str> = wxs.split("<Shortcut").skip(1).filter_map(|s| s.split("/>").next()).collect();
        assert!(!shortcuts.is_empty(), "slideswaraq.wxs has no shortcut");
        for shortcut in shortcuts {
            assert!(!shortcut.contains("Icon="), "a shortcut names an MSI <Icon>:{shortcut}");
        }
        assert!(wxs.contains("<Property Id=\"ARPPRODUCTICON\""), "Apps and features keeps its icon");
    }

    /// The shortcuts take the exe's own icon, and `package.ps1 -SkipBuild` packages an existing
    /// exe without `SLIDESWARAQ_REQUIRE_WINRES`, so the script has to refuse one with no icon.
    #[test]
    fn the_windows_package_script_rejects_an_exe_without_an_icon() {
        let script = include_str!("../../../packaging/windows/package.ps1");
        assert!(script.contains("ExtractIconEx"), "package.ps1 does not count the exe's icons");
        assert!(script.contains("has no embedded icon"), "package.ps1 does not reject an iconless exe");
    }
}

#[cfg(test)]
mod refusal_dialog_tests {
    use super::refusal_dialog;
    use crate::build_flavor::BuildFlavor;

    #[test]
    fn a_refusal_never_blocks_on_a_modal_before_the_event_loop_on_macos() {
        assert!(refusal_dialog(BuildFlavor::NightlyV1, true, false), "a desktop refusal still shows the box where one renders");
        assert!(!refusal_dialog(BuildFlavor::NightlyV1, true, true), "macOS has no run loop yet: the modal would hang");
        assert!(!refusal_dialog(BuildFlavor::NightlyV1, false, false), "a headless session has no box");
        assert!(!refusal_dialog(BuildFlavor::Stable, true, false), "only a nightly refusal explains itself in a box");
    }
}
