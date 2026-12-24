//! File › Print on the desktop: the shared print controls (waraq-print's `PrintPanel` over its
//! `State`), and the jobs sent to the system spooler with `waraq_print::submit`, the way every
//! Waraq program prints. Discovery and submission run on worker threads, never on the UI thread.
//!
//! A job is reported as sent only once the spooler has accepted it; a refusal, a stopped worker or
//! a missing printer is said plainly. Nothing falls back to opening a PDF in another program.
pub use waraq::print::ui::{Destination, Discover, Duplex, Feedback, Printer, Settings, State, Submit};

/// The print controls' state and the two workers they run on.
pub struct Printing {
    /// Settings, the printer list and the last feedback.
    pub state: State,
    discover: Discover,
    submit: Submit,
    /// The feedback already announced, so each outcome is announced once.
    seen: Option<Feedback>,
    /// Jobs the spooler accepted in this session.
    pub accepted: usize,
    /// The running job's cancel token, put there by the submit worker.
    cancel: CancelSlot,
    /// Cancel was pressed and stopped the running job before it reached the spooler.
    cancelled: bool,
    /// The running job's pages have started reaching the system's print queue (the submit worker's
    /// first page report, or a cancel the token refused): it can no longer be cancelled here.
    queued: QueuedFlag,
    /// The last PDF handed to the spooler, as sent (tests compare it with what the printer made).
    #[cfg(test)]
    pub last_sent: Option<Vec<u8>>,
}

impl Default for Printing {
    /// The system's spooler; in this crate's tests a stand-in with one printer, so no test reaches
    /// a real spooler unless it asks for [`Printing::system`].
    #[cfg(not(test))]
    fn default() -> Self {
        Self::system()
    }

    #[cfg(test)]
    fn default() -> Self {
        fake::spooler(&["Office printer"], |n| Ok(format!("job {n}"))).0
    }
}

impl Printing {
    /// The system's printers and spooler.
    pub fn system() -> Self {
        let cancel = CancelSlot::default();
        let queued = QueuedFlag::default();
        let mut printing = Self::with_backend(discover(), submit(cancel.clone(), queued.clone()));
        printing.cancel = cancel;
        printing.queued = queued;
        printing
    }

    /// Printing through `discover` and `submit` (tests stand in for the spooler with these).
    pub fn with_backend(discover: Discover, submit: Submit) -> Self {
        Printing {
            state: State::default(),
            discover,
            submit,
            seen: None,
            accepted: 0,
            cancel: CancelSlot::default(),
            cancelled: false,
            queued: QueuedFlag::default(),
            #[cfg(test)]
            last_sent: None,
        }
    }

    /// Whether the running job is already in the system's print queue, so Cancel can't stop it here.
    pub fn queued(&self) -> bool {
        self.state.busy() && self.queued.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Whether the page should offer Cancel printing: a job is running and has not reached the queue.
    pub fn can_cancel(&self) -> bool {
        self.state.busy() && !self.queued()
    }

    /// The line the page shows under the controls now: while a job's pages are going into the queue it
    /// says so, never "Sending to the printer…" for a job that can no longer be stopped here.
    pub fn line(&self) -> Option<String> {
        let message = self.state.message.as_ref()?;
        if matches!(message, Feedback::Submitting) && self.queued() {
            return Some(crate::i18n::t(QUEUED_LINE).to_string());
        }
        Some(feedback(message)).filter(|line| !line.is_empty())
    }

    /// The printer discovery the panel and Refresh start.
    pub fn discoverer(&self) -> &Discover {
        &self.discover
    }

    /// The shared printer controls (printer, copies, collate, two-sided, grayscale) and, under
    /// them, the feedback of the last discovery or job. Starts discovery on the first pass.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.push_id("slideswaraq_print_settings", |ui| self.state.run(ui, &self.discover));
        if let Some(line) = self.line() {
            ui.label(line);
        }
    }

    /// Whether Print can send now: an available printer is chosen and nothing is running.
    pub fn ready(&self) -> bool {
        self.state.ready()
    }

