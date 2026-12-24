use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use slideswaraq_model::text::TextBody;
use slideswaraq_model::{Presentation, SlideId, defaults};
use waraq::behavior::{Selection, SelectionChange, keyed};
use waraq::ui::buttons::{Button, ControlPlace, Link};
use waraq::ui::contract::{
    ActivateOn, Bind, BodyCx, CollectionEvent, LeastWidth, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
    clicked,
};
use waraq::ui::display::{Divider, Picture, PictureSize, Shade, Text};
use waraq::ui::layout_components::{Row, Stack};
use waraq::ui::list::{List, ListRow, ThumbAspect, ThumbSize};
use waraq::ui::runtime::env::with_env;

use waraq::ui::sections::{HeaderStrength, Section};
use waraq::ui::style::TypeRole;
use waraq::ui::text::TextField;
use waraq::ui::tabs::{Tab, TabKind, TabStrip};
use waraq::ui::tile_grid::{CaptionPlace, CaptionType, GridZoom, Tile, TileGrid};

use super::recent;
use super::{Backstage, Icon, Outcome, Page, SlideApp, Ui, Value, json};
use crate::thumb_source::{self, DeckThumbs, ThumbKey};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum NewChoice {
    Blank,
    Theme(String),
    Sample,
    Template(String),
}

struct NewTile {
    key: NewChoice,
    label: String,
    detail: String,
    /// A presentation whose first slide is the tile's picture; the blank one has a plain page.
    deck: Option<Arc<Presentation>>,
}

impl NewTile {
    fn blank() -> Self {
        Self { key: NewChoice::Blank, label: tl!("Blank Presentation").into(), detail: String::new(), deck: None }
    }
}

/// The presentations the tiles picture, built once each. Their first slide takes an id far above any
/// open deck's, so the shared thumbnail cache never mixes one picture with another.
fn picture_deck(key: String, build: impl FnOnce() -> Option<Presentation>) -> Option<Arc<Presentation>> {
    static DECKS: LazyLock<Mutex<HashMap<String, Arc<Presentation>>>> = LazyLock::new(Mutex::default);
    let mut decks = DECKS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(deck) = decks.get(&key) {
        return Some(deck.clone());
    }
    let mut deck = build()?;
    let id = SlideId(0x7000_0000 + u32::try_from(decks.len()).unwrap_or(0));
    if let Some(slide) = deck.slides.first_mut() {
        Arc::make_mut(slide).id = id;
    }
    let deck = Arc::new(deck);
    decks.insert(key, deck.clone());
    Some(deck)
}

/// A title slide on `theme`, so a theme's picture shows its colours and fonts on a real page.
fn theme_deck(theme: &slideswaraq_model::Theme) -> Option<Arc<Presentation>> {
    let title = tl!("Presentation Title");
    picture_deck(format!("theme:{}:{title}", theme.name), || {
        let mut deck = defaults::blank_presentation(defaults::WIDE, theme.clone(), true);
        let slide = Arc::make_mut(deck.slides.first_mut()?);
        if let Some(shape) = slide.shapes.iter_mut().find(|shape| shape.ph_type().is_some_and(|kind| kind.is_title())) {
            shape.text = Some(TextBody::from_text(title));
        }
        Some(deck)
    })
}

fn theme_tiles(query: &str) -> Vec<NewTile> {
    let query = query.trim().to_lowercase();
    let mut tiles = Vec::new();
    let themes = slideswaraq_model::theme::builtin_themes();
    let hit = |name: &str| query.is_empty() || name.to_lowercase().contains(&query) || crate::i18n::t(name).to_lowercase().contains(&query);
    tiles.extend(themes.iter().filter(|theme| hit(&theme.name)).map(|theme| NewTile {
        key: NewChoice::Theme(theme.name.clone()),
        label: theme.name.clone(),
        detail: String::new(),
        deck: theme_deck(theme),
    }));
    if query.is_empty() || "sample deck northern lights".contains(&query) {
        tiles.push(NewTile {
            key: NewChoice::Sample,
            label: tl!("Sample deck: Northern Lights").into(),
            detail: String::new(),
            deck: themes.iter().find(|theme| theme.name == "SlidesWaraq").and_then(theme_deck),
        });
    }
    tiles
}

