//! Missing-font notices posted once per opened presentation.

use crate::SlideApp;

/// The notice for fonts a presentation uses that aren't installed, or `None` when all are; a whole sentence in the
/// interface language (D6).
pub fn missing_fonts_message(fonts: &[String]) -> Option<String> {
    if crate::i18n::current().code() == "ar" {
        let names = match fonts {
            [] => return None,
            [a] => a.clone(),
            [a, b] => format!("{a} و{b}"),
            [a, b, c] => format!("{a} و{b} و{c}"),
            [a, b, c, rest @ ..] => format!("{a} و{b} و{c} و{} غيرها", rest.len()),
        };
        return Some(if fonts.len() == 1 {
            format!("الخط {names} غير مثبّت على هذا الحاسوب، فيُعرض النص الذي يستخدمه بخط مشابه.")
        } else {
            format!("الخطوط {names} غير مثبّتة على هذا الحاسوب، فيُعرض النص الذي يستخدمها بخطوط مشابهة.")
        });
    }
    let names = match fonts {
        [] => return None,
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, b, c, rest @ ..] => format!("{a}, {b}, {c} and {} more", rest.len()),
    };
    let (it, them) = if fonts.len() == 1 { ("isn't", "it") } else { ("aren't", "them") };
    Some(format!("{names} {it} installed on this computer. Text that uses {them} is shown in a similar font."))
}

/// Notify about the active presentation's missing fonts, once per opened document.
pub fn note_missing_fonts(app: &mut SlideApp) {
    let Some(d) = app.session.active() else { return };
    if !app.fonts_noted.insert(d.uid) {
        return;
    }
    if let Some(text) = missing_fonts_message(&d.missing_fonts) {
        app.notify(text);
    }
}
