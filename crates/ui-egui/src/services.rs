/// The browser-owned connection to the presenter window.
#[derive(Default)]
pub struct Services {
    /// Presenter popup link; absent on native hosts.
    pub presenter: Option<Box<dyn waraq::web_host::link::WindowLink>>,
}
