//! The licence lock as the desktop shell wraps it (waraq-licence): the UI asks before it saves, and draws the
//! lock's notice and footer where its own layout has room for them.

/// What the licence lock answers. Without one (tests, the web build) everything is allowed.
pub trait Licensing {
    /// The licence ended, or no one is signed in: presentations open for reading only.
    fn read_only(&self) -> bool;
    /// Whether `document` (a stable name) may be saved now. Read-only allows one last save of each.
    fn may_save(&mut self, document: &str) -> bool;
    /// Shows the licence card again.
    fn show_card(&mut self);
    /// The red bar with «Activate», under the ribbon; draws nothing while licensed.
    fn notice_bar(&mut self, ui: &mut egui::Ui);
    /// The copyright and version line.
    fn footer(&mut self, ui: &mut egui::Ui);
}
