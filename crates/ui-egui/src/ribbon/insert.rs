use super::galleries::{Fl, kurbo_flatten, layout_gallery, shapes_gallery};
use super::view::zoom_menu;
use super::{Icon, SlideApp, states};
use waraq::keymap::CommandRef;
use waraq::menu::ribbon::{RibbonGroup, RibbonRow};
use waraq::pages::ui::TableSizePicker;
use waraq::ui::buttons::{Arrangement, Button, SplitButton, SplitMenu};
use waraq::ui::contract::{Bind, BodyCx, Entry, MemoKey, MemoProps, Props as _, Show as _, ShowContainer as _, TooltipSpec, Trigger};
use waraq::ui::display::Divider;
use waraq::ui::menu::{Menu, MenuItem};
use waraq::ui::pickers::{IconPicker, IconPickerGroup, IconPickerGroups, IconPickerItem, IconPickerSearch};
use waraq::ui::popover::Popover;
use waraq::ui::primitives::{Glyph, IconSpec};
use waraq::ui::runtime::access::PopupKind;
use waraq::ui::runtime::commands;
use waraq::ui::style::UiTokens;
use slideswaraq_engine::ToolKind;
use egui::{Color32, Rect, Ui, pos2};
use serde_json::json;
use std::sync::OnceLock;

fn photo_album_button(app: &mut SlideApp, ui: &mut Ui) {
    let entries = [
        Entry::new("insert.photoAlbum", tl!("New Photo Album…")).icon(Icon::PhotoAlbum.id()).enabled(commands::resolve(ui.ctx(), "insert.photoAlbum").enabled),
        Entry::new("insert.photoAlbumEdit", tl!("Edit Photo Album…")).icon(Icon::Pencil.id()).enabled(commands::resolve(ui.ctx(), "insert.photoAlbumEdit").enabled),
    ];
    let picked = SplitButton::command("insert.photoAlbum", SplitMenu::Entries(&entries))
        .label(tl!("Photo Album"))
        .icon(Icon::PhotoAlbum.id())
        .arrangement(Arrangement::Stacked)
        .arrow_label(tl!("Photo Album options"))
        .show(ui);
    if let Some(id) = picked.chosen {
        let _ = app.run(id, json!({}));
    }
}

