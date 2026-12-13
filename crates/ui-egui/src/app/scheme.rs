impl crate::SlideApp {
    /// Returns the current presentation colour scheme.
    pub(crate) fn color_scheme(&self) -> slideswaraq_color::ColorScheme {
        self.session.active().and_then(|d| d.doc.masters.first().map(|m| m.scheme())).unwrap_or_else(|| slideswaraq_model::Theme::default().colors)
    }
}
