//! Insert > Infographic: a laid-out design becomes one native, editable group on the slide, and
//! its figures can be changed again later (`infographic.data`).
//!
//! The group is made by `waraq-infographics-pptx`; it keeps its data in the shape tag
//! `waraq.infographic.v1`. A group whose tag is missing or damaged stays an ordinary group.

use serde_json::{Value, json};
use slideswaraq_model::{Presentation, Shape, ShapeId, ShapeKind};
use waraq_infographics::{Infographic, Kind, Options, Theme};
use waraq_infographics_pptx::{current, insert, payload_of, rebuild};

use super::{NO_ID_SPACE, bad, bool_param, rect_param, str_param};
use crate::{Result, Session};

/// The id range the bridge numbers its shapes in before they get the slide's own ids.
const SCRATCH_ID: u32 = 1_000_000;
/// Most bytes of figures accepted from a caller.
const MAX_DATA_BYTES: usize = 4 << 20;

fn kind_param(cmd: &str, p: &Value) -> Result<Kind> {
    let id = str_param(p, "kind").ok_or_else(|| bad(cmd, "`kind` is missing (for example `kpi_cards`)"))?;
    Kind::from_id(id).ok_or_else(|| bad(cmd, format!("unknown infographic `{id}`")))
}

fn theme_param(p: &Value) -> Option<Theme> {
    match str_param(p, "theme") {
        Some("dark") => Some(Theme::Dark),
        Some("light") => Some(Theme::Light),
        _ => None,
    }
}

fn data_param(cmd: &str, kind: Kind, p: &Value) -> Result<Option<Infographic>> {
    let Some(data) = p.get("data") else { return Ok(None) };
    if data.to_string().len() > MAX_DATA_BYTES {
        return Err(bad(cmd, "the figures are too large"));
    }
    Infographic::from_data(kind, data).map(Some).map_err(|e| bad(cmd, format!("the figures do not fit this design: {e}")))
}

/// Gives every shape in `shape` (and the shape itself unless `keep_own`) an id from the slide.
fn renumber(doc: &mut Presentation, shape: &mut Shape, keep_own: bool, cmd: &str) -> Result<()> {
    if !keep_own {
        shape.id = ShapeId(doc.alloc_id().ok_or_else(|| bad(cmd, NO_ID_SPACE))?);
    }
    if let ShapeKind::Group { children, .. } = &mut shape.kind {
        for c in children {
            renumber(doc, c, false, cmd)?;
        }
    }
    Ok(())
}

pub(super) fn infographic(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "insert.infographic";
    let kind = kind_param(CMD, p)?;
    let rtl = bool_param(p, "rtl").unwrap_or(false);
    let info = data_param(CMD, kind, p)?.unwrap_or_else(|| kind.sample(rtl));
    let (slide_w, slide_h) = {
        let size = s.doc()?.doc.slide_size;
        (size.width, size.height)
    };
    let width = p
        .get("width")
        .and_then(Value::as_f64)
        .map(|w| (w as f32).clamp(120.0, 4000.0))
        .unwrap_or_else(|| kind.default_width().min((slide_w * 0.8) as f32));
    let opts = Options {
        width,
        theme: theme_param(p).unwrap_or(Theme::Light),
        rtl,
        background: bool_param(p, "background").unwrap_or(false),
        arabic_digits: bool_param(p, "arabicDigits").unwrap_or(false),
    };
    let at = rect_param(p, "rect").map(|r| (r.x, r.y));
    let name = format!("Infographic: {}", kind.id());
    let id = s.edit(|doc, sel| {
        let (mut group, _) = insert(&info, &opts, at.unwrap_or((0.0, 0.0)), SCRATCH_ID).map_err(|e| bad(CMD, e.to_string()))?;
        if at.is_none()
            && let Some(x) = group.xfrm.as_mut()
        {
            x.x = ((slide_w - x.w) / 2.0).max(0.0);
            x.y = ((slide_h - x.h) / 2.0).max(0.0);
        }
        // The drawing's own coordinates are its parent space: moving the group moves the frame only.
        let mut shape = slideswaraq_pptx::shape_from_waraq(group);
        renumber(doc, &mut shape, false, CMD)?;
        shape.name = name.clone();
        let id = shape.id;
        let list = crate::shapes_mut(doc, sel).ok_or_else(|| bad(CMD, "no slide"))?;
        list.push(shape);
        sel.shapes = vec![id];
        sel.text = None;
        Ok(id)
    })?;
    Ok(json!({"id": id}))
}

