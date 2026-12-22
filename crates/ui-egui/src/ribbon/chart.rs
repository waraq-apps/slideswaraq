use super::arrange::arrange_group;
use super::insert::chart_gallery;
use super::{Icon, SlideApp, json};
use waraq::menu::ribbon::{RibbonGroup, RibbonRow};
use waraq::ui::buttons::{Arrangement, Button};
use waraq::ui::contract::{Props as _, Show as _, ShowContainer as _, Trigger};
use waraq::ui::controls::disclosure::DisclosureGlyph;
use waraq::ui::menu::Menu;
use waraq::ui::runtime::access::PopupKind;
use waraq::ui::runtime::commands::{self, CommandRef, FireSource};

/// Opens the chart's editing and arrangement groups.
pub(crate) fn chart_design(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("chart.design", tl!("Chart"), Icon::ChangeChartType.id().into()), |ui| {
        let opener = Button::new(tl!("Change Chart Type"))
            .icon(Icon::ChangeChartType.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tl!("Change Chart Type")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            let id = app.session.active().and_then(|d| d.selection.shapes.first().copied());
            let current = id.and_then(|id| {
                let doc = app.session.active()?;
                match &doc.doc.slides[doc.selection.slide].shape(id)?.kind {
                    slideswaraq_model::ShapeKind::Chart(chart) => Some(chart.kind),
                    _ => None,
                }
            });
            if let Some(kind) = chart_gallery(ui, cx, "chart.type", current) {
                let mut params = json!({"type": format!("{kind:?}")});
                if let Some(id) = id {
                    params["id"] = json!(id.0);
                }
                let _ = commands::fire(ui.ctx(), CommandRef::with_params("chart.type", params), FireSource::Menu);
            }
        });
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "chartData"})))
            .icon(Icon::EditData.id())
            .label(tl!("Edit Data"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
    arrange_group(app, row);
}
