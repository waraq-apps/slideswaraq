use super::arrange::{arrange_group, size_group};
use super::galleries::{apply_line_answer, line_menu, shapes_gallery};
use crate::{SlideApp, icons::Icon};
use waraq::behavior::{Selection, SelectionChange, keyed};
use waraq::menu::ribbon::{Gallery, GalleryFace, GalleryItem, GalleryMore, RibbonGroup, RibbonRow};
use waraq::ui::buttons::{Arrangement, Button, SplitButton, SplitMenu};
use waraq::ui::choice::{Checkbox, Radio, RadioGroup};
use waraq::ui::contract::{
    Bind, BodyCx, CollectionEvent, Props as _, Remember as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Trigger,
};
use waraq::ui::controls::disclosure::DisclosureGlyph;
use waraq::ui::display::{Divider, Text};
use waraq::ui::layout_components::Stack;
use waraq::ui::list::{ThumbAspect, ThumbSize};
use waraq::ui::menu::{Menu, MenuItem};
use waraq::ui::popover::Popover;
use waraq::ui::primitives::{ContentPainterCx, DataWidth, IconMark, PaintShape, StrokePlace};
use waraq::ui::runtime::access::PopupKind;
use waraq::ui::runtime::commands::{CommandRef, resolve};
use waraq::ui::style::{DataColor, TypeRole};
use waraq::ui::tile_grid::{CaptionPlace, ColumnRule, Tile, TileGrid};
use egui::{Color32, CornerRadius, Rect, Ui, pos2, vec2};
use serde_json::{Value, json};

