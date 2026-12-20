use waraq::ui::contract::overlay::Anchor;
use waraq::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use waraq::ui::display::Divider;
use std::cell::RefCell;

use waraq::ui::menu::{Menu, MenuIcon, MenuIconRow, MenuItem};
use waraq::ui::runtime::commands::{self, CommandRef, FireSource};
use slideswaraq_engine::tools::Hit;
use egui::{Pos2, Response, Ui};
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
    menu.show(ui, |ui, _| {
        let Ok(mut held) = cell.try_borrow_mut() else { return };
        let app: &mut SlideApp = &mut held;
        let editing = app.session.active().and_then(|st| app.session.tool.editing_points(st).and_then(|id| st.shape(id).cloned()));
        if let Some(shape) = editing {
            edit_points_menu(app, ui, &shape);
            return;
        }
        // PowerPoint's "Search the menus": it opens the search of every command.
        if MenuItem::new(tl!("Search the menus")).icon(Icon::Search.id()).show(ui).ran {
            let _ = commands::fire(ui.ctx(), CommandRef::new("app.palette"), FireSource::Menu);
        }
        Divider::horizontal().show(ui);
        if let Some(word) = app.squiggles.menu_word.clone() {
            spelling_menu(app, ui, &word);
        }
        for (label, id, icon) in [("Cut", "edit.cut", Icon::Cut), ("Copy", "edit.copy", Icon::Copy)] {
            MenuItem::command(id).label(tl!(label)).icon(icon.id()).show(ui);
        }
        paste_options(ui);
        Divider::horizontal().show(ui);
        let editing = app.session.active().is_some_and(|st| st.selection.text.as_ref().is_some_and(|text| !text.notes));
        if editing {
            text_items(app, ui);
        } else if app.session.active().is_some_and(|st| !st.selection.shapes.is_empty()) {
            shape_items(app, ui);
        } else {
            slide_items(app, ui);
        }
    });
    drop(cell);
    if !open {
        app.canvas_menu = None;
        app.squiggles.menu_word = None;
    }
}

/// PowerPoint's Paste Options: a heading over a row of icons (paste, keep text only).
fn paste_options(ui: &mut Ui) {
    let commands = ["edit.paste", "edit.pasteText"];
    let enabled = commands.map(|id| commands::resolve(ui.ctx(), CommandRef::new(id)).enabled);
    let icons = [
        MenuIcon::new(Icon::Paste.id(), tl!("Paste")).enabled(enabled[0]),
        MenuIcon::new(Icon::TextBox.id(), tl!("Keep Text Only")).enabled(enabled[1]),
    ];
    let _ = MenuItem::heading(tl!("Paste Options:")).show(ui);
    if let Some(id) = MenuIconRow::new(tl!("Paste Options:"), &icons).show(ui).picked.and_then(|at| commands.get(at)) {
        let _ = commands::fire(ui.ctx(), CommandRef::new(*id), FireSource::Menu);
    }
}

