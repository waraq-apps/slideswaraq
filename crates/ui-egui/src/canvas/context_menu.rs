use waraq::ui::contract::overlay::Anchor;
use waraq::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use std::cell::RefCell;

use waraq::ui::menu::Menu;
use waraq::ui::runtime::commands::{self, CommandRef, FireSource};
use slideswaraq_engine::tools::Hit;
use egui::{Align2, Color32, Pos2, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::SlideApp;
use crate::icons::Icon;
use crate::squiggles::{MenuWord, Tag};

/// The screen point at which the canvas menu was requested.
pub(crate) struct CanvasMenu {
    at: Pos2,
}

/// Shows the canvas menu, applying only the context request supplied for this pass.
pub(crate) fn show(app: &mut SlideApp, ui: &mut Ui, canvas: &Response, ask: Option<Pos2>) {
    if let Some(at) = ask {
        app.canvas_menu = Some(CanvasMenu { at });
        if let Some(Hit::Vertex { path, index, .. }) = app.session.tool.hover {
            app.session.tool.edit_vertex = Some((path, index));
        }
        let view = app.canvas_view;
        app.squiggles.menu_word = app.session.active().and_then(|st| app.squiggles.word_at(st, view.to_doc(at), 4.0 / view.zoom));
    }
    let Some(menu) = &app.canvas_menu else { return };
    let at = menu.at;
    let mut open = true;
    // PowerPoint shows its mini toolbar with the menu, except while points are edited.
    let mini = !app.session.active().is_some_and(|st| app.session.tool.editing_points(st).is_some());
    // The bar and the rows both need the app; they run one after the other, never nested.
    let cell = RefCell::new(&mut *app);
    let mut bar = |ui: &mut Ui| {
        if let Ok(mut app) = cell.try_borrow_mut() {
            crate::ribbon::home::mini_toolbar(&mut app, ui);
        }
    };
    let menu = Menu::context(tl!("Canvas"), canvas).anchor(Anchor::Point(at)).open(Bind::bound(&mut open));
    let menu = if mini { menu.companion(&mut bar) } else { menu };
    // The rows are drawn as SheetsWaraq draws its cell menu (search field, icon column, paste icons, grouped
    // separators); the framework's menu keeps the layer, the mini toolbar, the placement and the close rules.
    let search_id = egui::Id::new("slideswaraq-canvas-menu-search");
    let sub_id = egui::Id::new("slideswaraq-canvas-menu-submenu");
    if ask.is_some() {
        ui.data_mut(|d| {
            d.remove::<String>(search_id);
            d.remove::<egui::Id>(sub_id);
        });
    }
    let mut rows = Rows {
        query: ui.data(|d| d.get_temp::<String>(search_id)).unwrap_or_default(),
        picked: false,
        sub_open: ui.data(|d| d.get_temp::<egui::Id>(sub_id)),
        look: Look::of(ui),
    };
    menu.show(ui, |ui, _| {
        let Ok(mut held) = cell.try_borrow_mut() else { return };
        let app: &mut SlideApp = &mut held;
        ui.spacing_mut().item_spacing.y = 0.0;
        let editing = app.session.active().and_then(|st| app.session.tool.editing_points(st).and_then(|id| st.shape(id).cloned()));
        if let Some(shape) = editing {
            edit_points_menu(app, ui, &mut rows, &shape);
            return;
        }
        // PowerPoint's "Search the menus" box at the top, as SheetsWaraq has it: it narrows the rows below.
        rows.search(ui, search_id);
        if let Some(word) = app.squiggles.menu_word.clone() {
            spelling_menu(app, ui, &mut rows, &word);
        }
        rows.command(ui, Some(Icon::Cut), tl!("Cut"), "edit.cut");
        rows.command(ui, Some(Icon::Copy), tl!("Copy"), "edit.copy");
        rows.paste_options(ui);
        rows.separator(ui);
        let editing = app.session.active().is_some_and(|st| st.selection.text.as_ref().is_some_and(|text| !text.notes));
        if editing {
            text_items(app, ui, &mut rows);
        } else if app.session.active().is_some_and(|st| !st.selection.shapes.is_empty()) {
            shape_items(app, ui, &mut rows);
        } else {
            slide_items(app, ui, &mut rows);
        }
    });
    drop(cell);
    ui.data_mut(|d| {
        d.insert_temp(search_id, rows.query.clone());
        match rows.sub_open {
            Some(id) => {
                d.insert_temp(sub_id, id);
            }
            None => {
                d.remove::<egui::Id>(sub_id);
            }
        }
    });
    if rows.picked {
        open = false;
    }
    if !open {
        app.canvas_menu = None;
        app.squiggles.menu_word = None;
        ui.data_mut(|d| {
            d.remove::<String>(search_id);
            d.remove::<egui::Id>(sub_id);
        });
    }
}

/// The enabled and checked state of `command` as the menu's own scope sees it (the canvas the menu opened on), as a
/// framework menu row resolves its command.
fn state(ui: &Ui, command: &CommandRef) -> (bool, Option<bool>) {
    let resolve = commands::resolver_in(ui);
    resolve(command.clone()).map_or((false, None), |resolved| (resolved.enabled, resolved.checked))
}

/// SheetsWaraq's menu colours (its `Tokens` in light and dark), so both programs' menus read alike.
#[derive(Clone, Copy)]
struct Look {
    dark: bool,
    rtl: bool,
    text: Color32,
    dim: Color32,
    disabled: Color32,
    hover: Color32,
    separator: Color32,
}

impl Look {
    fn of(ui: &Ui) -> Look {
        // The window's own theme as the framework resolves it for this scope (`root.mode`), as the backstage reads it;
        // neither the context's global style nor a popup Ui's visuals carry it, and a light window read through them
        // drew pale labels and a black search box.
        let dark = waraq::ui::runtime::env::Env::of(ui).view().mode() == waraq::theme::Mode::Dark;
        let pick = |light: [u8; 3], dark_rgb: [u8; 3]| {
            let [r, g, b] = if dark { dark_rgb } else { light };
            Color32::from_rgb(r, g, b)
        };
        Look {
            dark,
            rtl: crate::i18n::current().rtl(),
            text: pick([0x24, 0x24, 0x24], [0xEE, 0xEE, 0xEE]),
            dim: pick([0x61, 0x61, 0x61], [0xB0, 0xB0, 0xB0]),
            disabled: pick([0xB0, 0xB0, 0xB0], [0x70, 0x70, 0x70]),
            hover: pick([0xEB, 0xEB, 0xEB], [0x42, 0x42, 0x42]),
            separator: pick([0xE0, 0xE0, 0xE0], [0x48, 0x48, 0x48]),
        }
    }
}

/// The width of a menu row, SheetsWaraq's.
const ROW_WIDTH: f32 = 236.0;

/// The rows of the canvas menu in SheetsWaraq's look: the search query that narrows them, whether one ran, and which
/// submenu row is open.
struct Rows {
    query: String,
    picked: bool,
    sub_open: Option<egui::Id>,
    look: Look,
}

impl Rows {
    /// The search field at the top of the menu.
    fn search(&mut self, ui: &mut Ui, id: egui::Id) {
        ui.add_space(2.0);
        let hint = egui::RichText::new(tl!("Search the menus")).color(self.look.dim).font(crate::theme::font(12.5));
        let (fill, edge) = if self.look.dark {
            (Color32::from_rgb(0x1F, 0x1F, 0x1F), Color32::from_rgb(0x50, 0x50, 0x50))
        } else {
            (Color32::WHITE, Color32::from_rgb(0xD1, 0xD1, 0xD1))
        };
        // SheetsWaraq's input colours: white (#1F1F1F in dark) with a light grey edge.
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, edge);
        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::new(1.0, edge);
        ui.add(egui::TextEdit::singleline(&mut self.query).background_color(fill).text_color(self.look.text).id(id.with("field")).hint_text(hint).font(crate::theme::font(12.5)).desired_width(ROW_WIDTH - 12.0).margin(vec2(6.0, 4.0)));
        ui.add_space(4.0);
    }

    fn filter(&self) -> String {
        self.query.trim().to_lowercase()
    }

    /// Whether a row named `label` shows under the search.
    fn shows(&self, label: &str) -> bool {
        let query = self.filter();
        query.is_empty() || label.to_lowercase().contains(&query)
    }

    /// One row: the icon column at the start edge, then the label; true when it ran.
    fn row(&mut self, ui: &mut Ui, icon: Option<Icon>, label: &str, enabled: bool) -> bool {
        self.row_checked(ui, icon, label, enabled, None)
    }

    /// [`row`](Rows::row) with a check state: a checked row frames its icon (a check mark without one).
    fn row_checked(&mut self, ui: &mut Ui, icon: Option<Icon>, label: &str, enabled: bool, checked: Option<bool>) -> bool {
        self.row_marked(ui, icon, label, enabled, checked, false)
    }

    /// A row of a one-of choice: checked like [`row_checked`](Rows::row_checked), announced as a radio item.
    fn row_radio(&mut self, ui: &mut Ui, icon: Option<Icon>, label: &str, enabled: bool, on: bool) -> bool {
        self.row_marked(ui, icon, label, enabled, Some(on), true)
    }

    fn row_marked(&mut self, ui: &mut Ui, icon: Option<Icon>, label: &str, enabled: bool, checked: Option<bool>, radio: bool) -> bool {
        if !self.shows(label) {
            return false;
        }
        let row = paint_row(ui, &self.look, icon, label, enabled, false, checked, radio);
        if row.hovered() {
            self.sub_open = None;
        }
        let ran = enabled && row.clicked();
        self.picked |= ran;
        ran
    }

    /// A row that fires `command`, enabled as the command is.
    fn command(&mut self, ui: &mut Ui, icon: Option<Icon>, label: &str, command: impl Into<CommandRef>) -> bool {
        let command = command.into();
        let (enabled, checked) = state(ui, &command);
        let ran = self.row_checked(ui, icon, label, enabled, checked);
        if ran {
            let _ = commands::fire(ui.ctx(), command, FireSource::Menu);
        }
        ran
    }

    /// A row that opens a submenu of `body`'s rows beside it while the pointer rests on it.
    fn submenu(&mut self, ui: &mut Ui, icon: Option<Icon>, label: &str, mut body: impl FnMut(&mut Rows, &mut Ui)) {
        if !self.filter().is_empty() {
            // While searching, the submenu's rows stand in the list like the rest.
            body(self, ui);
            return;
        }
        let row = paint_row(ui, &self.look, icon, label, true, true, None, false);
        if row.hovered() || row.clicked() {
            self.sub_open = Some(row.id);
        }
        let mut open = self.sub_open == Some(row.id);
        if !open {
            return;
        }
        Menu::submenu(label.to_string(), &row).id(row.id.with("submenu")).anchor(Anchor::Rect(row.rect)).open(Bind::bound(&mut open)).show(ui, |ui, _| {
            ui.spacing_mut().item_spacing.y = 0.0;
            body(self, ui);
        });
        if !open && self.sub_open == Some(row.id) {
            self.sub_open = None;
        }
    }

    /// A rule between groups; none while searching.
    fn separator(&self, ui: &mut Ui) {
        if !self.filter().is_empty() {
            return;
        }
        let (rect, _) = ui.allocate_exact_size(vec2(ROW_WIDTH, 7.0), Sense::hover());
        ui.painter().hline(rect.x_range().shrink(4.0), rect.center().y, Stroke::new(1.0, self.look.separator));
    }

    /// A muted caption over rows.
    fn heading(&self, ui: &mut Ui, label: &str) {
        if !self.filter().is_empty() {
            return;
        }
        let (rect, _) = ui.allocate_exact_size(vec2(ROW_WIDTH, 20.0), Sense::hover());
        let (x, align) = if self.look.rtl { (rect.right() - 36.0, Align2::RIGHT_CENTER) } else { (rect.left() + 36.0, Align2::LEFT_CENTER) };
        ui.painter().text(pos2(x, rect.center().y), align, label, crate::theme::font(12.0), self.look.dim);
    }

    /// PowerPoint's Paste Options: a caption over a row of icons (paste, keep text only), drawn as SheetsWaraq draws
    /// its paste icons; while searching, each is a row like the rest.
    fn paste_options(&mut self, ui: &mut Ui) {
        let options = [("edit.paste", "Paste", Icon::Paste), ("edit.pasteText", "Keep Text Only", Icon::TextBox)];
        if !self.filter().is_empty() {
            for (id, label, icon) in options {
                self.command(ui, Some(icon), tl!(label), id);
            }
            return;
        }
        ui.add_space(2.0);
        self.heading(ui, tl!("Paste Options:"));
        let look = self.look;
        let mut fired = None;
        ui.allocate_ui_with_layout(vec2(ROW_WIDTH, 28.0), egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(false), |ui| {
            let mut ui_dir = if look.rtl { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
            ui_dir = ui_dir.with_main_wrap(false);
            ui.with_layout(ui_dir, |ui| {
                ui.add_space(30.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                for (id, label, icon) in options {
                    let (enabled, _) = state(ui, &CommandRef::new(id));
                    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
                    if enabled && response.hovered() {
                        ui.painter().rect_filled(rect, 3.0, look.hover);
                    }
                    icon.paint_plain(ui.painter(), Rect::from_center_size(rect.center(), vec2(20.0, 20.0)), look.dark, look.rtl, !enabled);
                    let name = tl!(label);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, enabled, name));
                    let response = response.on_hover_text(name);
                    if enabled && response.clicked() {
                        fired = Some(id);
                    }
                }
            });
        });
        ui.add_space(2.0);
        if let Some(id) = fired {
            self.picked = true;
            let _ = commands::fire(ui.ctx(), CommandRef::new(id), FireSource::Menu);
        }
    }
}