fn group_by_id<'a>(doc: &'a Presentation, sel: &crate::Selection, id: ShapeId) -> Option<&'a Shape> {
    crate::cmd::current_shapes(doc, sel).and_then(|v| slideswaraq_model::find_shape(v, id))
}

/// What the group becomes under the command's keys: another design, new figures, another theme or language.
fn changed(p: &Value, info: Infographic, opts: Options) -> Result<(Infographic, Options)> {
    const CMD: &str = "infographic.data";
    let mut opts = opts;
    if let Some(t) = theme_param(p) {
        opts.theme = t;
    }
    if let Some(r) = bool_param(p, "rtl") {
        opts.rtl = r;
    }
    let info = if let Some(k) = str_param(p, "kind") {
        let kind = Kind::from_id(k).ok_or_else(|| bad(CMD, format!("unknown infographic `{k}`")))?;
        data_param(CMD, kind, p)?.unwrap_or_else(|| kind.sample(opts.rtl))
    } else if p.get("data").is_some() {
        data_param(CMD, info.kind(), p)?.ok_or_else(|| bad(CMD, "no data"))?
    } else {
        info
    };
    Ok((info, opts))
}

/// `infographic.data`: change the figures (`data`), the design (`kind`), the theme or the
/// language of an infographic made here; with none of them, lay it out again (after a resize).
pub(super) fn infographic_data(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "infographic.data";
    let ids = crate::cmd::targets(s, p)?;
    let [id] = ids[..] else { return Err(bad(CMD, "select one infographic")) };
    s.edit(|doc, sel| {
        let before = group_by_id(doc, sel, id).ok_or_else(|| bad(CMD, "no such shape"))?;
        let old_corner = before.xfrm.map(|x| (x.x, x.y));
        let mut group = slideswaraq_pptx::shape_to_waraq(before);
        let Some((info, opts)) = current(&group) else {
            return Err(bad(CMD, "this group is not an infographic made here (its data is missing or damaged)"));
        };
        let (info, opts) = changed(p, info, opts)?;
        rebuild(&mut group, &info, &opts, SCRATCH_ID).map_err(|e| bad(CMD, e.to_string()))?;
        let mut shape = slideswaraq_pptx::shape_from_waraq(group);
        shape.id = id;
        // New figures change the drawing's bounds; the object itself stays where the person put it.
        if let (Some((x, y)), Some(frame)) = (old_corner, shape.xfrm.as_mut()) {
            frame.x = x;
            frame.y = y;
        }
        renumber(doc, &mut shape, true, CMD)?;
        let list = crate::shapes_mut(doc, sel).ok_or_else(|| bad(CMD, "no slide"))?;
        let slot = slideswaraq_model::find_shape_mut(list, id).ok_or_else(|| bad(CMD, "no such shape"))?;
        *slot = shape;
        Ok(())
    })?;
    Ok(json!({"id": id}))
}

/// `enabled` of `infographic.data`: the selection is one infographic made here.
pub(crate) fn has_infographic(s: &Session) -> std::result::Result<(), String> {
    super::has_selection(s)?;
    let d = s.active().ok_or_else(|| "no document".to_string())?;
    let shapes = crate::cmd::current_shapes(&d.doc, &d.selection).ok_or_else(|| "no slide".to_string())?;
    match d.selection.shapes[..] {
        [id] => match slideswaraq_model::find_shape(shapes, id) {
            Some(sh) if payload_of(&slideswaraq_pptx::shape_to_waraq(sh)).is_some() => Ok(()),
            _ => Err("this is not an infographic made here, or its data is damaged".into()),
        },
        _ => Err("select one infographic".into()),
    }
}