/// Opens the groups for inserting slide content.
pub(crate) fn insert(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("slides", tl!("Slides"), Icon::NewSlide.id().into()), |ui| {
        SplitButton::<()>::command("slide.new", SplitMenu::Body(Box::new(|ui, cx| layout_gallery(app, ui, cx, "slide.new"))))
            .icon(Icon::NewSlide.id())
            .arrangement(Arrangement::Stacked)
            .arrow_label(crate::i18n::fmt(tl!("{name} options"), &[("name", crate::i18n::t_flat("New Slide").as_str())]))
            .show(ui);
    });
    row.group(RibbonGroup::new("tables", tl!("Tables"), Icon::Table.id().into()), |ui| {
        let button = Button::new(tl!("Table"))
            .icon(Icon::Table.id())
            .arrangement(Arrangement::Stacked)
            .enabled(commands::resolve(ui.ctx(), "insert.table").enabled)
            .show(ui);
        Menu::new(crate::i18n::fmt(tl!("{name} options"), &[("name", tl!("Table"))])).opened_by(&button.response, Trigger::Click).show(
            ui,
            |ui, cx| {
                if let Some((rows, columns)) = TableSizePicker::new(tl!("Insert Table")).show(ui).picked {
                    let _ = app.run("insert.table", json!({"rows": rows, "cols": columns}));
                    cx.request_close();
                }
                Divider::horizontal().show(ui);
                if MenuItem::new(tl!("Insert Table…")).show(ui).ran {
                    app.open_dialog("table", json!({}));
                    cx.request_close();
                }
                MenuItem::command(states::tool_ref(&ToolKind::Shape { preset: slideswaraq_engine::tools::DRAW_TABLE.into() }, false))
                    .label(tl!("Draw Table"))
                    .show(ui);
            },
        );
    });
    row.group(RibbonGroup::new("pictures", tl!("Images"), Icon::Picture.id().into()), |ui| {
        Button::command("app.insertPictureDialog").label(tl!("Pictures")).icon(Icon::Picture.id()).arrangement(Arrangement::Stacked).show(ui);
        photo_album_button(app, ui);
        Button::new(tl!("Screenshot"))
            .icon(Icon::Screenshot.id())
            .arrangement(Arrangement::Stacked)
            .enabled(false)
            .tooltip(TooltipSpec::new(tl!("Screenshot")).disabled_text(tl!("Screenshot (not available yet)")))
            .show(ui);
    });
    row.group(RibbonGroup::new("illustrations", tl!("Illustrations"), Icon::Shapes.id().into()), |ui| {
        let shapes = Button::new(tl!("Shapes"))
            .icon(Icon::Shapes.id())
            .arrangement(Arrangement::Stacked)
            .enabled(commands::resolve(ui.ctx(), "shape.insert").enabled)
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tl!("Shapes")).opened_by(&shapes.response, Trigger::Click).show(ui, |ui, cx| {
            if let Some(preset) = shapes_gallery(ui, cx) {
                let tool = states::tool_ref(&ToolKind::Shape { preset: preset.into() }, false);
                let _ = app.run(&tool.id, tool.params);
                cx.request_close();
            }
        });
        let icons = Button::new(tl!("Icons"))
            .icon(Icon::Icons.id())
            .arrangement(Arrangement::Stacked)
            .enabled(commands::resolve(ui.ctx(), "insert.icon").enabled)
            .popup(PopupKind::Dialog)
            .show(ui);
        Popover::new(tl!("Icons"), Bind::kept()).overlay(|overlay| overlay.opened_by(&icons.response, Trigger::Click)).show(ui, |ui, cx| {
            icons_popup(app, ui, cx);
        });
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "smartart"})))
            .label(tl!("Diagram"))
            .icon(Icon::SmartArt.id())
            .arrangement(Arrangement::Stacked)
            .show(ui);
        let chart = Button::new(tl!("Chart"))
            .icon(Icon::Chart.id())
            .arrangement(Arrangement::Stacked)
            .enabled(commands::resolve(ui.ctx(), "insert.chart").enabled)
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tl!("Chart types")).opened_by(&chart.response, Trigger::Click).show(ui, |ui, cx| {
            if let Some(kind) = chart_gallery(ui, cx, "insert.chart", None) {
                let _ = app.run("insert.chart", json!({"type": format!("{kind:?}")}));
            }
        });
    });
    row.group(RibbonGroup::new("links", tl!("Links"), Icon::Link.id().into()), |ui| {
        let zoom = Button::new(tl!("Zoom"))
            .icon(Icon::Zoom.id())
            .arrangement(Arrangement::Stacked)
            .enabled(commands::resolve(ui.ctx(), "insert.zoom").enabled)
            .popup(PopupKind::Dialog)
            .show(ui);
        Popover::new(tl!("Zoom destinations"), Bind::kept()).overlay(|overlay| overlay.opened_by(&zoom.response, Trigger::Click)).show(ui, |ui, cx| {
            zoom_menu(app, ui, cx);
        });
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "hyperlink"})))
            .label(tl!("Link"))
            .icon(Icon::Link.id())
            .arrangement(Arrangement::Stacked)
            .show(ui);
        let action = Button::new(tl!("Action"))
            .icon(Icon::Action.id())
            .arrangement(Arrangement::Stacked)
            .enabled(commands::resolve(ui.ctx(), "insert.actionButton").enabled)
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(crate::i18n::fmt(tl!("{name} options"), &[("name", tl!("Action"))])).opened_by(&action.response, Trigger::Click).show(
            ui,
            |ui, cx| {
                for kind in ["back", "forward", "beginning", "end", "home", "information", "return", "movie", "document", "sound", "help", "custom"] {
                    MenuItem::command(CommandRef::with_params("insert.actionButton", json!({"kind": kind})))
                        .label(crate::i18n::fmt(tl!("Action Button: {kind}"), &[("kind", crate::i18n::tc("Action button", kind))]))
                        .show(ui);
                }
                Divider::horizontal().show(ui);
                let has_selection = app.session.active().is_some_and(|s| !s.selection.shapes.is_empty());
                if MenuItem::new(tl!("Action Settings…")).enabled(has_selection).show(ui).ran {
                    app.open_dialog("action", json!({}));
                    cx.request_close();
                }
            },
        );
    });
    row.group(RibbonGroup::new("comments", tl!("Comments"), Icon::Comment.id().into()), |ui| {
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "comment"})))
            .label(tl!("Comment"))
            .icon(Icon::Comment.id())
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
    row.group(RibbonGroup::new("text", tl!("Text"), Icon::TextBox.id().into()), |ui| {
        Button::command("insert.textBox").icon(Icon::TextBox.id()).arrangement(Arrangement::Stacked).show(ui);
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "headerFooter"})))
            .label(crate::i18n::t_flat("Header & Footer"))
            .icon(Icon::HeaderFooter.id())
            .arrangement(Arrangement::Stacked)
            .show(ui);
        let decorative = Button::new(tl!("Decorative Text"))
            .icon(Icon::WordArt.id())
            .arrangement(Arrangement::Stacked)
            .enabled(commands::resolve(ui.ctx(), "insert.wordArt").enabled)
            .show(ui);
        Menu::new(tl!("Decorative Text styles")).opened_by(&decorative.response, Trigger::Click).show(ui, |ui, _| {
            for style in 0..6 {
                MenuItem::command(CommandRef::with_params("insert.wordArt", json!({"style": style})))
                    .label(crate::i18n::fmt(tl!("Decorative Text style {n}"), &[("n", (style + 1).to_string().as_str())]))
                    .show(ui);
            }
        });
        Button::command("insert.dateTime").icon(Icon::DateTime.id()).arrangement(Arrangement::Stacked).show(ui);
        Button::command("insert.slideNumber").icon(Icon::SlideNumber.id()).arrangement(Arrangement::Stacked).show(ui);
    });
    row.group(RibbonGroup::new("symbols", tl!("Symbols"), Icon::Symbol.id().into()), |ui| {
        for (id, icon, label) in [("equation", Icon::Equation, "Equation"), ("symbol", Icon::Symbol, "Symbol")] {
            Button::command(CommandRef::with_params("app.dialog", json!({"id": id})))
                .label(tl!(label))
                .icon(icon.id())
                .arrangement(Arrangement::Stacked)
                .show(ui);
        }
    });
    row.group(RibbonGroup::new("media", tl!("Media"), Icon::Video.id().into()), |ui| {
        Button::command("app.insertVideoDialog").label(tl!("Video")).icon(Icon::Video.id()).arrangement(Arrangement::Stacked).show(ui);
        Button::command("app.insertAudioDialog").label(tl!("Audio")).icon(Icon::Audio.id()).arrangement(Arrangement::Stacked).show(ui);
    });
}