/// Paints one SheetsWaraq menu row (236 by 24 points, the icon at 16 from the start edge, the label at 36, 12.5-point
/// text, a soft fill under the pointer) and returns its response; `submenu` adds the arrow at the end edge.
#[allow(clippy::too_many_arguments)]
fn paint_row(ui: &mut Ui, look: &Look, icon: Option<Icon>, label: &str, enabled: bool, submenu: bool, checked: Option<bool>, radio: bool) -> Response {
    let (rect, row) = ui.allocate_exact_size(vec2(ROW_WIDTH, 24.0), if enabled { Sense::click() } else { Sense::hover() });
    row.widget_info(|| match checked {
        Some(on) => {
            let role = if radio { egui::Role::MenuItemRadio } else { egui::Role::MenuItemCheckBox };
            egui::WidgetInfo::selected(role, enabled, on, label)
        }
        None => egui::WidgetInfo::labeled(egui::Role::MenuItem, enabled, label),
    });
    if enabled && row.hovered() {
        ui.painter().rect_filled(rect.shrink2(vec2(4.0, 0.0)), 3.0, look.hover);
    }
    let y = rect.center().y;
    let (icon_x, text_x, align) = if look.rtl {
        (rect.right() - 16.0, rect.right() - 36.0, Align2::RIGHT_CENTER)
    } else {
        (rect.left() + 16.0, rect.left() + 36.0, Align2::LEFT_CENTER)
    };
    let on = checked == Some(true);
    if on {
        let frame = Rect::from_center_size(pos2(icon_x, y), vec2(20.0, 20.0));
        ui.painter().rect(frame, 3.0, look.hover, Stroke::new(1.0, look.separator), egui::StrokeKind::Inside);
    }
    if let Some(icon) = icon.or(on.then_some(Icon::Check)) {
        icon.paint_plain(ui.painter(), Rect::from_center_size(pos2(icon_x, y), vec2(16.0, 16.0)), look.dark, look.rtl, !enabled);
    }
    let ink = if enabled { look.text } else { look.disabled };
    ui.painter().text(pos2(text_x, y), align, label, crate::theme::font(12.5), ink);
    if submenu {
        // A small solid triangle at the end edge, pointing the way the submenu opens.
        let x = if look.rtl { rect.left() + 14.0 } else { rect.right() - 14.0 };
        let d = if look.rtl { -1.0 } else { 1.0 };
        let points = vec![pos2(x - 2.5 * d, y - 4.0), pos2(x + 2.5 * d, y), pos2(x - 2.5 * d, y + 4.0)];
        ui.painter().add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
    }
    if enabled { row.on_hover_cursor(egui::CursorIcon::PointingHand) } else { row }
}

