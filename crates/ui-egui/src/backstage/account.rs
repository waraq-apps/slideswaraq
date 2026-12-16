//! File › Account: who is signed in and how long the licence still runs. Signing in and out happens
//! in the licence window the desktop shell owns; the button asks for it.

use serde_json::json;
use waraq::ui::buttons::Button;
use waraq::ui::contract::{Show as _, clicked};
use waraq::ui::display::{Shade, Text};
use waraq::ui::style::TypeRole;

use super::{SlideApp, Ui};

/// What the File view tells about the account, as the desktop shell reads it from the licence.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountInfo {
    /// Whether an account is signed in on this device.
    pub signed_in: bool,
    /// The account's name.
    pub name: String,
    /// The account's e-mail address.
    pub email: String,
    /// Days left in the licence, when it has an end.
    pub days_left: Option<i64>,
    /// The licence's last day, `YYYY-MM-DD`, when it has one.
    pub end: Option<String>,
    /// The owner's account: the licence has no end.
    pub owner: bool,
}

/// How the licence's remaining time reads.
pub(crate) fn days_text(info: &AccountInfo) -> String {
    if info.owner {
        return tl!("Unlimited").into();
    }
    match info.days_left {
        Some(days) => crate::i18n::fmt(tl!("{n} days left"), &[("n", &days.max(0).to_string())]),
        None => tl!("Not available").into(),
    }
}

fn field(ui: &mut Ui, label: &str, value: &str) {
    let _ = Text::new(label.to_string()).shade(Shade::Muted).show(ui);
    let _ = Text::new(value.to_string()).show(ui);
}

pub(super) fn account(app: &mut SlideApp, ui: &mut Ui) {
    let info = app.account.clone().unwrap_or_default();
    if info.signed_in {
        let _ = Text::new(tl!("Signed in")).role(TypeRole::Heading).show(ui);
        field(ui, tl!("Name"), &info.name);
        field(ui, tl!("E-mail"), &info.email);
        field(ui, tl!("Licence"), &days_text(&info));
        if let Some(end) = info.end.as_deref().filter(|_| !info.owner) {
            field(ui, tl!("End date"), end);
        }
    } else {
        let _ = Text::new(tl!("No account is signed in on this device.")).show(ui);
    }
    let label = if info.signed_in { tl!("Manage account or sign out") } else { tl!("Sign in") };
    if clicked(&Button::new(label).show(ui)) {
        let _ = app.run("app.licence", json!({}));
    }
}
