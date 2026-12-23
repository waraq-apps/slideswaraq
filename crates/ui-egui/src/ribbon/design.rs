use crate::{SlideApp, icons::Icon, theme};
use waraq::behavior::{Selection, SelectionChange, keyed};
use waraq::keymap::CommandRef;
use waraq::menu::ribbon::{Gallery, GalleryFace, GalleryItem, GalleryMore, RibbonGroup, RibbonRow};
use waraq::ui::buttons::{Arrangement, Button};
use waraq::ui::contract::{
    Bind, BodyCx, CollectionEvent, PopupKind, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing, Trigger,
};
use waraq::ui::fonts::FontRef;
use waraq::ui::list::{ThumbAspect, ThumbSize};
use waraq::ui::menu::{Menu, MenuItem};
use waraq::ui::primitives::{ContentPainterCx, DocRun, DocText, FacePaint, PaintShape};
use waraq::ui::style::DataColor;
use waraq::ui::tile_grid::{CaptionPlace, PictureEdge, Tile, TileGrid, TileGroup};
use egui::{Color32, CornerRadius, Rect, Ui, pos2, vec2};
use serde_json::json;

/// Opens the document design controls in the ribbon.
pub(crate) fn design(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    let themes = slideswaraq_model::theme::builtin_themes();
    let current = app.session.active().and_then(|d| d.doc.masters.first().map(|m| m.theme.name.clone())).unwrap_or_default();
    let names: Vec<_> = themes.iter().map(|t| t.name.clone()).collect();
    let paints: Vec<Box<dyn Fn(&ContentPainterCx, Rect) + '_>> = themes
        .iter()
        .map(|th| Box::new(move |cx: &ContentPainterCx, r| paint_theme_tile(cx, r, th)) as Box<dyn Fn(&ContentPainterCx, Rect)>)
        .collect();
    let items: Vec<_> = names
        .iter()
        .zip(&paints)
        .enumerate()
        .map(|(i, (name, paint))| GalleryItem { key: i, label: crate::i18n::tc("Theme", name).to_string().into(), face: GalleryFace::Paint(&**paint) })
        .collect();
    let selected = names.iter().position(|n| *n == current);
    row.group(RibbonGroup::new("themes", tl!("Themes"), Icon::Themes.id().into()), |ui| {
        let mut more_pick = None;
        let mut more = |ui: &mut Ui, cx: &mut BodyCx<'_>| {
            if let Some(i) = grid_pick(ui, TileGrid::new(tl!("Themes")).card_columns(4), themes.len(), selected, |i| {
                let th = &themes[i];
                Tile::new(crate::i18n::tc("Theme", &names[i]).to_string()).thumb(ThumbAspect::new(3, 2), move |cx, r| paint_theme_tile(cx, r, th))
            }) {
                more_pick = Some(names[i].clone());
                cx.request_close();
            }
        };
        let output = Gallery::new(tl!("Themes"), &items, selected.as_ref())
            .tiles(5, 2)
            .aspect(ThumbAspect::new(3, 2))
            // As PowerPoint: the theme tiles carry no caption (a name under a narrow tile broke mid-word); the
            // pointer names the theme.
            .caption(CaptionPlace::None)
            .more(GalleryMore::Body(&mut more))
            .show(ui);
        if let Some(name) = output.picked.and_then(|i| names.get(i).cloned()).or(more_pick) {
            let _ = app.run("design.theme", json!({"name": name}));
        }
        // PLAN: plan error: design.browseTheme requires import data; the picker command is app.browseThemeDialog.
        Button::command("app.browseThemeDialog").label(tl!("Browse for Themes…")).icon(Icon::Themes.id()).show(ui);
    });
    if let Some(th) = app.session.active().and_then(|d| d.doc.masters.first().map(|m| m.theme.clone())) {
        let variants = slideswaraq_model::theme::theme_variants(&th);
        let tiles: Vec<_> = variants.iter().map(|c| slideswaraq_model::Theme { colors: c.clone(), ..th.clone() }).collect();
        let current = variants.iter().position(|c| c.colors == th.colors.colors);
        let paints: Vec<Box<dyn Fn(&ContentPainterCx, Rect) + '_>> = tiles
            .iter()
            .map(|th| Box::new(move |cx: &ContentPainterCx, r| paint_theme_tile(cx, r, th)) as Box<dyn Fn(&ContentPainterCx, Rect)>)
            .collect();
        let items: Vec<_> = tiles
            .iter()
            .zip(&paints)
            .enumerate()
            .map(|(i, (th, paint))| GalleryItem { key: i, label: th.colors.name.clone().into(), face: GalleryFace::Paint(&**paint) })
            .collect();
        row.group(RibbonGroup::new("variants", tl!("Variants"), Icon::Themes.id().into()), |ui| {
            if let Some(index) = Gallery::new(tl!("Variants"), &items, current.as_ref())
                .tiles(4, 2)
                .aspect(ThumbAspect::new(3, 2))
                .caption(CaptionPlace::None)
                .show(ui)
                .picked
            {
                let _ = app.run("design.variant", json!({"index": index}));
            }
        });
    }
    row.group(RibbonGroup::new("theme-options", tl!("Customize"), Icon::Colors.id().into()), |ui| {
        ui.horizontal(|ui| {
            let button = Button::new(tl!("Colors")).icon(Icon::Colors.id()).arrangement(Arrangement::Stacked).popup(PopupKind::Menu).show(ui);
            Menu::new(tl!("Colors")).opened_by(&button.response, Trigger::Click).show(ui, |ui, _| {
                for (i, cs) in slideswaraq_model::theme::builtin_color_schemes().into_iter().enumerate() {
                    let colors = cs.colors;
                    let sample = FacePaint::new(i as u64, move |cx, r| {
                        cx.with_draw(|draw| {
                            for (k, color) in colors.iter().take(10).skip(2).enumerate() {
                                let rect = Rect::from_min_size(r.min + vec2(k as f32 * 12.0, 3.0), vec2(11.0, 14.0));
                                draw.data_fill(&PaintShape::Rect(rect, CornerRadius::ZERO), DataColor::new(theme::to_color32(*color)));
                            }
                        })
                    });
                    // PLAN: plan error: the widget MenuItem::new takes a label; the two-argument signature belongs to cloud-ui.
                    if MenuItem::new(crate::i18n::tc("Theme", &cs.name).to_string()).sample(ThumbAspect::new(48, 10), sample).show(ui).ran {
                        let _ = app.run("design.colors", json!({"name": cs.name}));
                    }
                }
                if MenuItem::new(tl!("Customize Colors…")).show(ui).ran {
                    let _ = app.run("design.colors", json!({}));
                }
            });
            let button = Button::new(tl!("Fonts")).icon(Icon::Fonts.id()).arrangement(Arrangement::Stacked).popup(PopupKind::Menu).show(ui);
            Menu::new(tl!("Fonts")).opened_by(&button.response, Trigger::Click).show(ui, |ui, _| {
                for fs in slideswaraq_model::theme::builtin_font_schemes() {
                    if MenuItem::new(crate::i18n::tc("Theme", &fs.name).to_string()).detail(format!("{} / {}", fs.major.latin, fs.minor.latin)).show(ui).ran {
                        let _ = app.run("design.fonts", json!({"name": fs.name}));
                    }
                }
                if MenuItem::new(tl!("Customize Fonts…")).show(ui).ran {
                    let _ = app.run("design.fonts", json!({}));
                }
            });
            let button = Button::new(tl!("Effects")).icon(Icon::ShapeEffects.id()).arrangement(Arrangement::Stacked).popup(PopupKind::Menu).show(ui);
            Menu::new(tl!("Effects")).opened_by(&button.response, Trigger::Click).show(ui, |ui, _| {
                for fs in slideswaraq_model::theme::builtin_format_schemes() {
                    if MenuItem::new(crate::i18n::tc("Theme", &fs.name).to_string()).show(ui).ran {
                        let _ = app.run("design.effects", json!({"name": fs.name}));
                    }
                }
            });
            let button = Button::new(tl!("Background\nStyles"))
                .icon(Icon::BackgroundStyles.id())
                .arrangement(Arrangement::Stacked)
                .popup(PopupKind::Menu)
                .show(ui);
            Menu::new(crate::i18n::t_flat("Background Styles")).opened_by(&button.response, Trigger::Click).show(ui, |ui, cx| {
                let scheme = app.color_scheme();
                let slots = [
                    slideswaraq_color::SchemeSlot::Lt1,
                    slideswaraq_color::SchemeSlot::Lt2,
                    slideswaraq_color::SchemeSlot::Dk2,
                    slideswaraq_color::SchemeSlot::Dk1,
                ];
                let grid = TileGrid::new(crate::i18n::t_flat("Background Styles"))
                    .natural_height(true)
                    .card_columns(4)
                    .thumb_size(ThumbSize::Large)
                    .aspect(12.0 / 7.0)
                    .picture_edge(PictureEdge::Framed)
                    .caption(CaptionPlace::None);
                if let Some(index) = grid_pick(ui, grid, 12, None, |i| {
                    let base = theme::to_color32(scheme.get(slots[i % 4]));
                    let shade = match i / 4 {
                        0 => base,
                        1 => base.lerp_to_gamma(Color32::GRAY, 0.15),
                        _ => base.lerp_to_gamma(Color32::BLACK, 0.12),
                    };
                    let style = crate::i18n::fmt(tl!("Style {n}"), &[("n", (i + 1).to_string().as_str())]);
                    Tile::new(style.clone()).tooltip(style).thumb(ThumbAspect::new(12, 7), move |cx, r| {
                        cx.with_draw(|draw| draw.data_fill(&PaintShape::Rect(r, CornerRadius::same(2)), DataColor::new(shade)));
                    })
                }) {
                    let _ = app.run("design.background", json!({"style": index + 1, "all": true}));
                    cx.request_close();
                }
                if MenuItem::new(tl!("Reset Slide Background")).show(ui).ran {
                    let _ = app.run("design.background", json!({"reset": true}));
                }
            });
        });
    });
    row.group(RibbonGroup::new("slide-size", tl!("Slide Size"), Icon::SlideSize.id().into()), |ui| {
        ui.horizontal(|ui| {
            let button = Button::new(tl!("Slide\nSize")).icon(Icon::SlideSize.id()).arrangement(Arrangement::Stacked).popup(PopupKind::Menu).show(ui);
            Menu::new(tl!("Slide Size")).opened_by(&button.response, Trigger::Click).show(ui, |ui, _| {
                for (label, preset) in [("Standard (4:3)", "standard"), ("Widescreen (16:9)", "widescreen")] {
                    if MenuItem::new(tl!(label)).show(ui).ran {
                        let _ = app.run("design.slideSize", json!({"preset": preset}));
                    }
                }
                if MenuItem::new(tl!("Page Setup…")).show(ui).ran {
                    app.open_dialog("slideSize", json!({}));
                }
            });
            Button::command(CommandRef::with_params("view.pane", json!({"pane": "background"})))
                .label(tl!("Format\nBackground"))
                .icon(Icon::FormatBackground.id())
                .arrangement(Arrangement::Stacked)
                .show(ui);
        });
    });
    row.group(RibbonGroup::new("designer", tl!("Design Ideas"), Icon::DesignIdeas.id().into()), |ui| {
        Button::command(CommandRef::with_params("view.pane", json!({"pane": "designer"})))
            .label(tl!("Design\nIdeas"))
            .icon(Icon::DesignIdeas.id())
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
}

/// Paints the document colours of a theme, with the interface's border role.
pub fn paint_theme_tile(cx: &ContentPainterCx<'_>, r: Rect, th: &slideswaraq_model::Theme) {
    let bg = DataColor::new(theme::to_color32(th.colors.get(slideswaraq_color::SchemeSlot::Lt1)));
    let fg = DataColor::new(theme::to_color32(th.colors.get(slideswaraq_color::SchemeSlot::Dk1)));
    cx.with_draw(|draw| {
        let outline = PaintShape::Rect(r, CornerRadius::same(2));
        draw.data_fill(&outline, bg);
        // PowerPoint's card: an "Aa" sample centred above the colour bars. The size fits the card's width as well as its
        // height, so the sample never wraps its "a" onto a second line over the bars, and its box is centred, so it
        // stands the same in right-to-left.
        let room = Rect::from_min_max(r.min + vec2(4.0, 3.0), pos2(r.max.x - 4.0, r.max.y - 14.0));
        let mut size = (room.height() * 0.6).min(28.0);
        let mut measured = cx.layout(&DocText::new(&[DocRun::new("Aa", FontRef::proportional(), size, fg)])).size();
        if measured.x > room.width() {
            size *= room.width() / measured.x;
            measured = cx.layout(&DocText::new(&[DocRun::new("Aa", FontRef::proportional(), size, fg)])).size();
        }
        let runs = [DocRun::new("Aa", FontRef::proportional(), size, fg)];
        let at = pos2(room.center().x - measured.x / 2.0 - 1.0, room.center().y - measured.y / 2.0);
        draw.doc(Rect::from_min_size(at, vec2(measured.x + 2.0, measured.y)), &DocText::new(&runs));
        let width = (r.width() - 16.0) / 6.0;
        for (k, color) in th.colors.colors.iter().skip(4).take(6).enumerate() {
            let bar = Rect::from_min_size(pos2(r.min.x + 8.0 + k as f32 * width, r.max.y - 11.0), vec2(width - 1.5, 5.0));
            draw.data_fill(&PaintShape::Rect(bar, CornerRadius::ZERO), DataColor::new(theme::to_color32(*color)));
        }
        draw.stroke(&outline, waraq::ui::primitives::StrokeWidth::Thin, draw.role(|c| c.line.border));
    });
}

/// A list library as PowerPoint's Bullets and Numbering menus show it: a 3-column grid of tiles, each a white page with
/// three list lines under its marks (`None` draws the word), and returns the tile picked in this pass.
pub(super) fn list_library(ui: &mut Ui, label: &str, tiles: &[(String, Option<[String; 3]>)]) -> Option<usize> {
    let rtl = crate::i18n::current().rtl();
    grid_pick(ui, TileGrid::new(label.to_string()).card_columns(3).natural_height(true).caption(CaptionPlace::None), tiles.len(), None, |i| {
        let (name, marks) = &tiles[i];
        let marks = marks.clone();
        let none = name.clone();
        Tile::new(name.clone()).thumb(ThumbAspect::new(1, 1), move |cx, r| paint_list_tile(cx, r, marks.as_ref(), &none, rtl))
    })
}

/// One list library tile: three marks with a grey text line beside each, mirrored in right-to-left; without marks, the
/// word for none in the middle.
fn paint_list_tile(cx: &ContentPainterCx<'_>, r: Rect, marks: Option<&[String; 3]>, none: &str, rtl: bool) {
    let ink = DataColor::new(egui::Color32::from_rgb(0x24, 0x24, 0x24));
    let line = DataColor::new(egui::Color32::from_rgb(0xB8, 0xB8, 0xB8));
    cx.with_draw(|draw| {
        let page = PaintShape::Rect(r, CornerRadius::same(2));
        draw.data_fill(&page, DataColor::new(egui::Color32::WHITE));
        let size = (r.height() * 0.16).clamp(8.0, 14.0);
        match marks {
            None => {
                // The word's own box, centred in the tile: in right-to-left a box running to the tile's edge put the
                // word against that edge.
                let runs = [DocRun::new(none, FontRef::proportional(), size, ink)];
                let m = cx.layout(&DocText::new(&runs)).size();
                let at = Rect::from_min_size(pos2(r.center().x - m.x / 2.0 - 1.0, r.center().y - m.y / 2.0), vec2(m.x + 2.0, m.y));
                draw.doc(at, &DocText::new(&runs));
            }
            Some(marks) => {
                let mark_w = r.width() * 0.3;
                for (k, mark) in marks.iter().enumerate() {
                    let y = r.min.y + r.height() * (0.18 + 0.27 * k as f32);
                    // The mark sits centred in its own column, inside the tile's margin on either side.
                    let (column, bar) = if rtl {
                        let x = r.max.x - 6.0 - mark_w;
                        (x..r.max.x - 6.0, Rect::from_min_max(pos2(r.min.x + 6.0, y + size * 0.45), pos2(x - 2.0, y + size * 0.45 + 2.0)))
                    } else {
                        (r.min.x + 6.0..r.min.x + 6.0 + mark_w, Rect::from_min_max(pos2(r.min.x + 8.0 + mark_w, y + size * 0.45), pos2(r.max.x - 6.0, y + size * 0.45 + 2.0)))
                    };
                    let runs = [DocRun::new(mark.as_str(), FontRef::proportional(), size, ink)];
                    let m = cx.layout(&DocText::new(&runs)).size();
                    let mid = (column.start + column.end) / 2.0;
                    draw.doc(Rect::from_min_size(pos2(mid - m.x / 2.0 - 1.0, y - size * 0.15), vec2(m.x + 2.0, m.y)), &DocText::new(&runs));
                    draw.data_fill(&PaintShape::Rect(bar, CornerRadius::ZERO), line);
                }
            }
        }
        draw.stroke(&page, waraq::ui::primitives::StrokeWidth::Thin, draw.role(|c| c.line.border));
    });
}

/// Shows a single-choice grid and returns only the choice made by this pass's input.
pub(super) fn grid_pick<'a>(
    ui: &mut Ui,
    grid: TileGrid<'a, usize>,
    count: usize,
    current: Option<usize>,
    mut tile: impl FnMut(usize) -> Tile<'a>,
) -> Option<usize> {
    let keys: Vec<_> = (0..count).collect();
    let source = keyed(&keys, |i| *i);
    let selection = Selection::new(current.into_iter().collect(), current, current);
    let output = grid
        .select(SelectMode::Single)
        .allow_empty(false)
        .slow_click_rename(false)
        .selection(Bind::given(selection))
        .sizing(Sizing::Content)
        .show_items(ui, &source, &mut |key, _| tile(*key));
    let mut picked = None;
    for event in output.response.events {
        match event {
            CollectionEvent::Activate(key) => picked = Some(key),
            CollectionEvent::Selection { change, .. } => match change {
                SelectionChange::Set(keys) => picked = keys.last().copied(),
                SelectionChange::Toggle(key) => picked = (current != Some(key)).then_some(key),
                SelectionChange::Clear => picked = None,
                _ => {}
            },
            _ => {}
        }
    }
    picked
}

/// Builds consecutive tile groups with header keys outside the tiles' index range.
pub(super) fn tile_groups(sections: &[(&str, usize)]) -> Vec<TileGroup<usize>> {
    let tile_count: usize = sections.iter().map(|(_, count)| count).sum();
    let mut start = 0;
    sections
        .iter()
        .enumerate()
        .map(|(i, (label, count))| {
            let group = TileGroup::new(tile_count + i, start, *count, *label);
            start += count;
            group
        })
        .collect()
}
