//! The app's list policy for the framework command palette.

use crate::app::catalog::UI_COMMANDS;
use waraq::keymap::CommandRef;
use waraq::ui::menu::HelpEntry;
use slideswaraq_engine::cmd::needs_arguments;

/// UI commands the palette leaves out: run with `{}` they only report a setting. Interface
/// Language is picked in Preferences…, which the palette lists.
const PALETTE_HIDDEN: &[&str] = &["app.language"];

/// A palette entry shown in the interface language and found by that label or the English one.
fn entry(id: &'static str, label: &'static str) -> HelpEntry {
    let shown = crate::i18n::t(label);
    let entry = HelpEntry::new(CommandRef::new(id), shown);
    if shown == label { entry } else { entry.with_english(label) }
}

/// Lists enabled engine commands and UI commands that can run without arguments.
/// A UI command hides an engine row with the same label so file actions open their pickers.
/// Built each frame the palette is open, so labels follow the interface language.
pub(crate) fn palette_entries(session: &crate::Session) -> Vec<HelpEntry> {
    session
        .commands()
        .into_iter()
        .filter(|row| row.enabled && crate::app::catalog::shown_in_interface(row.id) && !needs_arguments(row.params) && !UI_COMMANDS.iter().any(|ui| ui.label == row.label))
        .map(|row| entry(row.id, row.label).with_path(row.menu.iter().map(|segment| crate::i18n::t(segment))))
        .chain(UI_COMMANDS.iter().filter(|row| !needs_arguments(row.params) && !PALETTE_HIDDEN.contains(&row.id)).map(|row| entry(row.id, row.label)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_has_one_export_entry_that_opens_the_dialog() {
        let session = slideswaraq_engine::Session::with_new();
        let entries = palette_entries(&session);
        let export = UI_COMMANDS.iter().find(|row| row.id == "app.exportDialog").unwrap();
        let exports: Vec<_> = entries.iter().filter(|entry| entry.label().as_str() == export.label).collect();
        assert_eq!(exports.len(), 1);
        assert_eq!(exports[0].command().id, export.id);
        for row in UI_COMMANDS {
            if needs_arguments(row.params) || PALETTE_HIDDEN.contains(&row.id) {
                assert!(!entries.iter().any(|entry| entry.command().id == row.id));
                continue;
            }
            let same: Vec<_> = entries.iter().filter(|entry| entry.label().as_str() == row.label).collect();
            assert_eq!(same.len(), 1, "{}", row.label);
            assert_eq!(same[0].command().id, row.id);
        }
        for row in session.commands() {
            let listed = entries.iter().any(|entry| entry.command().id == row.id);
            if needs_arguments(row.params) || !row.enabled || UI_COMMANDS.iter().any(|ui| ui.label == row.label) {
                assert!(!listed, "{}", row.id);
            }
        }
    }

    /// The infographics commands have no ribbon button yet: neither the palette nor the shortcuts list offers them,
    /// even with an infographic selected.
    #[test]
    fn infographics_commands_stay_out_of_the_palette_and_the_catalogue() {
        let mut session = slideswaraq_engine::Session::with_new();
        session.execute("insert.infographic", &serde_json::json!({"kind": "kpi_cards"})).expect("insert an infographic");
        assert!(session.commands().iter().any(|row| row.id == "infographic.data" && row.enabled), "the selection is the new infographic");
        let entries = palette_entries(&session);
        for id in crate::app::catalog::NOT_YET_SHOWN {
            assert!(!entries.iter().any(|entry| entry.command().id == *id), "{id} in the palette");
        }
        let catalog = crate::app::catalog::build(&session, 0).expect("catalogue");
        for id in crate::app::catalog::NOT_YET_SHOWN {
            assert!(!catalog.defs().iter().any(|def| def.command.id == *id), "{id} in the catalogue");
        }
    }

    /// Interface Language only reported the setting when the palette ran it, so choosing it did
    /// nothing; the language is picked in Preferences….
    #[test]
    fn palette_offers_preferences_rather_than_the_language_query() {
        let session = slideswaraq_engine::Session::with_new();
        let entries = palette_entries(&session);
        assert!(entries.iter().all(|entry| entry.command().id != "app.language"));
        assert!(entries.iter().any(|entry| entry.command().id == "app.preferences"));
    }
}