fn edit_points_menu(app: &SlideApp, ui: &mut Ui, shape: &slideswaraq_model::Shape) {
    if let Some((path, index)) = app.session.tool.edit_segment {
        let current = slideswaraq_engine::cmd::points::segment_kind_of(shape, path, index);
        for (label, kind) in [("Straight Segment", "straight"), ("Curved Segment", "curved")] {
            MenuItem::command(CommandRef::with_params("shape.segmentType", json!({"path": path, "segment": index, "type": kind})))
                .label(tl!(label))
                .radio_mark(current == Some(kind))
                .show(ui);
        }
        let t = app.session.tool.edit_segment_t.unwrap_or(0.5);
        MenuItem::command(CommandRef::with_params("shape.addPoint", json!({"path": path, "segment": index, "t": t})))
            .label(tl!("Add Point"))
            .show(ui);
        let closed = slideswaraq_engine::cmd::points::closed_at(shape, path, index);
        MenuItem::command(CommandRef::with_params("shape.deleteSegment", json!({"path": path, "segment": index})))
            .label(tl!("Delete Segment"))
            .enabled(closed == Some(true))
            .show(ui);
        // Segments are indexed by their end vertex; opening cuts at the other end.
        let (label, id, at) = match closed {
            Some(false) => ("Close Path", "shape.closePath", index),
            _ => ("Open Path", "shape.openPath", slideswaraq_engine::cmd::points::segment_start_of(shape, path, index).unwrap_or(index)),
        };
        MenuItem::command(CommandRef::with_params(id, json!({"path": path, "index": at}))).label(tl!(label)).show(ui);
        Divider::horizontal().show(ui);
    } else if let Some((path, index)) = app.session.tool.edit_vertex {
        let current = slideswaraq_engine::cmd::points::kind_of(shape, path, index);
        for (label, kind) in [("Smooth Point", "smooth"), ("Straight Point", "straight"), ("Corner Point", "corner")] {
            MenuItem::command(CommandRef::with_params("shape.pointType", json!({"path": path, "index": index, "type": kind})))
                .label(tl!(label))
                .radio_mark(current == Some(kind))
                .show(ui);
        }
        MenuItem::command(CommandRef::with_params("shape.deletePoint", json!({"path": path, "index": index}))).label(tl!("Delete Point")).show(ui);
        let (label, id) = match slideswaraq_engine::cmd::points::closed_at(shape, path, index) {
            Some(false) => ("Close Path", "shape.closePath"),
            _ => ("Open Path", "shape.openPath"),
        };
        MenuItem::command(CommandRef::with_params(id, json!({"path": path, "index": index}))).label(tl!(label)).show(ui);
        Divider::horizontal().show(ui);
    }
    MenuItem::command(CommandRef::with_params("shape.editPoints", json!({"on": false}))).label(tl!("Exit Edit Points")).show(ui);
}

fn spelling_menu(app: &mut SlideApp, ui: &mut Ui, word: &MenuWord) {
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
        MenuItem::command(CommandRef::with_params("review.spellingChange", spelling_params(word, from, &cut, "")))
            .label(tl!("Delete Repeated Word"))
            .show(ui);
    } else if word.suggestions.is_empty() {
        MenuItem::heading(tl!("(no spelling suggestions)")).show(ui);
    }
    for suggestion in &word.suggestions {
        MenuItem::command(CommandRef::with_params("review.spellingChange", spelling_params(word, word.start, &word.word, suggestion)))
            .label(suggestion.clone())
            .show(ui);
    }
    Divider::horizontal().show(ui);
    if MenuItem::new(tl!("Ignore All")).show(ui).ran {
        app.squiggles.ignore(&word.word);
    }
    MenuItem::command(CommandRef::with_params("review.addToDictionary", json!({"word": word.word}))).label(tl!("Add to Dictionary")).show(ui);
    Divider::horizontal().show(ui);
}

fn spelling_params(word: &MenuWord, start: usize, cut: &str, to: &str) -> Value {
    match word.tag {
        Tag::Shape { id, para } => json!({"shape": id, "para": para, "start": start, "word": cut, "to": to}),
        Tag::Cell { id, row, col, para } => json!({"shape": id, "row": row, "col": col, "para": para, "start": start, "word": cut, "to": to}),
        Tag::Notes { .. } => json!({}),
    }
}

fn text_items(app: &mut SlideApp, ui: &mut Ui) {
    for (label, id) in [("Paragraph…", "format.paragraphDialog"), ("Bullets", "format.bullets"), ("Numbering", "format.numbering")] {
        MenuItem::command(id).label(tl!(label)).show(ui);
    }
    if MenuItem::new(tl!("Link…")).show(ui).ran {
        app.open_dialog("hyperlink", json!({}));
    }
    Divider::horizontal().show(ui);
    MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": "format"}))).label(tl!("Format Shape…")).show(ui);
}