fn icons_popup(app: &mut SlideApp, ui: &mut Ui, cx: &mut BodyCx<'_>) {
    static GLYPHS: OnceLock<Vec<IconGlyph>> = OnceLock::new();
    let glyphs = GLYPHS.get_or_init(|| slideswaraq_engine::icons::icons().iter().map(|icon| IconGlyph { name: icon.name }).collect());
    let mut groups: Vec<IconPickerGroup<&'static str>> = Vec::new();
    for (icon, glyph) in slideswaraq_engine::icons::icons().iter().zip(glyphs) {
        // Category and name in the interface language; the English name stays a search word.
        let category = crate::i18n::tc("Icon", icon.category);
        let label = crate::i18n::tc("Icon", icon.label);
        let at = match groups.iter().position(|group| group.name == category) {
            Some(at) => at,
            None => {
                groups.push(IconPickerGroup::new(category, Vec::new()));
                groups.len() - 1
            }
        };
        groups[at].items.push(IconPickerItem::new(icon.name, label).keywords(vec![icon.label.to_lowercase(), label.to_string()]).icon(IconSpec::glyph(glyph)));
    }
    // The library scrolls its own rows under the search field, showing as many rows as production's 420-point list.
    if let Some(name) = IconPicker::new(tl!("Icons"), Bind::given(None), &groups)
        .group_display(IconPickerGroups::FlatWhileSearching)
        .search(IconPickerSearch::KeepsQuery)
        .empty(tl!("No icons match."))
        .max_rows(12)
        .columns(9)
        .show(ui)
        .picked
    {
        let _ = app.run("insert.icon", json!({"name": name}));
        cx.request_close();
    }
}