/// The starters written in the interface's language: Arabic ones for Arabic, the others otherwise.
fn template_tiles(query: &str, limit: usize) -> Vec<NewTile> {
    let arabic = crate::i18n::current().rtl();
    slideswaraq_engine::templates::matching(query)
        .into_iter()
        .filter(|starter| starter.is_arabic() == arabic)
        .take(limit)
        .map(|starter| NewTile {
            key: NewChoice::Template(starter.name.to_owned()),
            label: starter.name.to_owned(),
            detail: starter.summary.to_owned(),
            deck: picture_deck(format!("template:{}", starter.name), || {
                slideswaraq_engine::templates::build(starter.name, defaults::WIDE).ok()
            }),
        })
        .collect()
}

/// Production's New and Home pages show a theme's picture 160 wide, against the card thumbnail's 128.
const THEME_ZOOM: f64 = 1.0;

/// The blank presentation's picture against the card thumbnail: production's New page shows it 200 wide.
const BLANK_ZOOM: f64 = 1.25;

/// Shows `tiles` as pictures with their names under them in body text, on two lines before a long name is cut; `zoom`
/// scales the card thumbnail.
fn show_tiles(app: &mut SlideApp, ui: &mut Ui, label: &'static str, tiles: &[NewTile], zoom: f64) {
    let thumbs = thumb_source::thumbnails(ui.ctx());
    let pictures: Vec<Option<DeckThumbs>> = tiles.iter().map(|tile| tile.deck.clone().map(|deck| DeckThumbs::new(deck, false).framed())).collect();
    let source = keyed(tiles, |tile: &NewTile| tile.key.clone()).with_text(|tile| Cow::Borrowed(tile.label.as_str()));
    let grid = TileGrid::<NewChoice>::new(tl!(label))
        .select(SelectMode::Single)
        .activate(ActivateOn::Click)
        .caption(CaptionPlace::BelowWrapped)
        .caption_type(CaptionType::Body)
        .zoom(GridZoom::Fixed(zoom))
        .aspect(16.0 / 9.0)
        .sizing(Sizing::FillWidth)
        .natural_height(true);
    let out = grid.show_items(ui, &source, &mut |_, item| {
        let Some(tile) = tiles.get(item.at) else {
            return Tile::new("");
        };
        // A theme is named as the Design tab and the Colours menu name it.
        let name = match &tile.key {
            NewChoice::Theme(_) => crate::i18n::tc("Theme", &tile.label).to_string(),
            _ => crate::i18n::t(&tile.label).to_string(),
        };
        let slide = tile.deck.as_ref().and_then(|deck| deck.slides.first()).map(|slide| slide.id);
        let face = match (slide, pictures.get(item.at).and_then(Option::as_ref)) {
            (Some(slide), Some(picture)) => Tile::new(name.clone())
                .picture(ThumbAspect::new(96, 54), thumb_source::picture(name, ThumbKey::Slide(slide), &thumbs, picture)),
            _ => Tile::new(name).thumb(ThumbAspect::new(16, 9), |cx, rect| {
                // The thumbnail depicts document paper, independently of the interface theme.
                cx.data_shapes([
                    egui::Shape::rect_filled(rect, 0.0, egui::Color32::WHITE),
                    egui::Shape::rect_stroke(rect, 0.0, egui::Stroke::new(1.0, egui::Color32::from_gray(200)), egui::StrokeKind::Inside),
                ]);
            }),
        };
        if matches!(&tile.key, NewChoice::Template(_)) { face.tooltip(crate::i18n::t(&tile.detail).to_string()) } else { face }
    });
    for event in out.response.events {
        if let CollectionEvent::Activate(choice) = event {
            match choice {
                NewChoice::Blank => {
                    let _ = app.run("file.new", json!({}));
                }
                NewChoice::Theme(name) => {
                    let _ = app.run("file.new", json!({"theme": name}));
                }
                NewChoice::Template(name) => {
                    let _ = app.run("file.new", json!({"template": name}));
                }
                NewChoice::Sample => {
                    if let Err(error) = slideswaraq_engine::sample::open_sample(&mut app.session) {
                        app.set_status(error.to_string());
                    }
                }
            }
        }
    }
}