fn edit_points_menu(app: &SlideApp, ui: &mut Ui, rows: &mut Rows, shape: &slideswaraq_model::Shape) {
    if let Some((path, index)) = app.session.tool.edit_segment {
        let current = slideswaraq_engine::cmd::points::segment_kind_of(shape, path, index);
        for (label, kind) in [("Straight Segment", "straight"), ("Curved Segment", "curved")] {
            // The pair is a choice: the row of the segment's kind is the checked one (a radio row), whatever state the
            // parameterised command reports.
            let command = CommandRef::with_params("shape.segmentType", json!({"path": path, "segment": index, "type": kind}));
            let (enabled, _) = state(ui, &command);
            if rows.row_radio(ui, None, tl!(label), enabled, current == Some(kind)) {
                let _ = commands::fire(ui.ctx(), command, FireSource::Menu);
            }
        }
        let t = app.session.tool.edit_segment_t.unwrap_or(0.5);
        rows.command(ui, Some(Icon::Plus), tl!("Add Point"), CommandRef::with_params("shape.addPoint", json!({"path": path, "segment": index, "t": t})));
        let closed = slideswaraq_engine::cmd::points::closed_at(shape, path, index);
        if closed == Some(true) {
            rows.command(ui, Some(Icon::Minus), tl!("Delete Segment"), CommandRef::with_params("shape.deleteSegment", json!({"path": path, "segment": index})));
        } else {
            rows.row(ui, Some(Icon::Minus), tl!("Delete Segment"), false);
        }
        // Segments are indexed by their end vertex; opening cuts at the other end.
        let (label, id, at) = match closed {
            Some(false) => ("Close Path", "shape.closePath", index),
            _ => ("Open Path", "shape.openPath", slideswaraq_engine::cmd::points::segment_start_of(shape, path, index).unwrap_or(index)),
        };
        rows.command(ui, None, tl!(label), CommandRef::with_params(id, json!({"path": path, "index": at})));
        rows.separator(ui);
    } else if let Some((path, index)) = app.session.tool.edit_vertex {
        let current = slideswaraq_engine::cmd::points::kind_of(shape, path, index);
        for (label, kind) in [("Smooth Point", "smooth"), ("Straight Point", "straight"), ("Corner Point", "corner")] {
            let icon = (current == Some(kind)).then_some(Icon::Check);
            rows.command(ui, icon, tl!(label), CommandRef::with_params("shape.pointType", json!({"path": path, "index": index, "type": kind})));
        }
        rows.command(ui, Some(Icon::Minus), tl!("Delete Point"), CommandRef::with_params("shape.deletePoint", json!({"path": path, "index": index})));
        let (label, id) = match slideswaraq_engine::cmd::points::closed_at(shape, path, index) {
            Some(false) => ("Close Path", "shape.closePath"),
            _ => ("Open Path", "shape.openPath"),
        };
        rows.command(ui, None, tl!(label), CommandRef::with_params(id, json!({"path": path, "index": index})));
        rows.separator(ui);
    }
    rows.command(ui, Some(Icon::EditShape), tl!("Exit Edit Points"), CommandRef::with_params("shape.editPoints", json!({"on": false})));
}