    /// Starts printer discovery unless one or a job is running.
    pub fn refresh(&mut self) -> bool {
        self.state.refresh(&self.discover)
    }

    /// Hands `pdf` to the spooler with the current settings. Refused while no available printer
    /// is chosen or another job is still being handed over.
    pub fn send(&mut self, pdf: Vec<u8>) -> Result<(), String> {
        if self.state.busy() {
            return Err("A print job is already being sent. Wait for it to finish.".into());
        }
        if self.state.discovering() {
            return Err("Still finding printers. Try again in a moment.".into());
        }
        if self.state.printers.is_empty() && self.state.message.is_none() {
            // Printing before the Print page has listed the printers (a control request): list them first.
            self.refresh();
            return Err("Still finding printers. Try again in a moment.".into());
        }
        if self.state.printers.is_empty() {
            return Err("No printer is installed. Add a printer in the system settings, or use Save as PDF.".into());
        }
        if !self.state.ready() {
            return Err("Choose a printer from the list before printing.".into());
        }
        #[cfg(test)]
        {
            self.last_sent = Some(pdf.clone());
        }
        self.queued.store(false, std::sync::atomic::Ordering::Release);
        let receiver = (self.submit)(pdf, self.state.settings.clone());
        self.state.begin(receiver).map_err(|_| "A print job is already being sent. Wait for it to finish.".to_owned())?;
        self.seen = self.state.message.clone();
        Ok(())
    }

    /// Stops the running job. `Ok`: it will not be sent (the page then says so); `Err` with the
    /// reason when nothing is running or the job had already reached the system's print queue.
    pub fn cancel(&mut self) -> Result<(), String> {
        if !self.state.busy() {
            return Err(String::new());
        }
        let token = self.cancel.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        match token {
            Some(token) if token.cancel() => {
                self.cancelled = true;
                Ok(())
            }
            _ => {
                self.queued.store(true, std::sync::atomic::Ordering::Release);
                Err("The job had already reached the print queue. Cancel it from the printer's queue in the system settings.".into())
            }
        }
    }

    /// Reads finished workers; returns an outcome the first time it is known: `Ok` with the line to
    /// show when the spooler accepted the job, `Err` with the reason when it did not.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<Result<String, String>> {
        self.state.poll(ctx);
        if self.state.message == self.seen {
            return None;
        }
        self.seen = self.state.message.clone();
        match self.state.message.as_ref()? {
            Feedback::Submitted(_) => {
                self.accepted += 1;
                Some(Ok(feedback(self.state.message.as_ref()?)))
            }
            Feedback::Failed(_) if std::mem::take(&mut self.cancelled) => {
                Some(Err(crate::i18n::t("Printing was cancelled. Nothing was sent to the printer.").to_string()))
            }
            message @ (Feedback::Failed(_) | Feedback::WorkerStopped | Feedback::DiscoveryFailed) => Some(Err(feedback(message))),
            _ => None,
        }
    }
}

/// The line the Print page shows for `message`, in the interface language.
pub fn feedback(message: &Feedback) -> String {
    use crate::i18n::t;
    match message {
        Feedback::FindingPrinters => t("Finding printers…").to_string(),
        Feedback::NoPrinters => t("No printer is installed. Add a printer in the system settings, or use Save as PDF.").to_string(),
        Feedback::DiscoveryFailed => t("Couldn't get the list of printers. Press Refresh to try again.").to_string(),
        Feedback::Submitting => t("Sending to the printer…").to_string(),
        // The worker adds the printer's state when it is not ready: the job then waits in its queue.
        Feedback::Submitted(receipt) => match receipt.strip_prefix(NOTE) {
            Some(note) => format!("{} {note}", t("Sent to the printer.")),
            None => t("Sent to the printer.").to_string(),
        },
        Feedback::Failed(error) if error.contains("cancelled before anything was sent") => {
            t("Printing was cancelled. Nothing was sent to the printer.").to_string()
        }
        // The system worker sends the whole line, already in the interface language (see `failure`).
        Feedback::Failed(error) => error.trim().to_string(),
        Feedback::WorkerStopped => t("Printing stopped before the printer accepted the job.").to_string(),
        _ => String::new(),
    }
}

