//! Entry-point choices are handed to the window together so construction installs a single host and runtime.

/// Everything an entry point chooses for its platform, handed to the app in one value.
pub struct Platform {
    /// The runtime installation specification.
    pub install: waraq::ui::runtime::InstallSpec,
    /// The app host services.
    pub host: waraq::host::Host,
    /// The settings store location.
    pub settings: waraq::settings::Location,
    /// The operating system file intake.
    pub intake: Option<waraq::platform::open::FileIntake>,
    /// The platform audio output.
    pub audio_out: Option<Box<dyn slideswaraq_media::AudioOut>>,
    /// The automation control channel.
    pub control: Option<waraq::automation::control::ControlChannel>,
    /// The platform window frame policy.
    pub frame: waraq::window::policy::Frame,
    /// The entry point exit work, run once.
    pub at_exit: Option<Box<dyn FnOnce()>>,
}
