//! Help > Check for Updates… and its dialog. The flow is `waraq::update::updater::Updater`, which asks
//! waraqapps.com (with the Hub's identity, through `waraq-update-notice`) instead of GitHub. The check at
//! start-up is the in-app update bar's (`waraq_update_notice::ui::UpdateBar`, drawn by the app): the
//! updater runs no check of its own at start. Updates are installed by Waraq Hub.

use waraq::ui::dialog::{DialogHost, DialogResult};
use waraq::ui::runtime::windows::{WindowAction, WindowHost};

use waraq::update::stack_dialogs::{CheckChoice, UpdateCheckDialog};
use waraq::update::updater::{self, Action, Status, Updater};

use crate::SlideApp;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What Help > Check for Updates… answers in Nightly, which Waraq Hub updates.
pub(crate) const NIGHTLY_UPDATES: &str = "SlidesWaraq Nightly is updated by Waraq Hub";

pub(crate) struct Runtime {
    updater: Updater,
    /// Asks the Hub to check: true when it took the question, and the update bar answers it.
    pub(crate) hub_check: Option<Box<dyn FnMut(&egui::Context) -> bool>>,
    /// The desktop host turns the check at start on; tests and the web build leave it off.
    enabled: bool,
    check_requested: bool,
    /// The stable self-updater (its feed, cache and records under Stable's folders) is a stable
    /// service only. The launch identity is read once, when the UI state is built, so every entry
    /// point below agrees and no test can reselect the process-wide identity.
    stable_services: bool,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            updater: Updater::new(&crate::UPDATE_APP, VERSION).with_source(site_check()),
            hub_check: None,
            enabled: false,
            check_requested: false,
            stable_services: crate::os_window::stable_services_allowed(),
        }
    }
}

/// Help > Check for Updates… asks waraqapps.com now (the bar's daily rule does not hold it back) and gets
/// what the Hub would install. The release has no files: the program never downloads the site's files
/// itself; its page is the site's, which [`apply_action`] opens through the Hub.
fn site_check() -> updater::CheckSource {
    let cfg = waraq_update_notice::Config::new("slides", VERSION);
    std::sync::Arc::new(move || {
        let found = waraq_update_notice::ask_now(&cfg).map_err(waraq::update::CheckError::Failed)?;
        Ok(found.map(|u| waraq::update::Release {
            tag: format!("v{}", u.version),
            version: waraq::update::parse_version(&u.version),
            name: format!("SlidesWaraq {}", u.version),
            html_url: waraq_update_notice::update_page(&cfg),
            notes: u.notes,
            ..Default::default()
        }))
    })
}

pub(crate) fn enable(app: &mut SlideApp) {
    app.updates_rt.enabled = true;
}

/// Help > Check for Updates…: runs a check and reports the outcome either way. Nightly has no
/// update check of its own (the Launcher owns the install) and never touches Stable's updater.
pub(crate) fn request_check(app: &mut SlideApp) -> Result<(), String> {
    if !app.updates_rt.stable_services {
        return Err(NIGHTLY_UPDATES.into());
    }
    if !matches!(app.updates_rt.updater.status(), Status::Checking) {
        app.updates_rt.check_requested = true;
    }
    Ok(())
}

/// Starts the helper of an update that is ready, so that it installs once the process has exited.
/// Later calls do nothing; Nightly has no ready stable update to start.
pub(crate) fn start_pending_update(app: &mut SlideApp) {
    if app.updates_rt.stable_services {
        app.updates_rt.updater.start_pending_update();
    }
}

pub(crate) fn tick(app: &mut SlideApp, ctx: &egui::Context) {
    let rt = &mut app.updates_rt;
    if !rt.stable_services {
        return;
    }
    // The check at start-up is the update bar's; the updater checks when Help asks (and only in the
    // desktop app, which turns `enabled` on).
    if std::mem::take(&mut rt.check_requested) && rt.enabled {
        // With the Hub the bar shows the check and its outcome, and no dialog opens.
        if !rt.hub_check.as_mut().is_some_and(|check| check(ctx)) {
            rt.updater.check_now();
        }
    } else if rt.enabled {
        // What the last self-update came to (the result window shows it), once; no network.
        rt.updater.read_last_update();
    }
    rt.updater.tick(ctx);
}

