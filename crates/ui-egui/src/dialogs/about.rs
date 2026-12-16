//! Help > About: the one dialog of the Waraq programs (waraq-about), with what this program says of itself.

use egui::{Context, TextureHandle, TextureOptions, load::SizedTexture, vec2};
use waraq_about::{AboutDialog, AboutInfo, Lang};

/// The dialog and what it keeps between passes.
#[derive(Default)]
pub(crate) struct About {
    dialog: AboutDialog,
    mark: Option<TextureHandle>,
    licences: Option<String>,
}

impl About {
    pub(crate) fn open(&mut self) {
        self.dialog.open();
    }

    pub(crate) fn close(&mut self) {
        self.dialog.close();
    }

    pub(crate) fn is_open(&self) -> bool {
        self.dialog.is_open()
    }

    /// Draws the dialog while it is open.
    pub(crate) fn show(&mut self, ctx: &Context) {
        if !self.dialog.is_open() {
            return;
        }
        let mark = self.mark.get_or_insert_with(|| ctx.load_texture("slideswaraq-about-mark", crate::brand_mark(), TextureOptions::LINEAR));
        let version = build_version();
        let info = AboutInfo {
            name_ar: "عروض ورق",
            name_en: "SlidesWaraq",
            version: &version,
            line_ar: "العروض التقديمية",
            line_en: "Presentations",
            mark: Some(SizedTexture::new(mark.id(), vec2(96.0, 96.0))),
            licences: self.licences.get_or_insert_with(licence_texts),
        };
        let lang = if crate::i18n::current().rtl() { Lang::Ar } else { Lang::En };
        self.dialog.show(ctx, &info, lang);
    }
}

/// The licence texts and notices of the `licenses` folder beside the program, word for word. Read at
/// run time: they name the upstream authors, and the program file carries none of those names.
fn licence_texts() -> String {
    let folder = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("licenses")));
    let texts: Vec<String> = folder
        .iter()
        .flat_map(|folder| ["NOTICE", "LICENSE-MIT", "LICENSE-APACHE"].map(|name| folder.join(name)))
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect();
    if texts.is_empty() {
        "The licence texts and notices are in the licenses folder beside the program.".to_owned()
    } else {
        texts.join("\n\n")
    }
}

/// "Version X.Y.Z", with the build of `build_version`.
pub fn version_line() -> String {
    format!("Version {}", build_version())
}

/// "X.Y.Z" plus, for release builds, the short commit and build date. The version comes from
/// `[workspace.package] version` (the single source of truth, `cargo xtask version`); the release
/// workflow sets `SLIDESWARAQ_BUILD_SHA` / `SLIDESWARAQ_BUILD_DATE` at build time.
fn build_version() -> String {
    let mut s = crate::flavor::version().to_string();
    let sha = option_env!("SLIDESWARAQ_BUILD_SHA").map(|s| s.get(..9).unwrap_or(s)).filter(|s| !s.is_empty());
    let date = option_env!("SLIDESWARAQ_BUILD_DATE").filter(|s| !s.is_empty());
    match (sha, date) {
        (Some(sha), Some(date)) => s.push_str(&format!(" ({sha}, {date})")),
        (Some(x), None) | (None, Some(x)) => s.push_str(&format!(" ({x})")),
        (None, None) => {}
    }
    s
}