fn spelling_menu(app: &mut SlideApp, ui: &mut Ui, rows: &mut Rows, word: &MenuWord) {
    if let Some(from) = word.delete_from {
        // Read the actual gap so tabs and nonbreaking spaces remain part of the checked range. The word
        // stays the one the menu opened on, so the command refuses a paragraph that has changed since.
        let gap = app
            .session
            .active()
            .and_then(|st| match word.tag {
                Tag::Shape { id, para } => st.shape(id)?.text.as_ref()?.paragraphs.get(para).map(|p| p.text()),
                Tag::Cell { id, row, col, para } => match &st.shape(id)?.kind {
                    slideswaraq_model::ShapeKind::Table(table) => table.cell(row, col)?.text.paragraphs.get(para).map(|p| p.text()),
                    _ => None,
                },
                Tag::Notes { .. } => None,
            })
            .map(|text| text.chars().skip(from).take(word.start - from).collect::<String>())
            .unwrap_or_else(|| " ".repeat(word.start - from));
        let cut = format!("{gap}{}", word.word);
        rows.command(ui, None, tl!("Delete Repeated Word"), CommandRef::with_params("review.spellingChange", spelling_params(word, from, &cut, "")));
    } else if word.suggestions.is_empty() {
        rows.heading(ui, tl!("(no spelling suggestions)"));
    }
    for suggestion in &word.suggestions {
        rows.command(ui, None, suggestion, CommandRef::with_params("review.spellingChange", spelling_params(word, word.start, &word.word, suggestion)));
    }
    rows.separator(ui);
    if rows.row(ui, None, tl!("Ignore All"), true) {
        app.squiggles.ignore(&word.word);
    }
    rows.command(ui, Some(Icon::Spelling), tl!("Add to Dictionary"), CommandRef::with_params("review.addToDictionary", json!({"word": word.word})));
    rows.separator(ui);
}