struct IconGlyph {
    name: &'static str,
}

impl MemoProps for IconGlyph {
    fn key(&self, key: &mut MemoKey) {
        key.feed_hash(&self.name);
    }
}

impl Glyph for IconGlyph {
    fn paint(&self, painter: &egui::Painter, _tokens: &UiTokens, rect: Rect, color: Color32, _mirrored: bool) {
        let Some(icon) = slideswaraq_engine::icons::find(self.name) else { return };
        let Some(outline) = slideswaraq_engine::icons::outline(self.name) else { return };
        let mut path = outline.clone();
        let view = slideswaraq_engine::icons::VIEW;
        path.apply_affine(slideswaraq_geom::Affine::scale_non_uniform(rect.width().max(1.0) as f64 / view, rect.height().max(1.0) as f64 / view));
        let width = (rect.width() * icon.stroke as f32 / view as f32).clamp(1.0, 3.5);
        let stroke_path = |points: Vec<egui::Pos2>, closed: bool| {
            if points.len() > 1 {
                if !closed {
                    painter.circle_filled(points[0], width / 2.0, color);
                    painter.circle_filled(points[points.len() - 1], width / 2.0, color);
                }
                painter.add(egui::Shape::Path(egui::epaint::PathShape {
                    points,
                    closed,
                    fill: Color32::TRANSPARENT,
                    stroke: egui::epaint::PathStroke::new(width, color),
                }));
            }
        };
        let mut points = Vec::new();
        kurbo_flatten(&path, |element| match element {
            Fl::Move(x, y) => {
                stroke_path(std::mem::take(&mut points), false);
                points.push(pos2(rect.min.x + x as f32, rect.min.y + y as f32));
            }
            Fl::Line(x, y) => points.push(pos2(rect.min.x + x as f32, rect.min.y + y as f32)),
            Fl::Close => stroke_path(std::mem::take(&mut points), true),
        });
        stroke_path(points, false);
    }
}

/// The shared chart-type picture of `kind` for gallery tiles (48 px or larger; small buttons keep the `chart_*` icons).
/// Surface has no picture of its own and shows the area one.
pub(super) fn chart_type_icon(kind: slideswaraq_model::chart::ChartType) -> Icon {
    use slideswaraq_model::chart::ChartType as T;
    match kind {
        T::Column => Icon::ChartTypeColumnClustered,
        T::StackedColumn => Icon::ChartTypeColumnStacked,
        T::PercentColumn => Icon::ChartTypeColumnStacked100,
        T::Bar => Icon::ChartTypeBarClustered,
        T::StackedBar => Icon::ChartTypeBarStacked,
        T::PercentBar => Icon::ChartTypeBarStacked100,
        T::Line => Icon::ChartTypeLine,
        T::LineMarkers => Icon::ChartTypeLineMarkers,
        T::StackedLine => Icon::ChartTypeLineStacked,
        T::Area | T::Surface => Icon::ChartTypeArea,
        T::StackedArea => Icon::ChartTypeAreaStacked,
        T::Pie => Icon::ChartTypePie,
        T::Doughnut => Icon::ChartTypeDoughnut,
        T::Scatter => Icon::ChartTypeScatter,
        T::Bubble => Icon::ChartTypeBubble,
        T::Radar | T::FilledRadar => Icon::ChartTypeRadar,
        T::Stock => Icon::ChartTypeStock,
        T::Histogram => Icon::ChartTypeHistogram,
        T::Pareto => Icon::ChartTypePareto,
        T::BoxWhisker => Icon::ChartTypeBoxWhisker,
        T::Waterfall => Icon::ChartTypeWaterfall,
        T::Funnel => Icon::ChartTypeFunnel,
        T::Treemap => Icon::ChartTypeTreemap,
        T::Sunburst => Icon::ChartTypeSunburst,
        T::RegionMap => Icon::ChartTypeColumnClustered,
        T::Combo => Icon::ChartTypeCombo,
    }
}