/// File name and folder of a recent path, split as text without reading the file.
pub fn split_path(path: &str) -> (String, String) {
    let p = std::path::Path::new(path);
    let name = p.file_name().and_then(std::ffi::OsStr::to_str).unwrap_or(path).to_string();
    let folder = p.parent().and_then(std::path::Path::to_str).unwrap_or("").to_string();
    (name, folder)
}

fn search(ui: &mut Ui, bs: &mut Backstage) {
    let _ = TextField::search(tl!("Search for a file"), Bind::bound(&mut bs.query)).placeholder(tl!("Search for a file")).show(ui);
}

/// The Recent and Pinned tabs, the search box and the rows of the chosen list.
fn recent_section(app: &mut SlideApp, ui: &mut Ui, bs: &mut Backstage, out: &mut Outcome) {
    // Text tabs, as Office's Recent / Pinned: the shown one is underlined (ghost buttons showed no choice).
    let tabs = [false, true];
    let strip = TabStrip::new(tl!("Recent and pinned files")).id_salt("recent_tabs").kind(TabKind::Text).shown(bs.pinned_tab).show_items(
        ui,
        &keyed(&tabs, |pinned: &bool| *pinned),
        &mut |pinned, _| Tab::new(if *pinned { tl!("Pinned") } else { tl!("Recent") }).id_salt(("recent_tab", *pinned)),
    );
    let picked = strip.picked.or_else(|| {
        strip.response.events.into_iter().find_map(|event| match event {
            CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } => keys.last().copied(),
            _ => None,
        })
    });
    if let Some(pinned) = picked {
        bs.pinned_tab = pinned;
    }
    search(ui, bs);
    let (paths, empty) = if bs.pinned_tab {
        (app.ui.pinned.clone(), tl!("Pin a presentation to keep it here."))
    } else {
        (app.ui.recent.clone(), tl!("Presentations you open show up here. Use Open to browse for one."))
    };
    recent::rows(app, ui, bs, paths, 8, empty);
    if !bs.pinned_tab && app.ui.recent.len() > 8 && clicked(&Link::new(tl!("More presentations")).show(ui)) {
        out.page = Some(Page::Open);
    }
}

/// Home is also the start screen when no presentation is open.
pub(super) fn home(app: &mut SlideApp, ui: &mut Ui, _cx: &mut BodyCx<'_>, bs: &mut Backstage, out: &mut Outcome) {
    Row::new().show(ui, |ui, _| {
        // PLAN: assumed assets/app-icon/slideswaraq-mark.svg (dialogs-w18)
        let _ = Picture::new(crate::i18n::product_name(), 0x5157_4152_4151, &crate::brand_mark)
            .extent(PictureSize::Thumb(ThumbSize::Large))
            .show(ui);
        let _ = Text::new(crate::i18n::product_name()).role(TypeRole::Display).show(ui);
    });
    let mut tiles = vec![NewTile::blank()];
    tiles.extend(template_tiles("", 3));
    Section::fixed(tl!("New"))
        .strength(HeaderStrength::Heading)
        .quiet_header()
        .controls(|ui, _| {
            if clicked(&Link::new(tl!("More templates")).show(ui)) {
                out.page = Some(Page::New);
            }
        })
        .show(ui, |ui, _| show_tiles(app, ui, "New presentations", &tiles, THEME_ZOOM));
    recent_section(app, ui, bs, out);
}