/// Opens the picture adjustment, style, border, crop and size groups.
pub(crate) fn picture_format(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("picture.adjust", tl!("Adjust"), Icon::Corrections.id().into()), |ui| {
        let opener = Button::new(tl!("Remove\nBackground"))
            .enabled(resolve(ui.ctx(), "picture.removeBackground").enabled)
            .icon(Icon::RemoveBackground.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tl!("Remove Background")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            for (label, tolerance) in [("Remove Background", 20.0), ("Remove More (looser)", 35.0), ("Remove Less (tighter)", 10.0)] {
                if MenuItem::command(CommandRef::with_params("picture.removeBackground", json!({"tolerance": tolerance})))
                    .label(tl!(label))
                    .show(ui)
                    .ran
                {
                    cx.request_close();
                }
            }
        });
        let opener = Button::new(tl!("Corrections"))
            .icon(Icon::Corrections.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tl!("Corrections")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            // PowerPoint's Brightness/Contrast gallery: the picture itself at each pair, brightness across, contrast down.
            MenuItem::heading(tl!("Brightness/Contrast")).show(ui);
            let src = picture_source(ui, app);
            let steps = [-0.4, -0.2, 0.0, 0.2, 0.4];
            let choices: Vec<(String, String)> = steps
                .iter()
                .flat_map(|c| steps.iter().map(move |b| (*b, *c)))
                .map(|(b, c)| {
                    let label = format!("{} {:+}%, {} {:+}%", tl!("Brightness"), (b * 100.0) as i32, tl!("Contrast"), (c * 100.0) as i32);
                    (format!("{b}:{c}"), label)
                })
                .collect();
            let pair = |id: &str| {
                let mut it = id.split(':').map(|v| v.parse::<f64>().unwrap_or(0.0));
                (it.next().unwrap_or(0.0), it.next().unwrap_or(0.0))
            };
            if let Some(id) = picture_grid(ui, TileGrid::new(tl!("Brightness/Contrast")).card_columns(5), &choices, src.as_ref(), |id| {
                let (b, c) = pair(id);
                Look { adjust: slideswaraq_model::style::PictureAdjust { brightness: b, contrast: c, ..Default::default() }, ..Look::default() }
            }) {
                let (b, c) = pair(&id);
                let _ = app.run("picture.adjust", json!({"brightness": b, "contrast": c}));
                cx.request_close();
            }
        });
        let opener = Button::new(tl!("Color"))
            .icon(Icon::ColorAdjust.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tl!("Color")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            // PowerPoint's Color Saturation row and Recolor grid: the picture itself as each choice would make it.
            let src = picture_source(ui, app);
            MenuItem::heading(tl!("Color Saturation")).show(ui);
            let choices: Vec<(String, String)> = [0.0, 0.33, 0.66, 1.0, 1.5, 2.0, 3.0]
                .iter()
                .map(|v| (format!("{v}"), format!("{}: {}%", tl!("Saturation"), (v * 100.0) as i32)))
                .collect();
            if let Some(id) = picture_grid(ui, TileGrid::new(tl!("Color Saturation")).card_columns(7), &choices, src.as_ref(), |id| Look {
                adjust: slideswaraq_model::style::PictureAdjust { saturation: id.parse().ok(), ..Default::default() },
                ..Look::default()
            }) {
                let _ = app.run("picture.adjust", json!({"saturation": id.parse::<f64>().unwrap_or(1.0)}));
                cx.request_close();
            }
            Divider::horizontal().show(ui);
            MenuItem::heading(tl!("Recolor")).show(ui);
            let sc = app.color_scheme();
            let presets = slideswaraq_engine::cmd::recolor::presets();
            let picked = if src.is_some() {
                picture_grid(ui, TileGrid::new(tl!("Recolor")).card_columns(7), &presets, src.as_ref(), |id| {
                    let mut adjust = slideswaraq_model::style::PictureAdjust::default();
                    slideswaraq_engine::cmd::recolor::apply(&mut adjust, id);
                    Look { adjust, ..Look::default() }
                })
            } else {
                style_grid(
                    ui,
                    TileGrid::new(tl!("Recolor")).natural_height(true).card_columns(7).thumb_size(ThumbSize::Large).aspect(40.0 / 30.0),
                    &presets,
                    None,
                    ThumbAspect::new(40, 30),
                    |cx, rect, id| paint_recolor(cx, rect, id, &sc),
                )
            };
            if let Some(preset) = picked {
                let _ = app.run("picture.recolor", json!({"preset": preset}));
                cx.request_close();
            }
            Divider::horizontal().show(ui);
            if MenuItem::new(tl!("Set Transparent Color")).tooltip(tl!("Click a colour in the picture to make it transparent")).show(ui).ran {
                crate::eyedropper::arm(app, crate::eyedropper::Target::TransparentColor);
                cx.request_close();
            }
        });
        let opener = Button::new(tl!("Artistic\nEffects"))
            .enabled(resolve(ui.ctx(), "picture.artisticEffect").enabled)
            .icon(Icon::ArtisticEffects.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tl!("Artistic Effects")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            // PowerPoint's gallery: the picture itself with each effect.
            let src = picture_source(ui, app);
            let choices: Vec<(String, String)> = std::iter::once(("none", "None"))
                .chain(slideswaraq_engine::cmd::artistic::EFFECTS.iter().copied())
                .map(|(effect, label)| (effect.to_string(), tl!(label).to_string()))
                .collect();
            if let Some(effect) = picture_grid(ui, TileGrid::new(tl!("Artistic Effects")).card_columns(4), &choices, src.as_ref(), |id| Look {
                effect: slideswaraq_engine::cmd::artistic::EFFECTS.iter().find(|(e, _)| *e == id).map(|(e, _)| *e),
                ..Look::default()
            }) {
                let _ = app.run("picture.artisticEffect", json!({"effect": effect}));
                cx.request_close();
            }
        });
        let opener = Button::new(tl!("Transparency"))
            .icon(Icon::Transparency.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tl!("Transparency")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            // PowerPoint's gallery: the picture itself at each transparency, over a checker board.
            let src = picture_source(ui, app);
            let choices: Vec<(String, String)> = [0.0, 0.15, 0.3, 0.5, 0.65, 0.8, 0.95]
                .iter()
                .map(|v| (format!("{v}"), format!("{}: {}%", tl!("Transparency"), (v * 100.0) as i32)))
                .collect();
            if let Some(id) = picture_grid(ui, TileGrid::new(tl!("Transparency")).card_columns(4), &choices, src.as_ref(), |id| Look {
                transparency: id.parse().unwrap_or(0.0),
                ..Look::default()
            }) {
                let _ = app.run("picture.adjust", json!({"transparency": id.parse::<f64>().unwrap_or(0.0)}));
                cx.request_close();
            }
        });
        Stack::new().show(ui, |ui, _| {
            Button::command("app.changePictureDialog").icon(Icon::ChangePicture.id()).label(tl!("Change Picture")).show(ui);
            Button::command("picture.reset").icon(Icon::ResetPicture.id()).label(tl!("Reset Picture")).show(ui);
            let opener = Button::new(tl!("Compress Pictures"))
                .enabled(resolve(ui.ctx(), "picture.compress").enabled)
                .icon(Icon::CompressPictures.id())
                .popup(PopupKind::Dialog)
                .show(ui);
            Popover::new(tl!("Compression options"), Bind::kept())
                .overlay(|overlay| overlay.opened_by(&opener.response, Trigger::Click))
                .show(ui, |ui, cx| compress_options(app, ui, cx));
        });
    });
    row.group(RibbonGroup::new("picture.styles", tl!("Picture Styles"), Icon::QuickStyles.id().into()), |ui| {
        use slideswaraq_engine::cmd::picture_style::{STYLES, look};
        let styles: Vec<_> = STYLES.iter().map(|(id, label)| ((*id).to_owned(), (*label).to_owned())).collect();
        let paints: Vec<_> = styles.iter().map(|(id, _)| move |cx: &ContentPainterCx<'_>, rect| paint_picture_style(cx, rect, look(id))).collect();
        let items: Vec<_> = styles
            .iter()
            .zip(&paints)
            .map(|((id, label), paint)| GalleryItem { key: id.clone(), label: label.clone().into(), face: GalleryFace::Paint(paint) })
            .collect();
        let mut more_pick = None;
        let mut body = |ui: &mut Ui, cx: &mut BodyCx<'_>| {
            let grid = TileGrid::new(tl!("Picture Styles")).card_columns(6).column_rule(ColumnRule::Exactly(6)).thumb_size(ThumbSize::Large);
            if let Some(style) = style_grid(ui, grid, &styles, None, ThumbAspect::new(56, 44), |cx, rect, id| paint_picture_style(cx, rect, look(id)))
            {
                more_pick = Some(style);
                cx.request_close();
            }
        };
        let current: Option<String> = None;
        let out = Gallery::<String>::new(tl!("Picture Styles"), &items, current.as_ref())
            .tiles(6, 2)
            .aspect(ThumbAspect::new(56, 44))
            .more(GalleryMore::Body(&mut body))
            .show(ui);
        if let Some(style) = out.picked.or(more_pick) {
            let _ = app.run("picture.style", json!({"style": style}));
        }
    });
    let border_key = "ribbon.pictureFormat.pictureBorder";
    // Answers outlive the menu body. Taking them outside group measurement consumes each once across repeated passes.
    apply_line_answer(app, border_key);
    row.group(RibbonGroup::new("picture.border", tl!("Picture Border"), Icon::QuickStyles.id().into()), |ui| {
        SplitButton::<()>::command(
            CommandRef::with_params("shape.line", json!({"color": "#000000", "width": 1.0})),
            SplitMenu::Body(Box::new(|ui, cx| line_menu(app, ui, cx, border_key))),
        )
        .label(tl!("Picture Border"))
        .arrangement(Arrangement::Stacked)
        .icon(Icon::QuickStyles.id().with_mark(IconMark::weighted_bar(DataColor::from(Color32::BLACK), 3.5)))
        .show(ui);
        Button::command(CommandRef::with_params("picture.style", json!({"style": "none"})))
            .label(tl!("Reset Style"))
            .tooltip(tl!("Remove the picture style"))
            .show(ui);
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "altText"})))
            .icon(Icon::AltText.id())
            .label(tl!("Alt\nText"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
    arrange_group(app, row);
    row.group(RibbonGroup::new("picture.crop", tl!("Crop"), Icon::Crop.id().into()), |ui| {
        let opener = Button::new(tl!("Crop"))
            .icon(Icon::Crop.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tl!("Crop")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            MenuItem::heading(tl!("Crop to Shape")).show(ui);
            if let Some(preset) = shapes_gallery(ui, cx) {
                let _ = app.run("shape.change", json!({"preset": preset}));
                cx.request_close();
            }
            Divider::horizontal().show(ui);
            for (label, value) in [("Crop 10% each side", 0.1), ("Crop 20% each side", 0.2), ("Reset Crop", 0.0)] {
                if MenuItem::command(CommandRef::with_params("picture.crop", json!({"left": value, "top": value, "right": value, "bottom": value})))
                    .label(tl!(label))
                    .show(ui)
                    .ran
                {
                    cx.request_close();
                }
            }
        });
    });
    size_group(app, row);
}

