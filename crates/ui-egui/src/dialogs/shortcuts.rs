//! Keyboard Shortcuts: the framework's shortcuts dialog over the window's keymap. Each edit is kept in
//! the saved UI state as the user's overrides, and the next frame's command input carries them.

use std::cell::RefCell;
use std::sync::Arc;

use crate::SlideApp;
use egui::{Context, Ui};
use serde_json::Value;
use waraq::keymap::{Keymap, Overrides};
use waraq::menu::shortcuts::{DialogState, Options, Outcome, ShortcutsDialog};
use waraq::ui::dialog::{DialogHost, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};

/// The key the dialog opens under.
const KEY: &str = "shortcuts";

/// The saved form of the user's overrides: a command key and its chords as text.
pub(crate) type Saved = Vec<(String, Vec<String>)>;

/// The user's overrides as the framework's type.
fn to_overrides(saved: &[(String, Vec<String>)]) -> Overrides {
    let mut overrides = Overrides::default();
    for (key, texts) in saved {
        overrides.insert(key.clone(), texts.clone());
    }
    overrides
}

fn to_saved(overrides: &Overrides) -> Saved {
    overrides.iter().map(|(key, texts)| (key.to_owned(), texts.to_vec())).collect()
}

thread_local! {
    static CACHE: RefCell<Option<(Saved, Arc<Overrides>)>> = const { RefCell::new(None) };
}

/// The overrides to give the command input; the same `Arc` while the saved list has not changed, so the
/// framework does not rebuild its keymap every frame.
pub(crate) fn current(saved: &[(String, Vec<String>)]) -> Option<Arc<Overrides>> {
    if saved.is_empty() {
        return None;
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((held, arc)) = cache.as_ref()
            && held.as_slice() == saved
        {
            return Some(arc.clone());
        }
        let arc = Arc::new(to_overrides(saved));
        *cache = Some((saved.to_vec(), arc.clone()));
        Some(arc)
    })
}

struct ShortcutsDlg {
    keymap: Option<Keymap>,
    state: DialogState,
    /// The overrides after the last edit, until the pump has copied them.
    pending: Option<Overrides>,
}

impl StackDialog for ShortcutsDlg {
    type Result = Option<Overrides>;

    fn id(&self) -> DialogId {
        dialog_id(KEY)
    }

    fn key(&self) -> Option<&str> {
        Some(KEY)
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<Option<Overrides>>> {
        if self.keymap.is_none() {
            self.keymap = waraq::ui::runtime::commands::keymap(ui.ctx()).map(|board| (*board).clone());
        }
        let Some(keymap) = self.keymap.as_mut() else {
            return Some(DialogResult::Cancel);
        };
        // A moderate size, not the whole window's height: the table scrolls, the user can still resize.
        let room = ui.ctx().content_rect().size();
        let mut options = Options::default();
        options.size = Some(egui::vec2(720.0_f32.min(room.x * 0.9), 560.0_f32.min(room.y * 0.85)));
        let shown = ShortcutsDialog::new(keymap).options(&options).show(ui, &mut self.state);
        match shown.outcome {
            Some(Outcome::Changed) => {
                self.pending = Some(keymap.overrides().clone());
                None
            }
            Some(Outcome::Ok | Outcome::Cancel) => Some(DialogResult::Ok(Some(keymap.overrides().clone()))),
            _ if !self.state.is_open() => Some(DialogResult::Ok(Some(keymap.overrides().clone()))),
            _ => None,
        }
    }
}

/// Opens the dialog.
pub(crate) fn open(_app: &mut SlideApp, _ctx: &Context, host: &mut DialogHost, _params: &Value) -> Result<Option<DialogId>, String> {
    Ok(Some(host.open(ShortcutsDlg { keymap: None, state: DialogState::new(), pending: None })))
}

/// Keeps the edits in the saved UI state, in the pass they are made and when the dialog closes.
pub(crate) fn pump(app: &mut SlideApp, _ctx: &Context, host: &mut DialogHost) {
    if let Some(overrides) = host.get_mut::<ShortcutsDlg>().and_then(|dialog| dialog.pending.take()) {
        app.ui.shortcut_keys = to_saved(&overrides);
    }
    if let Some(result) = host.take::<ShortcutsDlg>()
        && let Some(Some(overrides)) = result.ok()
    {
        app.ui.shortcut_keys = to_saved(&overrides);
    }
}