fn spelling_params(word: &MenuWord, start: usize, cut: &str, to: &str) -> Value {
    match word.tag {
        Tag::Shape { id, para } => json!({"shape": id, "para": para, "start": start, "word": cut, "to": to}),
        Tag::Cell { id, row, col, para } => json!({"shape": id, "row": row, "col": col, "para": para, "start": start, "word": cut, "to": to}),
        Tag::Notes { .. } => json!({}),
    }
}

fn text_items(app: &mut SlideApp, ui: &mut Ui, rows: &mut Rows) {
    rows.command(ui, Some(Icon::Fonts), tl!("Font…"), "format.fontDialog");
    rows.command(ui, Some(Icon::LineSpacing), tl!("Paragraph…"), "format.paragraphDialog");
    rows.command(ui, Some(Icon::Bullets), tl!("Bullets"), "format.bullets");
    rows.command(ui, Some(Icon::Numbering), tl!("Numbering"), "format.numbering");
    rows.separator(ui);
    if rows.row(ui, Some(Icon::Link), tl!("Link…"), true) {
        app.open_dialog("hyperlink", json!({}));
    }
    rows.separator(ui);
    rows.command(ui, Some(Icon::EditShape), tl!("Format Shape…"), CommandRef::with_params("view.pane", json!({"pane": "format"})));
}