/// The selected picture's preview source, decoded once per picture and kept while the app runs.
fn picture_source(ui: &Ui, app: &SlideApp) -> Option<std::sync::Arc<slideswaraq_engine::cmd::artistic::PreviewSource>> {
    let key = slideswaraq_engine::cmd::artistic::preview_key(&app.session)?;
    let id = egui::Id::new(("picture-preview-source", key));
    if let Some(src) = ui.ctx().data(|d| d.get_temp::<std::sync::Arc<slideswaraq_engine::cmd::artistic::PreviewSource>>(id)) {
        return Some(src);
    }
    let src = std::sync::Arc::new(slideswaraq_engine::cmd::artistic::preview_source(&app.session, 120)?);
    ui.ctx().data_mut(|d| d.insert_temp(id, src.clone()));
    Some(src)
}

/// How one choice of a Picture Format menu changes the picture.
#[derive(Clone, Default)]
struct Look {
    adjust: slideswaraq_model::style::PictureAdjust,
    effect: Option<&'static str>,
    transparency: f32,
}

/// A gallery of `choices`, each tile the selected picture as that choice would show it (a plain tile when the
/// picture can't be read).
fn picture_grid(
    ui: &mut Ui,
    grid: TileGrid<'_, String>,
    choices: &[(String, String)],
    src: Option<&std::sync::Arc<slideswaraq_engine::cmd::artistic::PreviewSource>>,
    look_of: impl Fn(&str) -> Look,
) -> Option<String> {
    let ratio = src.map_or(4.0 / 3.0, |s| s.ratio().clamp(0.75, 1.8));
    let grid = grid.natural_height(true).thumb_size(ThumbSize::Large).aspect(ratio);
    style_grid(ui, grid, choices, None, ThumbAspect::from_ratio(ratio), |cx, rect, id| paint_preview(cx, rect, src, id, &look_of(id)))
}

