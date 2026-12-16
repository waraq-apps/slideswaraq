//! The colours of the File view's side menu: the app's red-orange with white text and the chosen
//! entry darker. The library draws the menu; these themes only change what it resolves its colours
//! from. The page beside it takes the normal theme again.

use std::sync::{Arc, LazyLock};

use waraq::theme::{ColorToken, Mode, Rgba, SUITE_DEFAULT, ThemeDef, builtins};
use waraq::ui::contract::ThemeScope;

/// The side menu's fill, from the app icon's red-orange; white text on it passes contrast.
const RAIL: Rgba = Rgba::rgb(0xBE, 0x3A, 0x12);
/// The chosen entry.
const CHOSEN: Rgba = Rgba::rgb(0x8C, 0x27, 0x08);
/// An entry under the pointer.
const HOVER: Rgba = Rgba::rgb(0xA8, 0x31, 0x0E);
const WHITE: Rgba = Rgba::rgb(0xFF, 0xFF, 0xFF);
const SOFT: Rgba = Rgba::rgb(0xFF, 0xE3, 0xD8);
const LINE: Rgba = Rgba::rgb(0xE2, 0x8B, 0x70);
/// The page beside the menu: plain white, and its dark counterpart.
const PAGE_LIGHT: Rgba = Rgba::rgb(0xFF, 0xFF, 0xFF);
const PAGE_DARK: Rgba = Rgba::rgb(0x1F, 0x1F, 0x1F);

fn suite() -> Option<&'static ThemeDef> {
    builtins().iter().find(|theme| theme.id.as_str() == SUITE_DEFAULT)
}

/// The suite theme with the menu's colours pinned over its dark mode, for a window in `page`'s colour.
fn painted(page: Rgba) -> Option<Arc<ThemeDef>> {
    let mut def = suite()?.clone();
    // The app's own pins apply over the theme's, and would take the menu back to grey.
    def.apps.clear();
    for (token, color) in [
        (ColorToken::SurfaceChrome, RAIL),
        (ColorToken::SurfacePanel, page),
        (ColorToken::SurfaceControl, RAIL),
        (ColorToken::TextNormal, WHITE),
        (ColorToken::TextMuted, SOFT),
        (ColorToken::TextOnSelected, WHITE),
        (ColorToken::LineDivider, LINE),
        (ColorToken::StateHover, HOVER),
        (ColorToken::StatePressed, CHOSEN),
        (ColorToken::StateSelected, CHOSEN),
        (ColorToken::StateSelectedHover, CHOSEN),
    ] {
        // A reference wins over a colour in the same layer.
        def.pins.dark.refs.remove(&token);
        def.pins.dark.colors.insert(token, color);
    }
    Some(Arc::new(def))
}

/// The scope of the whole File view: the side menu's colours, over a page in the window's own mode.
pub(super) fn menu(dark: bool) -> ThemeScope {
    static LIGHT: LazyLock<Option<Arc<ThemeDef>>> = LazyLock::new(|| painted(PAGE_LIGHT));
    static DARK: LazyLock<Option<Arc<ThemeDef>>> = LazyLock::new(|| painted(PAGE_DARK));
    let def = if dark { DARK.clone() } else { LIGHT.clone() };
    match def {
        Some(def) => ThemeScope::new().theme(def).mode(Mode::Dark),
        None => ThemeScope::new(),
    }
}

/// The scope of the page inside it: the normal theme in the window's mode.
pub(super) fn page(dark: bool) -> ThemeScope {
    static BASE: LazyLock<Option<Arc<ThemeDef>>> = LazyLock::new(|| suite().cloned().map(Arc::new));
    let scope = ThemeScope::new().mode(if dark { Mode::Dark } else { Mode::Light });
    match BASE.clone() {
        Some(def) => scope.theme(def),
        None => scope,
    }
}