/// The chart-type gallery of Insert ▸ Chart and Change Chart Type: each type's picture from the shared set, named
/// below it, the main types first and the newer ones in their own group. `current` is marked selected.
pub(super) fn chart_gallery(
    ui: &mut Ui,
    cx: &mut BodyCx<'_>,
    id_salt: &str,
    current: Option<slideswaraq_model::chart::ChartType>,
) -> Option<slideswaraq_model::chart::ChartType> {
    use waraq::ui::contract::{ActivateOn, CollectionEvent, SelectMode, ShowCollection as _};
    use waraq::ui::list::ThumbAspect;
    use waraq::ui::tile_grid::{CaptionPlace, Tile, TileGrid, TileGroup};
    let types = chart_menu_types();
    let mut tiles: Vec<(String, slideswaraq_model::chart::ChartType)> = Vec::new();
    let mut groups = Vec::new();
    for (i, part) in types.split(Option::is_none).enumerate() {
        let start = tiles.len();
        tiles.extend(part.iter().flatten().map(|kind| (format!("{kind:?}"), *kind)));
        let label = if i == 0 { tl!("Charts") } else { tl!("More Chart Types") };
        groups.push(TileGroup::new(label.to_string(), start, tiles.len() - start, label));
    }
    let current = current.map(|kind| format!("{kind:?}"));
    let selection = waraq::behavior::Selection::new(current.clone().into_iter().collect(), current.clone(), current);
    let source = waraq::behavior::keyed(&tiles, |(key, _)| key.clone()).with_text(|(_, kind)| tl!(kind.label()).into());
    let out = TileGrid::<String>::new(tl!("Chart types"))
        .id_salt(id_salt)
        .natural_height(true)
        .card_columns(5)
        .caption(CaptionPlace::Below)
        .groups(&groups)
        .select(SelectMode::Single)
        .selection(Bind::given(selection))
        .activate(ActivateOn::Click)
        .slow_click_rename(false)
        .show_items(ui, &source, &mut |key, _| {
            let Some((_, kind)) = tiles.iter().find(|(k, _)| k == key) else { return Tile::new(key.clone()) };
            let icon = chart_type_icon(*kind).id();
            Tile::new(tl!(kind.label())).thumb(ThumbAspect::new(1, 1), move |paint, rect| {
                // The picture fills the tile's picture area (at least 48 px), drawn by the shared set at that size.
                let side = rect.width().min(rect.height()).max(48.0);
                paint.with_draw(|draw| draw.icon(egui::Rect::from_center_size(rect.center(), egui::vec2(side, side) * 0.86), &icon));
            })
        });
    let picked = out.response.events.iter().find_map(|event| match event {
        CollectionEvent::Activate(key) => tiles.iter().find(|(k, _)| k == key).map(|(_, kind)| *kind),
        _ => None,
    });
    if picked.is_some() {
        cx.request_close();
    }
    picked
}

/// The chart types in the Insert Chart and Change Chart Type menus: the main ones, a separator
/// (`None`), then the Office 2016 types not already listed.
pub(super) fn chart_menu_types() -> Vec<Option<slideswaraq_model::chart::ChartType>> {
    use slideswaraq_model::chart::ChartType;
    let mut v: Vec<Option<ChartType>> = ChartType::MAIN.iter().copied().map(Some).collect();
    v.push(None);
    v.extend(ChartType::OFFICE_2016.iter().copied().filter(|k| !ChartType::MAIN.contains(k)).map(Some));
    v
}