/// The picture in `r` as `look` makes it, kept as a texture per picture and choice.
fn paint_preview(cx: &ContentPainterCx<'_>, r: Rect, src: Option<&std::sync::Arc<slideswaraq_engine::cmd::artistic::PreviewSource>>, choice: &str, look: &Look) {
    let r = r.shrink(2.0);
    cx.with_draw(|d| {
        let Some(src) = src else {
            d.data_fill(&PaintShape::Rect(r, CornerRadius::ZERO), DataColor::new(Color32::from_gray(0xD6)));
            return;
        };
        let ratio = src.ratio();
        let (w, h) = if r.width() / r.height().max(1.0) > ratio { (r.height() * ratio, r.height()) } else { (r.width(), r.width() / ratio) };
        let at = Rect::from_center_size(r.center(), vec2(w, h));
        if look.transparency > 0.0 {
            // A checker board under a see-through picture, as PowerPoint draws it.
            let step = 6.0;
            let (cols, rows) = ((w / step).ceil() as i32, (h / step).ceil() as i32);
            for j in 0..rows {
                for i in 0..cols {
                    let cell = Rect::from_min_size(pos2(at.min.x + i as f32 * step, at.min.y + j as f32 * step), vec2(step, step)).intersect(at);
                    let grey = if (i + j) % 2 == 0 { 0xFF } else { 0xD9 };
                    d.data_fill(&PaintShape::Rect(cell, CornerRadius::ZERO), DataColor::new(Color32::from_gray(grey)));
                }
            }
        }
        let tex = d.cached_texture(("picture-preview", src.key.clone(), choice.to_string()), || {
            let img = slideswaraq_engine::cmd::artistic::preview(src, &look.adjust, look.effect, look.transparency);
            egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.pixels)
        });
        d.texture(at, tex, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
    });
}