/// Printer discovery: `waraq_print::printers()` on a named worker thread.
pub fn discover() -> Discover {
    Box::new(|| {
        let (sender, receiver) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new().name("print-discovery".into()).spawn(move || {
            let printers = waraq::print::printers().into_iter().map(Printer::from).collect();
            let _ = sender.send(printers);
        });
        receiver
    })
}

// Submission workers stay reachable until the program leaves: dropping one at exit could stop it
// before it handed the job to the spooler.
static JOBS: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());

/// Waits for jobs still being handed to the spooler; called once as the program leaves.
pub fn finish_pending_jobs() {
    let workers = std::mem::take(&mut *JOBS.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    for worker in workers {
        if worker.join().is_err() {
            log::error!("the print worker stopped unexpectedly while the program was closing");
        }
    }
}

/// The job the Print button sends for `settings`: the shared one every test and the CI print check
/// build too, so they send exactly what the program sends.
pub fn job(settings: &Settings) -> waraq::print::Job {
    waraq::print::Job {
        printer: match &settings.destination {
            Destination::Printer(name) if !name.is_empty() => Some(name.clone()),
            _ => None,
        },
        copies: settings.copies.clamp(1, 999),
        collate: settings.collate,
        duplex: settings.duplex.and_then(|value| match value {
            Duplex::LongEdge => Some(waraq::print::Duplex::LongEdge),
            Duplex::ShortEdge => Some(waraq::print::Duplex::ShortEdge),
            Duplex::Off => Some(waraq::print::Duplex::Off),
            _ => None,
        }),
        grayscale: settings.grayscale,
        scaling: waraq::print::Scaling::ShrinkToFit,
        title: "SlidesWaraq presentation".into(),
        ..Default::default()
    }
}

/// Where the submit worker leaves the running job's cancel token for [`Printing::cancel`].
pub type CancelSlot = std::sync::Arc<std::sync::Mutex<Option<waraq::print::Cancel>>>;

/// Set by the submit worker when the job's first page reaches the system's print queue.
pub type QueuedFlag = std::sync::Arc<std::sync::atomic::AtomicBool>;

/// What the page says while a job's pages are going into the print queue.
pub const QUEUED_LINE: &str = "The job is in the printer's queue. Its pages are being sent. To stop it, cancel it from the printer's queue in the system settings.";

/// Job submission: `waraq_print::submit_cancellable` on a named worker thread, its cancel token in
/// `slot`; the receiver gets the spooler's receipt once it accepted the job, or its reason for
/// refusing it (a cancelled job is refused before anything is sent).
pub fn submit(slot: CancelSlot, queued: QueuedFlag) -> Submit {
    Box::new(move |bytes, settings: Settings| {
        let (sender, receiver) = std::sync::mpsc::channel();
        // The worker words its outcome in the language the page is drawn in now.
        let lang = crate::i18n::current();
        let cancel = waraq::print::Cancel::new();
        *slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(cancel.clone());
        let queued = queued.clone();
        let worker = std::thread::Builder::new().name("print-submit".into()).spawn(move || {
            let job = job(&settings);
            // Windows takes a job for a printer that is off or paused and holds it in the queue: say so.
            let note = job.printer.as_deref().and_then(|name| status_note(lang, waraq::print::printer_status(name)));
            // The library reports pages only once they go to the spooler (after its last cancel point).
            let mut reached = |_: usize, _: usize| queued.store(true, std::sync::atomic::Ordering::Release);
            let result = waraq::print::submit_cancellable(&bytes, &job, &mut reached, &cancel);
            let _ = sender.send(match result {
                Ok(receipt) => Ok(note.map_or(receipt, |note| format!("{NOTE}{note}"))),
                Err(error) => Err(failure(lang, &error)),
            });
        });
        if let Ok(worker) = worker {
            let mut jobs = JOBS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            jobs.retain(|job| !job.is_finished());
            jobs.push(worker);
        }
        receiver
    })
}

/// Marks a receipt that carries the printer's state for the page.
const NOTE: &str = "\u{1}note:";

/// What to add to "Sent to the printer." for a printer that is not ready; nothing when it is ready
/// or its state is not known.
fn status_note(lang: crate::i18n::Lang, status: waraq::print::PrinterStatus) -> Option<String> {
    use crate::i18n::tr;
    match status {
        waraq::print::PrinterStatus::Offline => {
            Some(tr(lang, "The printer is offline. The job waits in its queue until the printer is back.").to_string())
        }
        waraq::print::PrinterStatus::Paused => Some(tr(lang, "The printer is paused. The job waits in its queue until it is resumed.").to_string()),
        waraq::print::PrinterStatus::Error => {
            Some(tr(lang, "The printer reports a fault. The job waits in its queue until it is cleared.").to_string())
        }
        _ => None,
    }
}

/// Why a job was not sent, in `lang`, from the spooler's typed answer.
fn failure(lang: crate::i18n::Lang, error: &waraq::print::Error) -> String {
    use crate::i18n::{fmt, tr};
    use waraq::print::Error;
    match error {
        Error::Cancelled => tr(lang, "Printing was cancelled. Nothing was sent to the printer.").to_string(),
        Error::NoPrinter => tr(lang, "No printer is chosen and the system has no default printer. Choose a printer from the list.").to_string(),
        Error::PrinterNotFound(name) => fmt(tr(lang, "The printer {name} is not available. Press Refresh to update the list."), &[("name", name.as_str())]),
        Error::Refused(reason) => fmt(tr(lang, "The printer did not accept the job: {error}"), &[("error", reason.trim())]),
        other => fmt(tr(lang, "The print spooler reported: {error}"), &[("error", other.to_string().trim())]),
    }
}

#[cfg(test)]
mod queue_tests {
    use super::{QUEUED_LINE, fake};
    use std::sync::atomic::Ordering;

    /// Once the job's pages reach the system queue the page offers no Cancel and stops saying
    /// "Sending to the printer…" (0.20.16 gate: the job was in the queue and the line stayed).
    #[test]
    fn a_job_in_the_queue_offers_no_cancel_and_says_where_it_is() {
        let (mut printing, _jobs) = fake::spooler(&["Office printer"], |n| Ok(format!("job {n}")));
        let ctx = egui::Context::default();
        printing.refresh();
        printing.state.poll(&ctx);
        printing.send(b"%PDF-1.7".to_vec()).expect("sent");
        assert!(printing.can_cancel(), "before the queue the job can be cancelled");
        assert_eq!(printing.line().as_deref(), Some("Sending to the printer…"));
        printing.queued.store(true, Ordering::Release);
        assert!(!printing.can_cancel(), "a queued job offers no Cancel");
        assert_eq!(printing.line().as_deref(), Some(QUEUED_LINE));
    }
}

/// A stand-in spooler for tests: named printers (the first is the default) and an answer for each
/// job, which it keeps with the settings it came with.
#[cfg(test)]
pub(crate) mod fake {
    use super::{Discover, Printer, Printing, Settings, Submit};
    use std::sync::{Arc, Mutex, mpsc::channel};

    /// The jobs the stand-in received: the PDF and its settings, in order.
    pub type Jobs = Arc<Mutex<Vec<(Vec<u8>, Settings)>>>;

    /// Printing through the stand-in; `answer(n)` is the spooler's answer to the n-th job (1-based).
    pub fn spooler(printers: &[&str], answer: impl Fn(usize) -> Result<String, String> + 'static) -> (Printing, Jobs) {
        let list: Vec<Printer> = printers.iter().enumerate().map(|(i, name)| Printer::new(*name).is_default(i == 0)).collect();
        let jobs: Jobs = Arc::default();
        let discover: Discover = Box::new(move || {
            let (sender, receiver) = channel();
            let _ = sender.send(list.clone());
            receiver
        });
        let kept = jobs.clone();
        let submit: Submit = Box::new(move |bytes, settings| {
            let (sender, receiver) = channel();
            let mut jobs = kept.lock().unwrap();
            jobs.push((bytes, settings));
            let _ = sender.send(answer(jobs.len()));
            receiver
        });
        (Printing::with_backend(discover, submit), jobs)
    }
}