fn shape_items(app: &mut SlideApp, ui: &mut Ui, rows: &mut Rows) {
    rows.command(ui, Some(Icon::TextBox), tl!("Edit Text"), "text.edit");
    if app.session.active().is_some_and(|st| st.selection.shapes.len() == 1 && st.selected_shapes().iter().all(|shape| !shape.is_line())) {
        rows.command(ui, Some(Icon::EditShape), tl!("Edit Points"), CommandRef::with_params("shape.editPoints", json!({"on": true})));
    }
    rows.command(ui, Some(Icon::Fonts), tl!("Font…"), "format.fontDialog");
    rows.command(ui, Some(Icon::LineSpacing), tl!("Paragraph…"), "format.paragraphDialog");
    rows.separator(ui);
    for (label, icon, items) in [
        ("Bring to Front", Icon::BringToFront, [("Bring to Front", "arrange.bringToFront", Icon::BringToFront), ("Bring Forward", "arrange.bringForward", Icon::BringForward)]),
        ("Send to Back", Icon::SendToBack, [("Send to Back", "arrange.sendToBack", Icon::SendToBack), ("Send Backward", "arrange.sendBackward", Icon::SendBackward)]),
        ("Group", Icon::Group, [("Group", "arrange.group", Icon::Group), ("Ungroup", "arrange.ungroup", Icon::Ungroup)]),
    ] {
        rows.submenu(ui, Some(icon), tl!(label), |rows, ui| {
            for (label, id, icon) in items {
                if id == "arrange.ungroup" && !crate::ribbon::arrange::ungroup_offered(app) {
                    rows.row(ui, Some(icon), tl!(label), false);
                } else {
                    rows.command(ui, Some(icon), tl!(label), id);
                }
            }
        });
    }
    let locked = app.session.active().is_some_and(|st| st.selected_shapes().iter().all(|shape| shape.locked));
    let (label, icon) = if locked { ("Unlock", Icon::Unlock) } else { ("Lock", Icon::Lock) };
    rows.command(ui, Some(icon), tl!(label), CommandRef::with_params("shape.lock", json!({"locked": !locked})));
    rows.separator(ui);
    let picture = app
        .session
        .active()
        .is_some_and(|st| st.selected_shapes().iter().any(|shape| matches!(shape.kind, slideswaraq_model::ShapeKind::Picture { .. })));
    if picture {
        rows.command(ui, Some(Icon::ChangePicture), tl!("Change Picture…"), "app.changePictureDialog");
    }
    for (label, id, icon) in [("Link…", "hyperlink", Icon::Link), ("Edit Alt Text…", "altText", Icon::AltText)] {
        if rows.row(ui, Some(icon), tl!(label), true) {
            app.open_dialog(id, json!({}));
        }
    }
    rows.separator(ui);
    rows.command(ui, Some(Icon::Star), tl!("Set as Default Shape"), "shape.setDefault");
    rows.command(ui, Some(Icon::SlideSize), tl!("Size and Position…"), "shape.sizePosition");
    rows.command(ui, Some(Icon::EditShape), tl!("Format Shape…"), CommandRef::with_params("view.pane", json!({"pane": "format"})));
}

