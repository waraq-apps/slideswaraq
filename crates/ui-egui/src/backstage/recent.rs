//! The recent files of Home and Open: each row with the app's mark, the name, its folder, when it was
//! last changed, a pin and a remove button. A file that is gone is greyed and says so.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{Align2, Rect, Sense, TextureHandle, TextureOptions, UiBuilder, pos2, vec2};
use serde_json::json;
use waraq::ui::primitives::IconSpec;
use waraq::ui::buttons::IconButton;
use waraq::ui::contract::{Props as _, Show as _, clicked};
use waraq::ui::display::{Shade, Text};

use super::{Backstage, Icon, SlideApp, Ui, split_path};
use crate::theme::{Tokens, font};

const ROW: f32 = 48.0;
const MODIFIED: f32 = 130.0;
const BUTTON: f32 = 30.0;

/// How long ago a file was changed, or its date once that is over a month.
pub(crate) fn age(then: u64, now: u64) -> String {
    let days = now.saturating_sub(then) / 86_400;
    match days {
        0 => tl!("Today").into(),
        1 => tl!("Yesterday").into(),
        2..=30 => {
            // Arabic has its own forms for two and for three to ten.
            let pattern = match days {
                2 => tl!("2 days ago"),
                3..=10 => tl!("{n} days ago"),
                _ => tl!("{n} days ago (11 and more)"),
            };
            crate::i18n::fmt(pattern.trim_end_matches(" (11 and more)"), &[("n", &days.to_string())])
        }
        _ => date(then),
    }
}

/// The civil date (UTC) of a time in seconds since 1970, as year-month-day.
fn date(seconds: u64) -> String {
    let z = (seconds / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{day:02}")
}

/// When the file at `path` was last changed; asked once per File view, and never of a network path,
/// whose answer can take a long time.
fn modified(bs: &mut Backstage, path: &str) -> Option<u64> {
    if let Some(known) = bs.modified.get(path) {
        return *known;
    }
    let remote = path.starts_with("\\\\") || path.contains("://");
    let found = if remote || cfg!(target_arch = "wasm32") {
        None
    } else {
        std::fs::metadata(Path::new(path)).and_then(|m| m.modified()).ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map(|at| at.as_secs())
    };
    bs.modified.insert(path.to_string(), found);
    found
}

/// The app's mark, uploaded once.
fn mark(ui: &Ui) -> TextureHandle {
    let id = egui::Id::unique("slideswaraq-recent-mark");
    if let Some(texture) = ui.ctx().data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let texture = ui.ctx().load_texture("slideswaraq-recent-mark", crate::brand_mark(), TextureOptions::LINEAR);
    ui.ctx().data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

/// A button showing `icon` alone at `rect`, named `name` for the pointer and for assistive technology.
fn icon_button(ui: &mut Ui, rect: Rect, name: String, icon: IconSpec<'static>, selected: bool) -> bool {
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        let button = IconButton::new(icon).label(name).selected(selected);
        clicked(&button.show(ui))
    })
    .inner
}