/// Shows a style grid keyed by command IDs and reports only this pass's pick.
pub(super) fn style_grid(
    ui: &mut Ui,
    grid: TileGrid<'_, String>,
    styles: &[(String, String)],
    current: Option<&String>,
    aspect: ThumbAspect,
    paint: impl Fn(&ContentPainterCx<'_>, Rect, &str),
) -> Option<String> {
    let source = keyed(styles, |(id, _)| id.clone());
    let selection = Selection::new(current.cloned().into_iter().collect(), current.cloned(), current.cloned());
    let out = grid.select(SelectMode::Single).selection(Bind::given(selection)).caption(CaptionPlace::None).show_items(ui, &source, &mut |id, _| {
        let label = styles.iter().find(|(key, _)| key == id).map(|(_, label)| label.clone()).unwrap_or_default();
        let id = id.clone();
        let paint = &paint;
        Tile::new(crate::i18n::tc("Picture style", &label).to_string()).thumb(aspect, move |cx, rect| paint(cx, rect, &id))
    });
    let mut picked = None;
    for event in out.response.events {
        match event {
            CollectionEvent::Activate(id) => picked = Some(id),
            CollectionEvent::Selection { change: SelectionChange::Set(ids), .. } => picked = ids.last().cloned(),
            CollectionEvent::Selection { change: SelectionChange::Toggle(id), .. } => picked = (current != Some(&id)).then_some(id),
            CollectionEvent::Selection { change: SelectionChange::Clear, .. } => picked = None,
            _ => {}
        }
    }
    picked
}

/// The sky of a Picture Styles tile's sample picture: document content, so it is the same in every theme.
const SKY: Color32 = Color32::from_rgb(0x7F, 0xB2, 0xE5);
/// The hills of the sample picture.
const HILLS: Color32 = Color32::from_rgb(0x3A, 0x7D, 0x44);
/// The shadow a style casts under the sample picture.
const SHADOW: Color32 = Color32::from_black_alpha(60);
/// How far the shadow is offset, as a fraction of the picture's size.
const SHADOW_OFFSET: f32 = 0.06;

/// A Picture Styles gallery tile: a landscape picture in the style's shape and frame.
fn paint_picture_style(cx: &ContentPainterCx<'_>, r: Rect, lk: Option<slideswaraq_engine::cmd::picture_style::Look>) {
    let Some(lk) = lk else { return };
    let r = r.shrink(7.0);
    cx.with_draw(|d| {
        if lk.shadow.is_some() {
            d.data_fill(&PaintShape::Rect(r.translate(r.size() * SHADOW_OFFSET), CornerRadius::same(2)), DataColor::from(SHADOW));
        }
        let sky = SKY;
        let shape = match lk.preset {
            "ellipse" => PaintShape::Polygon(
                (0..48)
                    .map(|i| {
                        let angle = i as f32 * std::f32::consts::TAU / 48.0;
                        r.center() + vec2(angle.cos() * r.width() / 2.0, angle.sin() * r.height() / 2.0)
                    })
                    .collect(),
            ),
            preset => PaintShape::Rect(r, CornerRadius::same(if preset == "rect" { 0 } else { 6 })),
        };
        d.data_fill(&shape, DataColor::from(sky));
        match lk.frame {
            Some((c, w)) => d.stroke_placed(
                &shape,
                StrokePlace::Centre,
                DataWidth::points((w as f32 / 2.5).clamp(1.0, 4.0)),
                DataColor::from(Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)),
            ),
            None => d.stroke_placed(&shape, StrokePlace::Centre, DataWidth::points(0.5), d.role(|c| c.line.border)),
        }
        // Hills let every frame read as a picture rather than a shape swatch.
        let base = r.bottom() - r.height() * 0.15;
        let peak = pos2(r.center().x, r.top() + r.height() * 0.45);
        for points in [vec![pos2(r.left() + r.width() * 0.2, base), peak], vec![peak, pos2(r.right() - r.width() * 0.2, base)]] {
            d.stroke(&PaintShape::Path(points), DataWidth::points(1.5), DataColor::from(HILLS));
        }
        if lk.reflection {
            d.data_fill(
                &PaintShape::Rect(Rect::from_min_max(pos2(r.left(), r.bottom() + 1.0), pos2(r.right(), r.bottom() + 5.0)), CornerRadius::ZERO),
                DataColor::from(sky.gamma_multiply(0.3)),
            );
        }
    });
}

