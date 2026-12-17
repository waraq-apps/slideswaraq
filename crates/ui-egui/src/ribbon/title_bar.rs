//! The window title, Quick Access Toolbar and presentation actions.

use waraq::keymap::CommandRef;
use waraq::theme::Variant;
use waraq::ui::buttons::{Button, IconButton, ToggleButton};
use waraq::ui::contract::{BodyCx, Props as _, Show as _};
use waraq::ui::shell::{Title, TitleBar, UnsavedMark};
use serde_json::json;

use crate::SlideApp;
use crate::icons::Icon;

/// Shows the document title and command bars using the host's window frame.
pub fn title_bar(app: &mut SlideApp, ui: &mut egui::Ui, _cx: &mut BodyCx<'_>) {
    let text = app.session.active().map(|doc| crate::i18n::doc_title(&doc.title())).unwrap_or_else(|| crate::i18n::product_name().into());
    let text = if app.session.read_only { format!("{text} {}", tl!("(Unlicensed)")) } else { text.to_string() };
    let dirty = app.session.active().is_some_and(|doc| doc.is_dirty());
    let title = if dirty { Title::unsaved(text).mark(UnsavedMark::Edited) } else { Title::new(text) };
    // The mode the window is drawn in (Auto follows the system); the About dialog reads it too.
    let dark = waraq::ui::runtime::env::Env::of(ui).view().mode() == waraq::theme::Mode::Dark;
    ui.ctx().data_mut(|data| data.insert_temp(crate::dialogs::mode_flag(), dark));
    let update = app.update_control.state;
    let mut update_clicked = false;
    let mut switch_appearance = false;
    let mut switch_language: Option<&str> = None;
    let app_language = app.ui.language.clone();
    // The bar under the OS frame still carries the document's title, centred.
    TitleBar::new().title_when_native().show_titled(
        ui,
        title,
        |ui, _| super::qat::bar(app, ui),
        |ui, _| {
            // The icon names the appearance, so the button rests flat in both, as the old title bar's did: no on plate.
            // The shared sun/moon and update controls, painted by waraq-save-prompt.
            let lang = if crate::i18n::current().rtl() { waraq_save_prompt::Lang::Ar } else { waraq_save_prompt::Lang::En };
            switch_appearance = waraq_save_prompt::controls::theme_toggle(ui, lang, dark).is_some();
            let shown = match update {
                crate::UpdateState::Available => waraq_save_prompt::controls::UpdateState::Available(1),
                crate::UpdateState::Checking => waraq_save_prompt::controls::UpdateState::Checking,
                crate::UpdateState::Idle => waraq_save_prompt::controls::UpdateState::None,
            };
            update_clicked = waraq_save_prompt::controls::update_icon(ui, lang, shown).clicked();
            ToggleButton::command(CommandRef::with_params("view.pane", json!({"pane": "comments", "toggle": true})))
                .label(tl!("Comments"))
                .icon(Icon::CommentsBubble.id())
                .icon_only()
                .show(ui);
            let arabic = crate::i18n::Lang::from_pref(&app_language).code() == "ar";
            let (label, to) = if arabic { ("English", "en") } else { ("العربية", "ar") };
            if Button::new(label.to_string()).variant(Variant::GHOST).show(ui).clicked() {
                switch_language = Some(to);
            }
            Button::command(CommandRef::new("show.fromCurrent")).label(tl!("  Present  ").trim()).variant(Variant::PRIMARY).show(ui);
            IconButton::command(Icon::Search.id(), "app.palette").label(tl!("Search commands")).show(ui);
        },
    );
    if let Some(to) = switch_language {
        let _ = app.run("app.language", json!({"language": to}));
    }
    if update_clicked {
        app.update_control.clicked = true;
    }
    if switch_appearance {
        let _ = app.run("view.dark", json!({}));
    }
}