/// Shows the rows of `paths`, at most `limit`, filtered by the File view's search.
pub(super) fn rows(app: &mut SlideApp, ui: &mut Ui, bs: &mut Backstage, paths: Vec<String>, limit: usize, empty: &str) {
    let query = bs.query.trim().to_lowercase();
    let paths: Vec<String> =
        paths.into_iter().filter(|path| query.is_empty() || split_path(path).0.to_lowercase().contains(&query)).take(limit).collect();
    if paths.is_empty() {
        let text = if query.is_empty() {
            empty.to_string()
        } else {
            crate::i18n::fmt(tl!("No recent presentations match “{query}”."), &[("query", bs.query.trim())])
        };
        let _ = Text::new(text).shade(Shade::Muted).show(ui);
        return;
    }
    let tokens = Tokens::get(ui.ctx());
    let rtl = crate::i18n::current().rtl();
    let width = ui.available_width();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |at| at.as_secs());
    let texture = mark(ui);
    for path in paths {
        let (name, folder) = split_path(&path);
        // A file name and its folder read left to right as one unit, also inside an Arabic row.
        let (shown_name, shown_folder) = (crate::i18n::isolate_ltr(&name), crate::i18n::isolate_ltr(&folder));
        // In a left-to-right interface the painter takes the line's direction from its first letter, so an Arabic
        // name showed «pptx.» first; a left-to-right mark keeps it «تقرير الربع.pptx», as Explorer shows it.
        let (shown_name, shown_folder) =
            if rtl { (shown_name, shown_folder) } else { (format!("\u{200E}{shown_name}"), format!("\u{200E}{shown_folder}")) };
        let exists = app.recent_exists(&path);
        let changed = if exists { modified(bs, &path) } else { None };
        let pinned = app.ui.pinned.contains(&path);
        let (rect, row) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
        row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        if row.hovered() {
            ui.painter().rect_filled(rect, 4.0, tokens.hover);
        }
        // Places are counted from the reading start, so the row mirrors itself from the right.
        let x = |from_start: f32| if rtl { rect.right() - from_start } else { rect.left() + from_start };
        let span = |from_start: f32, wide: f32| {
            let (a, b) = (x(from_start), x(from_start + wide));
            Rect::from_min_max(pos2(a.min(b), rect.top()), pos2(a.max(b), rect.bottom()))
        };
        let align = if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        let picture = Rect::from_center_size(pos2(x(22.0), rect.center().y), vec2(26.0, 26.0));
        let tint = if exists { egui::Color32::WHITE } else { egui::Color32::from_white_alpha(90) };
        ui.painter().image(texture.id(), picture, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        let buttons = 2.0 * BUTTON + 8.0;
        let column = if width > 460.0 { MODIFIED } else { 0.0 };
        let words = span(46.0, (width - 46.0 - buttons - column - 8.0).max(40.0));
        let ink = if exists { tokens.text } else { tokens.text_faint };
        let text = ui.painter().with_clip_rect(words.intersect(ui.clip_rect()));
        text.text(pos2(x(46.0), rect.center().y - 8.0), align, &shown_name, font(14.0), ink);
        text.text(pos2(x(46.0), rect.center().y + 10.0), align, &shown_folder, font(11.5), tokens.text_faint);
        let when = if !exists { tl!("Not found").to_string() } else { changed.map_or_else(String::new, |then| age(then, now)) };
        if column > 0.0 {
            ui.painter().text(pos2(x(width - buttons - column), rect.center().y), align, &when, font(12.0), tokens.text_dim);
        }
        if !exists {
            // Said to assistive technology too, not only painted.
            let at = span(width - buttons - column, column.max(1.0));
            let note = ui.interact(at, row.id.with("missing"), Sense::hover());
            note.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tl!("Not found")));
        }
        let button = |slot: f32| {
            let at = span(width - buttons + slot * BUTTON, BUTTON);
            Rect::from_center_size(at.center(), vec2(BUTTON, BUTTON))
        };
        let pin_name = if pinned { tl!("Unpin {name}") } else { tl!("Pin {name}") };
        let pin = icon_button(ui, button(0.0), crate::i18n::fmt(pin_name, &[("name", &name)]), Icon::Pin.id(), pinned);
        let remove = crate::i18n::fmt(tl!("Remove {name} from Recent"), &[("name", &name)]);
        let remove = icon_button(ui, button(1.0), remove, Icon::Close.id(), false);
        let row = row.on_hover_text(&path);
        if remove {
            app.ui.pinned.retain(|p| p != &path);
            // A pinned file that has left Recent is dropped here; the command refuses what is not listed.
            if app.ui.recent.contains(&path) {
                let _ = app.run("app.forgetRecent", json!({"path": path}));
            }
        } else if pin {
            if pinned {
                app.ui.pinned.retain(|p| p != &path);
            } else {
                app.ui.pinned.insert(0, path.clone());
                app.ui.pinned.truncate(crate::state::PINNED_MAX);
            }
        } else if row.clicked() {
            app.open_path_in_background(&path);
        }
    }
}