/// A Recolor gallery tile: a dark-to-light ramp as the preset would draw it.
fn paint_recolor(cx: &ContentPainterCx<'_>, r: Rect, id: &str, sc: &slideswaraq_color::ColorScheme) {
    let mut adj = slideswaraq_model::style::PictureAdjust::default();
    slideswaraq_engine::cmd::recolor::apply(&mut adj, id);
    let r = r.shrink(3.0);
    let n = 8;
    cx.with_draw(|d| {
        for k in 0..n {
            let t = k as f64 / (n - 1) as f64;
            // The coloured source makes the original and each mapped ramp distinguishable.
            let src = [t * 255.0, (0.4 + 0.6 * t) * 200.0, (1.0 - t) * 220.0];
            let y = 0.299 * src[0] + 0.587 * src[1] + 0.114 * src[2];
            let mut rgb = if adj.grayscale { [y; 3] } else { src };
            if adj.brightness != 0.0 || adj.contrast != 0.0 {
                rgb = rgb.map(|v| (v - 127.5) * (1.0 + adj.contrast) + 127.5 + adj.brightness * 255.0);
            }
            if let Some((dark, light)) = &adj.duotone {
                let (dark, light) = (dark.resolve(sc, None), light.resolve(sc, None));
                let u = y / 255.0;
                rgb = [
                    dark.r as f64 + (light.r as f64 - dark.r as f64) * u,
                    dark.g as f64 + (light.g as f64 - dark.g as f64) * u,
                    dark.b as f64 + (light.b as f64 - dark.b as f64) * u,
                ];
            }
            if let Some(th) = adj.bilevel {
                rgb = [if y >= th * 255.0 { 255.0 } else { 0.0 }; 3];
            }
            let c = Color32::from_rgb(rgb[0].clamp(0.0, 255.0) as u8, rgb[1].clamp(0.0, 255.0) as u8, rgb[2].clamp(0.0, 255.0) as u8);
            let w = r.width() / n as f32;
            d.data_fill(
                &PaintShape::Rect(Rect::from_min_size(pos2(r.left() + k as f32 * w, r.top()), vec2(w + 0.5, r.height())), CornerRadius::ZERO),
                DataColor::from(c),
            );
        }
        d.stroke_placed(
            &PaintShape::Rect(r, CornerRadius::ZERO),
            StrokePlace::Outside,
            DataWidth::points(0.5),
            DataColor::from(Color32::from_gray(160)),
        );
    });
}

#[derive(Clone)]
struct CompressChoices {
    ppi: u32,
    only_selected: bool,
    delete_cropped: bool,
}

impl Default for CompressChoices {
    fn default() -> Self {
        Self { ppi: 220, only_selected: true, delete_cropped: true }
    }
}

fn compress_options(app: &mut SlideApp, ui: &mut Ui, cx: &mut BodyCx<'_>) {
    let choices = cx.keep::<CompressChoices>();
    Text::new(tl!("Compression options")).role(TypeRole::BodyStrong).show(ui);
    Checkbox::new(Bind::bound(&mut choices.only_selected)).label(tl!("Apply only to this picture")).show(ui);
    Checkbox::new(Bind::bound(&mut choices.delete_cropped)).label(tl!("Delete cropped areas of pictures")).show(ui);
    Divider::horizontal().show(ui);
    Text::new(tl!("Resolution")).role(TypeRole::BodyStrong).show(ui);
    RadioGroup::new(tl!("Resolution"), Bind::bound(&mut choices.ppi)).show(ui, |ui, _| {
        // Typed as the group's value: a radio of another type finds no group and is never selected.
        for (value, label) in [
            (330_u32, "HD (330 ppi): good quality for high-definition displays"),
            (220, "Print (220 ppi): excellent quality on most printers and screens"),
            (150, "Web (150 ppi): good for web pages and projectors"),
            (96, "E-mail (96 ppi): minimise document size for sharing"),
        ] {
            Radio::new(value).label(tl!(label)).show(ui);
        }
    });
    Divider::horizontal().show(ui);
    if Button::new(tl!("Compress")).show(ui).clicked() {
        let params = json!({"ppi": choices.ppi, "deleteCropped": choices.delete_cropped, "all": !choices.only_selected});
        match app.run("picture.compress", params) {
            Ok(result) => {
                let kb = |v: &Value| v.as_u64().unwrap_or(0) / 1024;
                let message = match result["pictures"].as_u64().unwrap_or(0) {
                    0 => "Pictures are already at or below that resolution".to_owned(),
                    count => format!("Compressed {count} picture(s): {} KB → {} KB", kb(&result["before"]), kb(&result["after"])),
                };
                app.set_status(message);
            }
            Err(error) => app.set_status(error),
        }
        cx.request_close();
    }
}