/// Advances the update dialogs using the pump's already-locked host.
pub(crate) fn run(app: &mut SlideApp, ctx: &egui::Context, host: &mut DialogHost) {
    if !app.updates_rt.stable_services {
        return;
    }
    // Installation and closing wait until every document is saved.
    let clean = !app.session.documents().iter().any(|document| document.is_dirty());
    let action = app.updates_rt.updater.run(host, clean);
    apply_action(app, ctx, action);

    // Answered before the dialog is kept open below, so a dismissed result does not open again.
    match host.take::<UpdateCheckDialog>() {
        Some(DialogResult::Ok(CheckChoice::CheckNow | CheckChoice::CheckAgain)) => app.updates_rt.check_requested = true,
        Some(DialogResult::Ok(CheckChoice::RestartToUpdate)) => app.updates_rt.updater.restart_to_update(),
        Some(DialogResult::Ok(CheckChoice::Update)) => {
            app.updates_rt.updater.request_install(clean);
        }
        Some(DialogResult::Ok(CheckChoice::Download)) => {
            if let Some(release) = app.updates_rt.updater.available() {
                let action = updater::download_action(&crate::UPDATE_APP, release);
                apply_action(app, ctx, action);
            }
        }
        // OK, Esc, the close box and a release prompt that took its place dismiss the outcome it showed.
        Some(_) => app.updates_rt.updater.dismiss_status(),
        None => {}
    }
    let updater = &app.updates_rt.updater;
    let reports = !matches!(updater.status(), Status::Idle);
    let open = host.is_open::<UpdateCheckDialog>();
    if reports && !open {
        let _ = host.open_unless_open(UpdateCheckDialog::new(VERSION));
    } else if !reports && open {
        host.cancel::<UpdateCheckDialog>(ctx);
    }
    if let Some(dialog) = host.get_mut::<UpdateCheckDialog>() {
        dialog.set_status(updater.status().clone());
        dialog.set_installing(updater.is_installing());
        dialog.set_message(updater.status_message());
    }
}

fn apply_action(app: &mut SlideApp, ctx: &egui::Context, action: Action) {
    match action {
        // The site's update page opens the Hub, which installs the update.
        Action::OpenUrl(url) => {
            let cfg = waraq_update_notice::Config::new("slides", VERSION);
            if !waraq_update_notice::open_update(&cfg, &url) {
                app.open_url(&url);
            }
        }
        // The close path asks about unsaved work; the exit starts the restart helper.
        Action::Close => {
            WindowHost::of(ctx).act(egui::ViewportId::ROOT, WindowAction::Close);
        }
        _ => {}
    }
}

/// Offers an update or returns the Nightly update notice.
pub(crate) fn offer(app: &mut SlideApp, tag: &str) -> Result<(), String> {
    if !app.updates_rt.stable_services {
        return Err(NIGHTLY_UPDATES.into());
    }
    // The release's page is the app's release on GitHub, which the prompt's What's new link opens.
    let html_url = format!("https://github.com/{}/releases/tag/{tag}", crate::UPDATE_APP.repo);
    app.updates_rt.updater.offer(waraq::update::Release { tag: tag.into(), html_url, ..Default::default() });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nightly's launcher owns updates, so stable services stay idle through every entry point.
    #[test]
    fn a_nightly_launch_never_starts_the_stable_updater() {
        let mut h = crate::test_harness::harness(slideswaraq_engine::Session::new(), crate::Services::default());
        let ctx = h.ctx.clone();
        let app = h.state_mut();
        assert!(app.updates_rt.stable_services, "the test binary is a stable launch");
        app.updates_rt.stable_services = false;
        assert_eq!(request_check(app), Err(NIGHTLY_UPDATES.to_string()));
        assert!(!app.updates_rt.check_requested, "a refused check must not be queued");
        assert_eq!(offer(app, "v99.0.0"), Err(NIGHTLY_UPDATES.to_string()));
        start_pending_update(app);
        let mut host = DialogHost::new();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            tick(app, ui.ctx());
            run(app, ui.ctx(), &mut host);
        })
        .textures_delta
        .clear();
        assert_eq!(app.updates_rt.updater.status(), &Status::Idle, "Nightly never drives the updater");
    }

    /// The identity is sampled when the UI state is built, so the answer cannot drift later.
    #[test]
    fn the_updater_reads_the_launch_identity_once() {
        assert_eq!(Runtime::default().stable_services, crate::os_window::stable_services_allowed());
        assert_eq!(crate::os_window::identity(), crate::os_window::LaunchIdentity::Stable);
    }
}