fn slide_items(app: &mut SlideApp, ui: &mut Ui, rows: &mut Rows) {
    let layouts: Vec<(String, u32)> = app
        .session
        .active()
        .and_then(|st| st.doc.masters.first().map(|master| master.layouts.iter().map(|layout| (layout.name.clone(), layout.id.0)).collect()))
        .unwrap_or_default();
    rows.submenu(ui, Some(Icon::Layout), tl!("Layout"), |rows, ui| {
        for (name, id) in &layouts {
            rows.command(ui, None, name, CommandRef::with_params("slide.layout", json!({"layout": id})));
        }
    });
    rows.command(ui, Some(Icon::ResetSlide), tl!("Reset Slide"), "slide.reset");
    rows.separator(ui);
    let guides = app.ui.guides;
    rows.submenu(ui, Some(Icon::Guides), tl!("Grid and Guides"), |rows, ui| {
        rows.command(ui, guides.then_some(Icon::Check), tl!("Guides"), CommandRef::with_params("view.guides", json!({"on": !guides})));
        for (label, vertical) in [("Add Vertical Guide", true), ("Add Horizontal Guide", false)] {
            if rows.command(ui, None, tl!(label), CommandRef::with_params("guide.add", json!({"vertical": vertical}))) {
                // Queue visibility after addition, before Guides can seed defaults.
                let _ = commands::fire(ui.ctx(), CommandRef::with_params("view.guides", json!({"on": true})), FireSource::Menu);
            }
        }
    });
    rows.separator(ui);
    rows.command(ui, Some(Icon::FormatBackground), tl!("Format Background…"), CommandRef::with_params("view.pane", json!({"pane": "background"})));
    if rows.row(ui, Some(Icon::NewComment), tl!("New Comment"), true) {
        app.open_dialog("comment", json!({}));
    }
}