fn shape_items(app: &mut SlideApp, ui: &mut Ui) {
    MenuItem::command("text.edit").label(tl!("Edit Text")).show(ui);
    if app.session.active().is_some_and(|st| st.selection.shapes.len() == 1 && st.selected_shapes().iter().all(|shape| !shape.is_line())) {
        MenuItem::command(CommandRef::with_params("shape.editPoints", json!({"on": true}))).label(tl!("Edit Points")).show(ui);
    }
    for (label, id) in [("Font…", "format.fontDialog"), ("Paragraph…", "format.paragraphDialog")] {
        MenuItem::command(id).label(tl!(label)).show(ui);
    }
    for (label, rows) in [
        ("Bring to Front", [("Bring to Front", "arrange.bringToFront"), ("Bring Forward", "arrange.bringForward")]),
        ("Send to Back", [("Send to Back", "arrange.sendToBack"), ("Send Backward", "arrange.sendBackward")]),
        ("Group", [("Group", "arrange.group"), ("Ungroup", "arrange.ungroup")]),
    ] {
        Menu::submenu_row(ui, tl!(label), |ui, _| {
            for (label, id) in rows {
                MenuItem::command(id).label(tl!(label)).show(ui);
            }
        });
    }
    let locked = app.session.active().is_some_and(|st| st.selected_shapes().iter().all(|shape| shape.locked));
    MenuItem::command(CommandRef::with_params("shape.lock", json!({"locked": !locked}))).label(tl!(if locked { "Unlock" } else { "Lock" })).show(ui);
    let picture = app
        .session
        .active()
        .is_some_and(|st| st.selected_shapes().iter().any(|shape| matches!(shape.kind, slideswaraq_model::ShapeKind::Picture { .. })));
    if picture {
        MenuItem::command("app.changePictureDialog").label(tl!("Change Picture…")).show(ui);
    }
    for (label, id) in [("Link…", "hyperlink"), ("Edit Alt Text…", "altText")] {
        if MenuItem::new(tl!(label)).show(ui).ran {
            app.open_dialog(id, json!({}));
        }
    }
    for (label, id) in [("Set as Default Shape", "shape.setDefault"), ("Size and Position…", "shape.sizePosition")] {
        MenuItem::command(id).label(tl!(label)).show(ui);
    }
    MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": "format"}))).label(tl!("Format Shape…")).show(ui);
}

fn slide_items(app: &mut SlideApp, ui: &mut Ui) {
    Menu::submenu_row(ui, tl!("Layout"), |ui, _| {
        let layouts: Vec<(String, u32)> = app
            .session
            .active()
            .and_then(|st| st.doc.masters.first().map(|master| master.layouts.iter().map(|layout| (layout.name.clone(), layout.id.0)).collect()))
            .unwrap_or_default();
        for (name, id) in layouts {
            MenuItem::command(CommandRef::with_params("slide.layout", json!({"layout": id}))).label(name).show(ui);
        }
    });
    Menu::submenu_row(ui, tl!("Grid and Guides"), |ui, _| {
        MenuItem::command(CommandRef::with_params("view.guides", json!({"on": !app.ui.guides})))
            .label(tl!("Guides"))
            .check(app.ui.guides)
            .keep_open(true)
            .show(ui);
        for (label, vertical) in [("Add Vertical Guide", true), ("Add Horizontal Guide", false)] {
            if MenuItem::command(CommandRef::with_params("guide.add", json!({"vertical": vertical}))).label(tl!(label)).show(ui).ran {
                // Queue visibility after addition, before Guides can seed defaults.
                let _ = commands::fire(ui.ctx(), CommandRef::with_params("view.guides", json!({"on": true})), FireSource::Menu);
            }
        }
    });
    MenuItem::command("slide.reset").label(tl!("Reset Slide")).show(ui);
    MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": "background"}))).label(tl!("Format Background…")).show(ui);
    if MenuItem::new(tl!("New Comment")).show(ui).ran {
        app.open_dialog("comment", json!({}));
    }
}