/// A blank presentation, the starter templates and every matching theme.
pub(super) fn new_page(app: &mut SlideApp, ui: &mut Ui, _cx: &mut BodyCx<'_>, bs: &mut Backstage) {
    show_tiles(app, ui, "Blank presentation", &[NewTile::blank()], BLANK_ZOOM);
    let _ = Divider::horizontal().show(ui);
    let _ = TextField::search(tl!("Search for themes and templates"), Bind::bound(&mut bs.query))
        .placeholder(tl!("Search for themes and templates"))
        .show(ui);
    let templates = template_tiles(&bs.query, usize::MAX);
    let themes = theme_tiles(&bs.query);
    if bs.query.trim().is_empty() || !templates.is_empty() {
        let _ = Text::new(tl!("Templates")).role(TypeRole::Heading).show(ui);
        show_tiles(app, ui, "Starter templates", &templates, THEME_ZOOM);
    }
    if bs.query.trim().is_empty() || !themes.is_empty() {
        let _ = Text::new(tl!("Themes")).role(TypeRole::Heading).show(ui);
        show_tiles(app, ui, "Themes", &themes, THEME_ZOOM);
    }
    if themes.is_empty() && templates.is_empty() {
        let _ =
            Text::new(crate::i18n::fmt(tl!("No themes or templates match “{query}”."), &[("query", bs.query.trim())])).shade(Shade::Muted).show(ui);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    Recent,
    Browse,
}

/// Shows `add` as a page's own list of places beside its content (Open's places, Export's tasks): its rows take the
/// side menu's large place rows.
pub(super) fn in_places<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(ControlPlace::SideMenu);
        },
        add,
    )
}

/// The places to open from and the full list of matching recent presentations.
pub(super) fn open_page(app: &mut SlideApp, ui: &mut Ui, _cx: &mut BodyCx<'_>, bs: &mut Backstage) {
    Row::new().fill_width().show(ui, |ui, _| {
        Stack::new().least_width(LeastWidth::SideMenu).show(ui, |ui, _| {
            let places = [Place::Recent, Place::Browse];
            let source = keyed(&places, |place: &Place| *place);
            let shown = in_places(ui, |ui| {
                List::new(tl!("Open from"))
                    .select(SelectMode::Single)
                    .selection(Bind::given(Selection::single(Place::Recent)))
                    .activate(ActivateOn::Click)
                    .sizing(Sizing::FillWidth)
                    .natural_height(true)
                    .show_items(ui, &source, &mut |place, _| match place {
                        Place::Recent => ListRow::new(tl!("Recent")).icon(Icon::Recent.id().into()),
                        Place::Browse => ListRow::new(tl!("Browse")).icon(Icon::OpenFolder.id().into()),
                    })
            });
            for event in shown.events {
                if matches!(event, CollectionEvent::Activate(Place::Browse)) {
                    let _ = app.run("app.openDialog", json!({}));
                }
            }
            if app.session.recovery_dir.is_some() && clicked(&Button::new(tl!("Recover Unsaved Presentations")).show(ui)) {
                match app.run("file.recovery.open", json!({})) {
                    Ok(value) if value.get("opened").and_then(Value::as_array).is_some_and(|opened| opened.is_empty()) => {
                        app.set_status(tl!("There are no unsaved presentations to recover"));
                    }
                    _ => {}
                }
            }
        });
        let _ = Divider::vertical().show(ui);
        Stack::new().fill_width().show(ui, |ui, _| {
            // A search box keeps one width while its query changes, as production's does, not its text's.
            Row::new().show(ui, |ui, _| {
                Stack::new().least_width(LeastWidth::Palette).show(ui, |ui, _| {
                    let _ = TextField::search(tl!("Search for a file"), Bind::bound(&mut bs.query))
                        .placeholder(tl!("Search for a file"))
                        .sizing(Sizing::FillWidth)
                        .show(ui);
                });
            });
            let _ = Text::new(tl!("Presentations")).role(TypeRole::Heading).show(ui);
            let paths = app.ui.recent.clone();
            recent::rows(app, ui, bs, paths, usize::MAX, tl!("Presentations you open show up here. Use Open to browse for one."));
        });
    });
}
