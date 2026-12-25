//! File-page policies exercised through the app's installed host and real UI input.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use waraq::host::{FileError, PickKind, Picked, ScriptedFiles};
use slideswaraq_engine::Session;
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable};
use egui_kittest::{Harness, Node};
use serde_json::json;

use crate::backstage::{Backstage, Page, PrintScope, SAVE_TYPES, print_page_size, print_params, print_slides};
use crate::{Services, SlideApp};

fn harness(session: Session, files: Arc<ScriptedFiles>) -> Harness<'static, SlideApp> {
    let mut h = crate::test_harness::harness_with(
        session,
        Services::default(),
        Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0),
        |platform| platform.host = platform.host.with_files(files),
    );
    // The interface starts in Arabic; these tests find things by their English names.
    h.state_mut().ui.language = "en".into();
    h.run_steps(8);
    h
}

fn new_app() -> Harness<'static, SlideApp> {
    harness(Session::with_new(), Arc::new(ScriptedFiles::new()))
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("slideswaraq-backstage-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn navigation<'a>(h: &'a Harness<'_, SlideApp>) -> Node<'a> {
    h.get_by_role_and_label(Role::Group, "File view").get_by_role_and_label(Role::Group, "File navigation")
}

fn in_navigation(node: &Node<'_>) -> bool {
    let mut parent = node.parent();
    while let Some(node) = parent {
        let access = node.accesskit_node();
        if access.role() == Role::Group && access.label().as_deref() == Some("File navigation") {
            return true;
        }
        parent = node.parent();
    }
    false
}

fn page_button<'a>(h: &'a Harness<'_, SlideApp>, label: &'a str) -> Node<'a> {
    h.get_by_role_and_label(Role::Group, "File view")
        .query_all_by_role_and_label(Role::Button, label)
        .find(|node| !in_navigation(node))
        .unwrap_or_else(|| panic!("no page button {label}"))
}

fn page_choice<'a>(h: &'a Harness<'_, SlideApp>, label: &'a str) -> Node<'a> {
    h.get_by_role_and_label(Role::Group, "File view")
        .query_all_by_label_contains(label)
        .find(|node| !in_navigation(node))
        .unwrap_or_else(|| panic!("no page choice {label}"))
}

fn select_option(h: &mut Harness<'_, SlideApp>, field: &str, option: &str) {
    h.get_by_role_and_label(Role::Group, "File view").get_by_role_and_label(Role::ComboBox, field).click();
    h.run_steps(2);
    // The select's options are in its popup, outside the page's accessibility group.
    h.get_by_role_and_label(Role::ListBoxOption, option).click();
    h.run_steps(2);
}

fn page(h: &Harness<'_, SlideApp>) -> Option<Page> {
    h.state().backstage.as_ref().map(|backstage| backstage.page)
}

fn saved_path(files: &ScriptedFiles, extension: &str) -> PathBuf {
    let request = files
        .requests()
        .into_iter()
        .find(|request| request.file_name.as_deref().is_some_and(|name| Path::new(name).extension().is_some_and(|ext| ext == extension)))
        .expect("the requested format was saved");
    request.directory.unwrap_or_default().join(request.file_name.unwrap())
}

/// Whether the closing guard's unsaved-changes question is open; the typed prompt carries no command key.
fn close_prompt_open(h: &Harness<'_, SlideApp>) -> bool {
    waraq::ui::shell::WindowDialogs::of(&h.ctx, &waraq::ui::runtime::env::WindowKey::main())
        .with(|host| host.get::<waraq::ui::dialog::HostedUnsavedChangesDialog>().is_some())
}

fn wait_for_open(h: &mut Harness<'_, SlideApp>) {
    for _ in 0..500 {
        h.run_steps(1);
        if h.state().opening.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.run_steps(8);
}

#[test]
fn every_page_renders() {
    let mut h = new_app();
    let checks = [
        (Page::Home, "Recent"),
        (Page::New, "Search for themes and templates"),
        (Page::Open, "Browse"),
        (Page::Info, "Hidden slides"),
        (Page::SaveAs, "Not saved yet"),
        (Page::Print, "Print Hidden Slides"),
        (Page::Export, "Create PDF Document"),
        (Page::Account, "No account is signed in"),
    ];
    for (shown, marker) in checks {
        h.state_mut().run("app.backstage", json!({"page": shown.id()})).unwrap();
        h.run_steps(8);
        assert_eq!(page(&h), Some(shown));
        let view = h.get_by_role_and_label(Role::Group, "File view");
        assert!(view.query_all_by_label_contains(marker).any(|node| !in_navigation(&node)), "{} has its own content", shown.label());
        navigation(&h).get_by_role_and_label(Role::Button, shown.label());
    }
}

/// The New page heads its starter templates as production did, with a plain heading: nothing folds them away.
#[test]
fn the_new_pages_templates_have_no_fold() {
    let mut h = new_app();
    h.state_mut().run("app.backstage", json!({"page": Page::New.id()})).unwrap();
    h.run_steps(8);
    let view = h.get_by_role_and_label(Role::Group, "File view");
    assert!(view.query_all_by_label("Templates").next().is_some(), "the templates have their heading");
    assert!(
        view.query_all_by_label("Templates").all(|node| node.accesskit_node().data().is_expanded().is_none()),
        "the templates heading opens and closes nothing"
    );
    page_choice(&h, "Briefing");
}

/// Home heads its new presentations with a plain page heading, as the New page does: it does not fold away, and it
/// keeps its link to the New page.
#[test]
fn the_home_pages_headings_have_no_fold() {
    let mut h = new_app();
    h.state_mut().run("app.backstage", json!({"page": Page::Home.id()})).unwrap();
    h.run_steps(8);
    let view = h.get_by_role_and_label(Role::Group, "File view");
    for heading in ["New"] {
        let mut nodes = view.query_all_by_label(heading).filter(|node| !in_navigation(node)).peekable();
        assert!(nodes.peek().is_some(), "Home has its {heading} heading");
        assert!(nodes.all(|node| node.accesskit_node().data().is_expanded().is_none()), "the {heading} heading opens and closes nothing");
    }
    page_choice(&h, "More templates");
}

/// A pinned file stays on Home's Pinned tab after it leaves the recent list, and the account page shows what the
/// shell told.
#[test]
fn a_file_pins_and_the_account_page_tells_the_licence() {
    let mut h = new_app();
    h.state_mut().ui.recent = vec!["/decks/kept.pptx".to_string()];
    h.state_mut().run("app.backstage", json!({"page": "home"})).unwrap();
    h.run_steps(8);
    h.get_by_role_and_label(Role::Button, "Pin kept.pptx").click();
    h.run_steps(8);
    assert_eq!(h.state().ui.pinned, ["/decks/kept.pptx"]);
    h.state_mut().ui.recent.clear();
    // Recent / Pinned are a segmented choice.
    h.get_by_role_and_label(Role::RadioGroup, "Recent and pinned files").get_by_label("Pinned").click();
    h.run_steps(8);
    assert!(h.query_all_by_label_contains("kept.pptx").next().is_some(), "the pinned file is listed");
    h.state_mut().set_account(crate::AccountInfo { signed_in: true, email: "owner@example.com".into(), owner: true, ..Default::default() });
    h.state_mut().run("app.backstage", json!({"page": "account"})).unwrap();
    h.run_steps(8);
    assert!(h.query_all_by_label_contains("owner@example.com").next().is_some());
    assert!(h.query_all_by_label_contains("Unlimited").next().is_some());
}

#[test]
fn open_lists_recent_files_and_opens_one() {
    let dir = temp_dir("open");
    let path = dir.join("Quarterly review.pptx").to_string_lossy().to_string();
    let mut session = Session::with_new();
    session.execute("file.saveAs", &json!({"path": path})).unwrap();
    let files = Arc::new(ScriptedFiles::new().with_file(&path, std::fs::read(&path).unwrap()));
    let mut h = harness(Session::with_new(), files);
    h.state_mut().ui.recent = vec![path.clone(), dir.join("Other.pptx").to_string_lossy().to_string()];
    h.state_mut().run("app.backstage", json!({"page": "open"})).unwrap();
    h.run_steps(8);
    // The row and its remove button both name the file.
    assert!(h.query_all_by_label_contains("Other.pptx").next().is_some());
    h.get_by_role_and_label(Role::TextInput, "Search for a file").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Search for a file").type_text("quarter");
    h.run_steps(2);
    assert!(h.query_all_by_label_contains("Other.pptx").next().is_none(), "the search filters by file name");
    page_choice(&h, "Quarterly review.pptx").click();
    wait_for_open(&mut h);
    assert_eq!(h.state().session.documents().len(), 2);
    assert_eq!(h.state().session.active().unwrap().path.as_deref(), Some(path.as_str()));
    assert!(h.state().backstage.is_none());
    assert_eq!(h.state().ui.recent.first(), Some(&path));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A recent row's remove button and the automation command drop only that file, and the command refuses a path that
/// is not in the list instead of reporting success.
#[test]
fn a_recent_row_removes_its_file_through_the_command() {
    let mut h = new_app();
    let (kept, removed) = ("/decks/kept.pptx".to_string(), "/decks/removed.pptx".to_string());
    h.state_mut().ui.recent = vec![kept.clone(), removed.clone()];
    h.state_mut().run("app.backstage", json!({"page": "open"})).unwrap();
    h.run_steps(8);
    h.get_by_role_and_label(Role::Button, "Remove removed.pptx from Recent").click();
    h.run_steps(8);
    assert_eq!(h.state().ui.recent, vec![kept.clone()], "the clicked row's file left the list");
    assert!(h.query_all_by_label_contains("removed.pptx").next().is_none(), "its row is gone");
    assert!(h.state_mut().run("app.forgetRecent", json!({"path": removed})).is_err(), "a path not in the list is an error");
    let reply = h.state_mut().run("app.forgetRecent", json!({"path": kept})).unwrap();
    assert_eq!(reply["recent"], json!([]));
}

#[test]
fn save_as_and_export_run_the_file_commands() {
    let files = Arc::new(ScriptedFiles::new().saving_suggested());
    let mut h = harness(Session::with_new(), files.clone());
    h.state_mut().run("app.backstage", json!({})).unwrap();
    h.run_steps(8);
    navigation(&h).get_by_role_and_label(Role::Button, "Save").click();
    h.run_steps(8);
    assert_eq!(page(&h), Some(Page::SaveAs));
    page_button(&h, "Save").click();
    h.run_steps(8);
    let pptx = saved_path(&files, "pptx");
    assert!(files.file(&pptx).is_some());
    assert_eq!(h.state().session.active().unwrap().path.as_deref(), pptx.to_str());
    assert!(h.state().backstage.is_none());

    h.state_mut().run("app.backstage", json!({"page": "export"})).unwrap();
    h.run_steps(8);
    page_button(&h, "Create PDF").click();
    h.run_steps(8);
    assert!(files.file(&saved_path(&files, "pdf")).unwrap().starts_with(b"%PDF"));

    h.state_mut().run("app.backstage", json!({"page": "export"})).unwrap();
    h.run_steps(8);
    page_choice(&h, "Change File Type").click();
    h.run_steps(8);
    page_choice(&h, "Outline (*.txt)").click();
    h.run_steps(2);
    page_button(&h, "Save As").click();
    h.run_steps(8);
    assert!(files.file(&saved_path(&files, "txt")).is_some());
    assert_eq!(h.state().session.active().unwrap().path.as_deref(), pptx.to_str(), "exports leave the document's file alone");

    let picks = files.requests().len();
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.state_mut().run("app.backstage", json!({})).unwrap();
    h.run_steps(8);
    navigation(&h).get_by_role_and_label(Role::Button, "Save").click();
    h.run_steps(8);
    assert!(!h.state().session.active().unwrap().is_dirty());
    assert!(h.state().backstage.is_none());
    assert_eq!(files.requests().len(), picks, "saving in place asks for no path");
}

/// The bug this prevents: Save of an opened .pptm (Open XML bytes, so it keeps its path) wrote
/// native SlidesWaraq bytes over it in place.
#[test]
fn save_of_an_opened_pptm_asks_for_a_new_file_and_leaves_it_alone() {
    let original = slideswaraq_engine::cmd::file::save_bytes(&Session::with_new().doc().unwrap().doc, "pptx").unwrap();
    let pptm = Path::new("deck.pptm");
    let files = Arc::new(ScriptedFiles::new().saving_suggested().with_file(pptm, original.clone()));
    let mut h = harness(Session::new(), files.clone());
    h.state_mut().open_path("deck.pptm").unwrap();
    assert_eq!(h.state().session.active().unwrap().path.as_deref(), Some("deck.pptm"));
    h.state_mut().run("slide.new", json!({})).unwrap();
    let slides = h.state().session.active().unwrap().doc.slides.len();

    h.state_mut().save();

    assert_eq!(files.file(pptm), Some(original), "the macro-enabled file is never written");
    let requests = files.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].kind, PickKind::Save);
    assert!(requests[0].save_as);
    let copy = saved_path(&files, "pptx");
    assert_ne!(copy.as_path(), pptm);
    let doc = h.state().session.active().unwrap();
    assert_eq!(doc.path.as_deref(), copy.to_str());
    assert!(!doc.is_dirty());
    let mut reopened = Session::new();
    reopened
        .execute("file.openBytes", &json!({"name": "copy.pptx", "data": slideswaraq_engine::cmd::base64_encode(&files.file(&copy).unwrap())}))
        .unwrap();
    assert_eq!(reopened.doc().unwrap().doc.slides.len(), slides, "the copy is a PowerPoint file with the edit");
}

#[test]
fn save_as_to_an_unwritable_extension_is_refused() {
    let files = Arc::new(ScriptedFiles::answering([Picked::Saved { path: PathBuf::from("other.pptm"), file_type: None }]));
    let mut h = harness(Session::with_new(), files.clone());
    h.state_mut().run("slide.new", json!({})).unwrap();
    let before = h.state().session.active().unwrap().path.clone();

    h.state_mut().save_as_dialog("slideswaraq");

    assert!(files.file(Path::new("other.pptm")).is_none(), "nothing is written under a type SlidesWaraq can't write");
    assert!(files.written().is_empty());
    let status = h.state().status.as_ref().map(|(msg, _)| msg.clone()).unwrap_or_default();
    assert!(status.contains("file type"), "the status says why: {status}");
    let doc = h.state().session.active().unwrap();
    assert!(doc.is_dirty());
    assert_eq!(doc.path, before);
}

#[test]
fn change_file_type_exports_all_slides_as_pictures() {
    let files = Arc::new(ScriptedFiles::new().saving_suggested());
    let mut h = harness(Session::with_new(), files.clone());
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.state_mut().run("slide.new", json!({})).unwrap();
    let count = h.state().session.active().unwrap().doc.slides.len();
    h.state_mut().run("app.backstage", json!({"page": "export"})).unwrap();
    h.run_steps(8);
    page_choice(&h, "Change File Type").click();
    h.run_steps(8);
    for (format, label, _) in SAVE_TYPES.into_iter().filter(|entry| entry.0 != "pdf") {
        page_choice(&h, label).click();
        h.run_steps(2);
        assert_eq!(h.query_by_label("Transparent background").is_some(), matches!(format, "png" | "pngAll"));
    }
    let mut jpeg_corner_alpha = None;
    for (label, extension, transparent) in [("JPEG Pictures, all slides (*.jpg)", "jpg", false), ("PNG Pictures, all slides (*.png)", "png", true)] {
        h.state_mut().run("app.backstage", json!({"page": "export"})).unwrap();
        h.run_steps(8);
        page_choice(&h, "Change File Type").click();
        h.run_steps(8);
        page_choice(&h, label).click();
        h.run_steps(2);
        assert_eq!(h.query_by_label("Transparent background").is_some(), transparent);
        if transparent {
            h.get_by_label("Transparent background").click();
            h.run_steps(2);
        }
        page_button(&h, "Save As").click();
        h.run_steps(8);
        let suggested = saved_path(&files, extension);
        let stem = suggested.file_stem().unwrap().to_str().unwrap();
        // A requested Talk.png expands to Talk1.png, Talk2.png, ... in slide order.
        for number in 1..=count {
            let bytes = files.file(&suggested.with_file_name(format!("{stem}{number}.{extension}"))).expect("every slide has a picture");
            let image = slideswaraq_render::decode_image(&bytes).unwrap();
            let corner_alpha = image.get_pixel(0, 0).0[3];
            if transparent {
                assert_eq!(corner_alpha, 0, "the slide background was omitted");
                assert!(corner_alpha < jpeg_corner_alpha.expect("the JPEG export ran first"));
            } else {
                assert!(bytes.starts_with(&[0xff, 0xd8]));
                jpeg_corner_alpha = Some(corner_alpha);
            }
        }
        assert!(files.file(&suggested.with_file_name(format!("{stem}{}.{extension}", count + 1))).is_none());
    }
}

#[test]
fn close_closes_and_asks_about_unsaved_changes() {
    let mut h = new_app();
    h.state_mut().run("app.backstage", json!({})).unwrap();
    h.run_steps(8);
    navigation(&h).get_by_role_and_label(Role::Button, "Close").click();
    h.run_steps(8);
    assert!(h.state().session.documents().is_empty());
    assert_eq!(page(&h), Some(Page::Home));
    page_choice(&h, "Blank Presentation").click();
    h.run_steps(8);
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.state_mut().run("app.backstage", json!({})).unwrap();
    h.run_steps(8);
    navigation(&h).get_by_role_and_label(Role::Button, "Close").click();
    h.run_steps(8);
    assert!(close_prompt_open(&h));
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(8);
    assert_eq!(h.state().session.documents().len(), 1);
    assert!(h.state().backstage_open());
    navigation(&h).get_by_role_and_label(Role::Button, "Close").click();
    h.run_steps(8);
    h.get_by_role_and_label(Role::Button, "Don't Save").click();
    h.run_steps(8);
    assert!(h.state().session.documents().is_empty());
}

#[test]
fn host_close_prompt_keeps_the_presentation_when_the_save_fails() {
    let reason = "the page is gone";
    for fail in [true, false] {
        let answer = if fail { Picked::Failed(reason.into()) } else { Picked::Saved { path: "deck.pptx".into(), file_type: None } };
        let files = Arc::new(ScriptedFiles::answering([answer]).in_browser().hosted());
        let mut h = harness(Session::with_new(), files);
        h.state_mut().run("slide.new", json!({})).unwrap();
        h.run_steps(2);
        h.key_press_modifiers(Modifiers::COMMAND, Key::W);
        h.run_steps(8);
        assert!(close_prompt_open(&h));
        // The window's own Save stays in the tree behind the prompt, hidden and disabled.
        h.get_by_role(Role::AlertDialog).get_by_role_and_label(Role::Button, "Save").click();
        h.run_steps(4);
        if fail {
            assert_eq!(h.state().session.documents().len(), 1);
            assert!(h.state().session.active().unwrap().is_dirty());
            assert!(close_prompt_open(&h));
            assert!(h.get_by_role(Role::AlertDialog).query_all_by_label_contains(reason).next().is_some(), "the prompt says why");
        } else {
            assert!(h.state().session.documents().is_empty());
            assert!(crate::dialogs::open_keys(&h.ctx).is_empty());
        }
    }
}

#[test]
fn host_save_as_under_the_same_name_returns_to_the_slide() {
    let success = || Picked::Saved { path: "deck.pptx".into(), file_type: None };
    for answer in [Picked::Cancelled, Picked::Failed("the page refused the file".into()), success()] {
        let succeeds = matches!(&answer, Picked::Saved { .. });
        let files = Arc::new(ScriptedFiles::held().in_browser().hosted());
        let mut h = harness(Session::new(), files.clone());
        h.state_mut().start_for_host().unwrap();
        let deck = slideswaraq_engine::cmd::file::save_bytes(&Session::with_new().doc().unwrap().doc, "pptx").unwrap();
        h.state_mut().open_from_host(Some("deck.pptx"), &deck);
        // The page's file arrives between frames: the start screen gives way before File opens again.
        h.run_steps(1);
        h.state_mut().run("app.backstage", json!({"page": "saveAs"})).unwrap();
        h.run_steps(8);
        let original = h.state().backstage.as_ref().unwrap().instance.clone();
        page_button(&h, "Save").click();
        h.run_steps(8);
        assert!(h.state().backstage.as_ref().is_some_and(|view| Arc::ptr_eq(&view.instance, &original)), "a held save keeps its page");
        assert_eq!(files.requests().len(), 1, "later passes do not resubmit the save");
        assert!(files.answer(answer).is_some());
        h.run_steps(4);
        assert_eq!(h.state().backstage.is_none(), succeeds);
        if !succeeds {
            assert!(h.state().backstage.as_ref().is_some_and(|view| Arc::ptr_eq(&view.instance, &original)));
        }
    }

    let files = Arc::new(ScriptedFiles::held().in_browser().hosted());
    let mut h = harness(Session::with_new(), files.clone());
    h.state_mut().run("app.backstage", json!({"page": "saveAs"})).unwrap();
    h.run_steps(8);
    let original = h.state().backstage.as_ref().unwrap().instance.clone();
    page_button(&h, "Save").click();
    h.run_steps(8);
    navigation(&h).get_by_role_and_label(Role::Button, "Back").click();
    h.run_steps(8);
    h.state_mut().run("app.backstage", json!({"page": "saveAs"})).unwrap();
    h.run_steps(8);
    let replacement = h.state().backstage.as_ref().unwrap().instance.clone();
    assert!(!Arc::ptr_eq(&original, &replacement));
    assert!(files.answer(success()).is_some());
    h.run_steps(4);
    assert!(
        h.state().backstage.as_ref().is_some_and(|view| Arc::ptr_eq(&view.instance, &replacement)),
        "an old success cannot close a new File view"
    );
    assert!(h.state().session.active().unwrap().path.is_some(), "the old save still completed");
}

#[test]
fn info_shows_and_edits_the_properties() {
    let mut h = new_app();
    h.state_mut().run("file.properties", json!({"title": "Quarterly", "keywords": "sales"})).unwrap();
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.state_mut().run("slide.hide", json!({})).unwrap();
    h.state_mut().run("app.backstage", json!({"page": "info"})).unwrap();
    h.run_steps(8);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Title").value().as_deref(), Some("Quarterly"));
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Tags").value().as_deref(), Some("sales"));
    assert!(h.query_all_by_label("Not saved yet").next().is_some());
    h.get_by_role_and_label(Role::TextInput, "Author").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Author").type_text("Ada");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(8);
    assert_eq!(h.state().session.active().unwrap().doc.props.author, "Ada");
    assert!(h.state().backstage_open());
}

#[test]
fn info_keeps_a_property_draft_when_another_field_is_clicked() {
    let mut h = new_app();
    h.state_mut().run("app.backstage", json!({"page": "info"})).unwrap();
    h.run_steps(8);
    h.get_by_role_and_label(Role::TextInput, "Author").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Author").type_text("Ada");
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Title").click();
    h.run_steps(4);
    assert_eq!(h.state().session.active().unwrap().doc.props.author, "Ada");
}

#[test]
fn info_saves_a_property_draft_when_save_is_clicked() {
    let dir = temp_dir("info-save");
    let path = dir.join("Draft.pptx");
    let mut session = Session::with_new();
    session.execute("file.saveAs", &json!({"path": path})).unwrap();
    let files = Arc::new(ScriptedFiles::new().with_file(&path, std::fs::read(&path).unwrap()));
    let mut h = harness(session, files.clone());
    h.state_mut().run("app.backstage", json!({"page": "info"})).unwrap();
    h.run_steps(8);
    h.get_by_role_and_label(Role::TextInput, "Author").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Author").type_text("Ada");
    h.run_steps(2);
    navigation(&h).get_by_role_and_label(Role::Button, "Save").click();
    h.run_steps(8);
    let doc = h.state().session.active().unwrap();
    assert_eq!(doc.doc.props.author, "Ada");
    assert!(!doc.is_dirty());
    assert_ne!(files.file(&path).unwrap(), std::fs::read(&path).unwrap(), "saving writes the edited document");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_start_screen_is_file_home() {
    let mut h = harness(Session::new(), Arc::new(ScriptedFiles::new()));
    assert_eq!(page(&h), Some(Page::Home));
    assert!(navigation(&h).query_by_role_and_label(Role::Button, "Back").is_none());
    assert!(navigation(&h).query_by_role_and_label(Role::Button, "Info").is_none());
    assert!(!navigation(&h).query_all_by_role(Role::Button).any(|node| node.is_focused()));
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(page(&h), Some(Page::Home));
    assert!(h.state_mut().run("app.backstage", json!({"page": "print"})).is_err());
    h.state_mut().run("app.backstage", json!({"keyboard": true})).unwrap();
    h.run_steps(8);
    assert!(navigation(&h).get_by_role_and_label(Role::Button, Page::Home.label()).is_focused());
    page_choice(&h, "Blank Presentation").click();
    h.run_steps(8);
    assert_eq!(h.state().session.documents().len(), 1);
    assert!(h.state().backstage.is_none());
}

#[test]
fn start_screen_ignores_text_paste_and_ime_while_file_keys_navigate() {
    let mut h = harness(Session::new(), Arc::new(ScriptedFiles::new()));
    h.state_mut().run("app.backstage", json!({"keyboard": true})).unwrap();
    h.run_steps(8);
    h.input_mut().events.extend([
        egui::Event::Text("x".into()),
        egui::Event::Paste("pasted".into()),
        egui::Event::Ime(egui::ImeEvent::Preedit { text: "あ".into(), active_range_chars: None }),
        egui::Event::Ime(egui::ImeEvent::Commit("あ".into())),
    ]);
    h.key_press(Key::ArrowDown);
    h.run_steps(2);
    assert!(h.state().session.documents().is_empty());
    assert!(h.state().status.is_none());
    assert_eq!(page(&h), Some(Page::New));
    assert!(h.output().platform_output.ime.is_none());
}

#[test]
fn start_screen_ignores_document_shortcuts() {
    let offered = [
        ("app.openDialog", Modifiers::COMMAND, Key::O),
        ("app.palette", Modifiers::COMMAND | Modifiers::SHIFT, Key::P),
        ("app.preferences", Modifiers::COMMAND, Key::Comma),
        ("app.backstage", Modifiers::ALT, Key::F),
    ];
    let document = [("file.save", Key::S), ("insert.hyperlink", Key::K), ("edit.find", Key::F), ("file.close", Key::W)];
    for (command, modifiers, key) in offered.into_iter().chain(document.map(|(command, key)| (command, Modifiers::COMMAND, key))) {
        let files = Arc::new(ScriptedFiles::new());
        let mut h = harness(Session::new(), files.clone());
        h.key_press_modifiers(modifiers, key);
        h.run_steps(8);
        match command {
            "app.openDialog" => assert!(files.requests().iter().any(|request| request.kind == PickKind::Open)),
            "app.palette" => assert!(h.state().palette_open),
            "app.preferences" => assert!(crate::dialogs::open_keys(&h.ctx).iter().any(|key| key == "preferences")),
            "app.backstage" => assert!(navigation(&h).get_by_role_and_label(Role::Button, Page::Home.label()).is_focused()),
            _ => {
                assert!(files.requests().is_empty());
                assert!(crate::dialogs::open_keys(&h.ctx).is_empty());
                assert!(!h.state().palette_open);
                assert!(h.state().status.is_none());
                assert_eq!(page(&h), Some(Page::Home));
            }
        }
        assert!(h.state().session.documents().is_empty());
    }
    let mut h = new_app();
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::W);
    h.run_steps(8);
    assert!(close_prompt_open(&h));
}

#[test]
fn a_file_that_cant_be_opened_says_why() {
    let path = PathBuf::from("/missing/Notes.pptx");
    let reason = FileError::NotFound(path.clone()).to_string();
    let files = Arc::new(ScriptedFiles::answering([Picked::Paths(vec![path])]));
    let mut h = harness(Session::new(), files);
    h.state_mut().run("app.backstage", json!({"page": "open"})).unwrap();
    h.run_steps(2);
    page_choice(&h, "Browse").click();
    wait_for_open(&mut h);
    assert!(h.state().session.documents().is_empty());
    // The page stays, with the reason in the window's notice over it.
    assert!(h.query_by_role_and_label(Role::Group, "File view").is_some(), "the File view stays");
    assert!(h.query_all_by_label_contains(&reason).any(|node| !in_navigation(&node)), "the read failure is visible over the page");
}

#[test]
fn print_previews_pages_and_prints_a_pdf() {
    let mut h = new_app();
    let (printing, jobs) = crate::printing::fake::spooler(&["Office"], |n| Ok(format!("job {n}")));
    h.state_mut().printing = printing;
    for _ in 0..3 {
        h.state_mut().run("slide.new", json!({})).unwrap();
    }
    h.state_mut().run("slide.hide", json!({"index": 1})).unwrap();
    h.key_press_modifiers(Modifiers::COMMAND, Key::P);
    h.run_steps(8);
    assert_eq!(page(&h), Some(Page::Print));
    let caption = |h: &Harness<'_, SlideApp>| {
        h.get_by_role_and_label(Role::Group, "File view")
            .query_all_by_label_contains("Page ")
            .find_map(|node| node.accesskit_node().label().filter(|label| label.contains(" of ")))
            .expect("the page pager's caption")
    };
    let position = |caption: &str| {
        let numbers: Vec<usize> = caption.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        (numbers[0], numbers[1])
    };
    let slides = position(&caption(&h));
    select_option(&mut h, "Print layout", "Handouts (4 slides per page)");
    let handouts = position(&caption(&h));
    assert!(handouts.1 < slides.1, "handouts have fewer pages");
    select_option(&mut h, "Print layout", "Full Page Slides");
    h.get_by_role_and_label(Role::Group, "File view").get_by_role_and_label(Role::CheckBox, "Print Hidden Slides").click();
    h.run_steps(2);
    let including_hidden = position(&caption(&h));
    assert!(including_hidden.1 > slides.1, "including the hidden slide adds a page");
    h.get_by_role_and_label(Role::Button, "Next").click();
    h.run_steps(2);
    let advanced = position(&caption(&h));
    assert!(advanced.0 > including_hidden.0);
    assert_eq!(advanced.1, including_hidden.1, "advancing preserves the page count");
    let range_label = "Slides";
    h.get_by_role_and_label(Role::TextInput, range_label).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, range_label).type_text("9");
    h.run_steps(2);
    assert!(page_button(&h, "Print").accesskit_node().is_disabled());
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, range_label).type_text("1-2");
    h.run_steps(2);
    assert!(!page_button(&h, "Print").accesskit_node().is_disabled());
    page_button(&h, "Print").click();
    h.step();
    assert!(
        !h.output().platform_output.commands.iter().any(|command| matches!(command, egui::OutputCommand::OpenUrl(_))),
        "Print sends to the printer; it opens nothing in another program"
    );
    h.run_steps(4);
    let jobs = jobs.lock().unwrap();
    assert_eq!(jobs.len(), 1, "one job went to the spooler");
    assert!(jobs[0].0.starts_with(b"%PDF"));
    assert_eq!(pdf_pages(&jobs[0].0), 2, "slides 1-2, the hidden one included as the page asks: two pages");
}

/// The pages of a PDF in memory.
fn pdf_pages(bytes: &[u8]) -> usize {
    hayro_syntax::Pdf::new(bytes.to_vec()).expect("a readable PDF").pages().len()
}

/// Opens File › Print with Ctrl+P and waits for the printer list.
fn open_print(h: &mut Harness<'_, SlideApp>) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::P);
    h.run_steps(8);
    assert_eq!(page(h), Some(Page::Print));
}

/// Presses Print and lets the spooler answer.
fn press_print(h: &mut Harness<'_, SlideApp>) {
    page_button(h, "Print").click();
    h.run_steps(4);
}

/// A failed job says so, plainly and at once; nothing claims it was sent; the next job still goes.
#[test]
fn a_refused_print_says_why_and_the_next_one_still_prints() {
    let mut h = new_app();
    let (printing, jobs) = crate::printing::fake::spooler(&["Office"], |n| if n == 1 { Err("The printer is offline.".into()) } else { Ok(format!("job {n}")) });
    h.state_mut().printing = printing;
    open_print(&mut h);
    press_print(&mut h);
    assert_eq!(h.query_all_by_label_contains("The printer is offline.").count(), 1, "the spooler's reason is shown, once");
    assert!(h.state().fresh_status().is_none_or(|status| !status.contains("Sent to the printer")), "no success line for a refused job");
    assert_eq!(h.state().printing.accepted, 0);
    press_print(&mut h);
    assert_eq!(jobs.lock().unwrap().len(), 2, "the second press sent a second job");
    assert_eq!(h.state().printing.accepted, 1);
    assert_eq!(h.state().fresh_status(), Some("Sent to the printer."));
}

/// A job stopped before it reached the spooler is reported as cancelled, never as sent, and Cancel
/// with nothing running does nothing.
#[test]
fn a_cancelled_print_says_nothing_was_sent() {
    let mut h = new_app();
    let (printing, _) = crate::printing::fake::spooler(&["Office"], |_| {
        Err("the print job was cancelled before anything was sent to the printer".into())
    });
    h.state_mut().printing = printing;
    assert_eq!(h.state_mut().printing.cancel(), Err(String::new()), "nothing is running");
    open_print(&mut h);
    press_print(&mut h);
    // Said once, under the printer controls: the 0.20.17 exe check also showed it in a notice.
    assert_eq!(h.query_all_by_label_contains("Printing was cancelled. Nothing was sent to the printer.").count(), 1);
    assert!(h.state().fresh_status().is_none_or(|status| !status.contains("Sent to the printer")));
    assert_eq!(h.state().printing.accepted, 0);
}

/// No printer installed: the page says so and Print is off; nothing opens instead.
#[test]
fn with_no_printer_print_is_off_and_the_page_says_so() {
    let mut h = new_app();
    let (printing, jobs) = crate::printing::fake::spooler(&[], |_| Ok(String::new()));
    h.state_mut().printing = printing;
    open_print(&mut h);
    assert!(page_button(&h, "Print").accesskit_node().is_disabled());
    assert!(h.query_all_by_label_contains("No printer is installed").next().is_some());
    assert!(!page_button(&h, "Save as PDF").accesskit_node().is_disabled(), "Save as PDF stays");
    let refused = h.state_mut().run("app.print", json!({})).unwrap_err();
    assert!(refused.contains("No printer is installed"), "{refused}");
    assert!(jobs.lock().unwrap().is_empty());
}

/// Ctrl+P opens Print with an Arabic keyboard layout too: egui reports the key at P's place, and
/// the shortcut follows the physical key, so the Arabic letter on it does not matter.
#[test]
fn ctrl_p_opens_print_with_an_arabic_layout() {
    let mut h = new_app();
    let (printing, _) = crate::printing::fake::spooler(&["Office"], |n| Ok(format!("job {n}")));
    h.state_mut().printing = printing;
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::Key { key: Key::P, physical_key: Some(Key::P), pressed, repeat: false, modifiers: Modifiers::COMMAND });
    }
    h.run_steps(8);
    assert_eq!(page(&h), Some(Page::Print), "Ctrl + the key that types ح on an Arabic layout");
}

/// The settings travel with the job: the copies, two-sided and grayscale chosen on the page.
#[test]
fn the_print_job_carries_the_chosen_copies() {
    let mut h = new_app();
    let (printing, jobs) = crate::printing::fake::spooler(&["Office", "Upstairs"], |n| Ok(format!("job {n}")));
    h.state_mut().printing = printing;
    open_print(&mut h);
    h.state_mut().printing.state.settings.copies = 3;
    h.state_mut().printing.state.settings.grayscale = true;
    press_print(&mut h);
    let jobs = jobs.lock().unwrap();
    assert_eq!(jobs.len(), 1);
    let job = crate::printing::job(&jobs[0].1);
    assert_eq!((job.copies, job.grayscale, job.printer.as_deref()), (3, true, Some("Office")), "the default printer, three copies, in grey");
}

/// Design gate rule 14, the basics every release proves: a .pptx opens, an edit and its undo land, Save writes it,
/// it reopens with the edit, Export writes a PDF, and File › Print sends the printer one page per slide, twice in one
/// session. The spooler here is a stand-in; the Windows build's print check sends the same jobs to a real one.
#[test]
fn release_basics_open_edit_save_reopen_undo_export_and_print() {
    let pages = |path: &Path| hayro_syntax::Pdf::new(std::fs::read(path).unwrap()).expect("a readable PDF").pages().len();
    let dir = temp_dir("basics");
    let source = dir.join("basics.pptx");
    let mut made = Session::with_new();
    while made.doc().unwrap().doc.slides.len() < 3 {
        made.execute("slide.new", &json!({})).unwrap();
    }
    std::fs::write(&source, slideswaraq_engine::cmd::file::save_bytes(&made.doc().unwrap().doc, "pptx").unwrap()).unwrap();
    let source = source.to_string_lossy().to_string();

    let mut h = new_app();
    let (printing, jobs) = crate::printing::fake::spooler(&["Office"], |n| Ok(format!("job {n}")));
    h.state_mut().printing = printing;
    let slides = |h: &Harness<'_, SlideApp>| h.state().session.active().map_or(0, |d| d.doc.slides.len());
    h.state_mut().session.execute("file.open", &json!({"path": source})).unwrap();
    h.run_steps(2);
    assert_eq!(slides(&h), 3, "open");
    h.state_mut().run("slide.new", json!({})).unwrap();
    assert_eq!(slides(&h), 4, "edit");
    h.state_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(slides(&h), 3, "undo");
    h.state_mut().run("slide.new", json!({})).unwrap();
    h.state_mut().session.execute("file.save", &json!({})).unwrap();
    assert!(!h.state().session.active().unwrap().is_dirty(), "save");
    let mut again = Session::new();
    again.execute("file.open", &json!({"path": source})).unwrap();
    assert_eq!(again.doc().unwrap().doc.slides.len(), 4, "reopen keeps the edit");

    let exported = dir.join("basics.pdf");
    h.state_mut().run("file.export", json!({"path": exported.to_string_lossy(), "format": "pdf"})).unwrap();
    assert_eq!(pages(&exported), 4, "export: one page per slide");

    h.run_steps(2);
    open_print(&mut h);
    press_print(&mut h);
    press_print(&mut h);
    let jobs = jobs.lock().unwrap();
    assert_eq!(jobs.len(), 2, "a second print in the same session goes as the first did");
    for (pdf, _) in jobs.iter() {
        assert_eq!(pdf_pages(pdf), 4, "print: one page per slide");
    }
    assert_eq!(h.state().printing.accepted, 2);
}

#[test]
fn print_slides_follow_the_settings() {
    let mut s = Session::with_new();
    for _ in 0..4 {
        s.execute("slide.new", &json!({})).unwrap();
    }
    s.execute("slide.hide", &json!({"index": 2})).unwrap();
    let doc = s.doc().unwrap().doc.clone();
    let mut bs = Backstage::new(Page::Print, (1, Some(0)));
    assert_eq!(print_slides(&doc, &bs, 0).unwrap(), vec![0, 1, 3, 4]);
    bs.print_hidden = true;
    assert_eq!(print_slides(&doc, &bs, 0).unwrap().len(), 5);
    bs.print_scope = PrintScope::Current;
    assert_eq!(print_slides(&doc, &bs, 2).unwrap(), vec![2], "the current slide prints even when hidden");
    bs.print_scope = PrintScope::Custom;
    bs.print_range = "2-4".into();
    bs.print_hidden = false;
    assert_eq!(print_slides(&doc, &bs, 0).unwrap(), vec![1, 3]);
    bs.print_layout = "h6";
    assert_eq!(print_params(&bs, &[1, 3])["perPage"], 6);
    assert_eq!(print_params(&bs, &[1, 3])["layout"], "handouts");
    assert_eq!(print_params(&bs, &[1])["paper"], "letter");
    assert_eq!(print_page_size(&bs, &doc), (612.0, 792.0));
    bs.print_paper = "a4";
    bs.print_landscape = true;
    assert_eq!(print_params(&bs, &[1])["orientation"], "landscape");
    let (w, h) = print_page_size(&bs, &doc);
    assert!((w - 841.89).abs() < 0.01 && (h - 595.28).abs() < 0.01);
    bs.print_layout = "slides";
    assert_eq!(print_page_size(&bs, &doc), (doc.slide_size.width as f32, doc.slide_size.height as f32), "slides print slide-shaped");
}

/// Design gate rule 14 on the Windows build machine: File › Print's own Print button, on the real system spooler, to
/// the "Microsoft Print To PDF" printer whose port is a file (ci/print-check/setup-file-printer.ps1 names it in
/// `WARAQ_CI_PRINTER` and its file in `WARAQ_CI_PRINT_FILE`). Each case is pressed on the Print page and the file the
/// printer wrote is kept beside the job as sent; `WARAQ_PRINT_MANIFEST` lists them for ci/print-check/check-pdf.py,
/// which checks page count, paper and orientation, no blank page, Arabic as text in the job and the printed pages'
/// likeness to it. Every case is printed in one session, so the second and later prints are proven as well.
///
/// It proves the program's print path and the spooler; not the exe's window, a physical printer's driver, or a
/// network queue.
#[test]
#[ignore = "the release print check; run by the Windows build job with a file printer"]
fn release_print_check_on_the_system_spooler() {
    assert!(
        slideswaraq_fonts::WARAQ_FONTS.iter().any(|font| font.scripts.contains(&"Arab") || font.family.contains("Arabic")),
        "built without the Arabic faces: set WARAQ_FONTS_DIR (and WARAQ_FONTS_REQUIRED=1) as the release build does"
    );
    let printer = std::env::var("WARAQ_CI_PRINTER").expect("WARAQ_CI_PRINTER: run ci/print-check/setup-file-printer.ps1 first");
    let out = std::env::var("WARAQ_CI_PRINT_FILE").expect("WARAQ_CI_PRINT_FILE");
    let dir = temp_dir("print-check");

    // An Arabic deck: right-to-left text on every slide, a chart, a picture, and one hidden slide.
    let mut deck = Session::with_new();
    while deck.doc().unwrap().doc.slides.len() < 5 {
        deck.execute("slide.new", &json!({})).unwrap();
    }
    for i in 0..5 {
        deck.execute("slide.go", &json!({"index": i})).unwrap();
        let text = format!("عروض ورق: مرحباً بالعالم، الشريحة {}\nالطباعة بالعربية متصلة الحروف", i + 1);
        deck.execute("insert.textBox", &json!({"rect": [60.0, 40.0, 840.0, 200.0], "text": text})).unwrap();
        // Large enough to stay readable as a handout thumbnail, six to a page.
        deck.execute("format.size", &json!({"size": 40})).unwrap();
    }
    deck.execute("slide.go", &json!({"index": 1})).unwrap();
    deck.execute(
        "insert.chart",
        &json!({"type": "column", "rect": [120.0, 260.0, 600.0, 260.0], "categories": ["الربع الأول", "الربع الثاني", "الربع الثالث"], "series": [{"name": "المبيعات", "values": [3.0, 5.0, 4.0]}]}),
    )
    .unwrap();
    let png = deck.execute("file.render", &json!({"slide": 0, "scale": 0.5})).unwrap()["png"].as_str().unwrap().to_string();
    deck.execute("slide.go", &json!({"index": 2})).unwrap();
    deck.execute("insert.picture", &json!({"data": png, "name": "picture.png", "rect": [200.0, 260.0, 480.0, 260.0]})).unwrap();
    deck.execute("slide.hide", &json!({"index": 3})).unwrap();
    let arabic = dir.join("arabic.pptx");
    std::fs::write(&arabic, slideswaraq_engine::cmd::file::save_bytes(&deck.doc().unwrap().doc, "pptx").unwrap()).unwrap();
    let size = deck.doc().unwrap().doc.slide_size;
    let slide = [size.width, size.height];
    // One slide, and a hundred.
    let one = dir.join("one.pptx");
    let mut single = Session::with_new();
    single.execute("insert.textBox", &json!({"rect": [60.0, 60.0, 840.0, 200.0], "text": "شريحة واحدة فقط في هذا العرض\nالطباعة بالعربية متصلة الحروف"})).unwrap();
    single.execute("format.size", &json!({"size": 40})).unwrap();
    std::fs::write(&one, slideswaraq_engine::cmd::file::save_bytes(&single.doc().unwrap().doc, "pptx").unwrap()).unwrap();
    let hundred = dir.join("hundred.pptx");
    let mut many = Session::with_new();
    while many.doc().unwrap().doc.slides.len() < 100 {
        many.execute("slide.new", &json!({})).unwrap();
    }
    for i in 0..100 {
        many.execute("slide.go", &json!({"index": i})).unwrap();
        many.execute("insert.textBox", &json!({"rect": [60.0, 60.0, 840.0, 200.0], "text": format!("الشريحة رقم {} من مئة\nالطباعة بالعربية متصلة الحروف", i + 1)})).unwrap();
        many.execute("format.size", &json!({"size": 40})).unwrap();
    }
    std::fs::write(&hundred, slideswaraq_engine::cmd::file::save_bytes(&many.doc().unwrap().doc, "pptx").unwrap()).unwrap();

    let mut h = new_app();
    h.state_mut().printing = crate::printing::Printing::system();
    let a4 = |landscape: bool| {
        let (w, h) = slideswaraq_engine::cmd::file::paper_size("a4", landscape).unwrap();
        [w, h]
    };
    struct Case {
        label: &'static str,
        file: PathBuf,
        scope: PrintScope,
        range: &'static str,
        layout: &'static str,
        hidden: bool,
        landscape: bool,
        pages: usize,
        size: Option<[f64; 2]>,
    }
    let case = |label, file: &PathBuf, scope, range, layout, hidden, landscape, pages, size| Case {
        label,
        file: file.clone(),
        scope,
        range,
        layout,
        hidden,
        landscape,
        pages,
        size,
    };
    let cases = [
        case("all slides, hidden left out", &arabic, PrintScope::All, "", "slides", false, false, 4, Some(slide)),
        case("all slides, hidden printed", &arabic, PrintScope::All, "", "slides", true, false, 5, Some(slide)),
        case("range 2-3", &arabic, PrintScope::Custom, "2-3", "slides", false, false, 2, Some(slide)),
        case("current slide", &arabic, PrintScope::Current, "", "slides", false, false, 1, Some(slide)),
        case("notes pages, A4 portrait", &arabic, PrintScope::All, "", "notes", false, false, 4, Some(a4(false))),
        case("handouts, 6 per page, A4 landscape", &arabic, PrintScope::All, "", "h6", false, true, 1, Some(a4(true))),
        case("a one-slide deck", &one, PrintScope::All, "", "slides", false, false, 1, Some(slide)),
        case("a hundred-slide deck", &hundred, PrintScope::All, "", "slides", false, false, 100, Some(slide)),
    ];

    let mut manifest = Vec::new();
    let exported = dir.join("export.pdf");
    let mut opened = None;
    for (n, case) in cases.iter().enumerate() {
        if opened.as_ref() != Some(&case.file) {
            h.state_mut().backstage = None;
            h.state_mut().session.execute("file.open", &json!({"path": case.file.to_string_lossy()})).unwrap();
            h.run_steps(2);
            opened = Some(case.file.clone());
            if n == 0 {
                h.state_mut().run("file.export", json!({"path": exported.to_string_lossy(), "format": "pdf"})).unwrap();
                manifest.push(json!({"label": "export (the program's own PDF)", "file": exported.to_string_lossy(), "pages": 4, "page_size": slide, "arabic": true}));
            }
            open_print(&mut h);
            let printer_listed = (0..300).any(|_| {
                h.run_steps(1);
                std::thread::sleep(std::time::Duration::from_millis(100));
                h.state().printing.state.printers.iter().any(|p| p.name == printer)
            });
            assert!(printer_listed, "the spooler lists {printer}: {:?}", h.state().printing.state.printers);
            h.state_mut().printing.state.settings.destination = crate::printing::Destination::Printer(printer.clone());
        }
        let current = 1.min(h.state().session.active().unwrap().doc.slides.len() - 1);
        h.state_mut().run("slide.go", json!({"index": current})).unwrap();
        {
            let bs = h.state_mut().backstage.as_mut().expect("the Print page is open");
            bs.print_scope = case.scope;
            bs.print_range = case.range.into();
            bs.print_layout = case.layout;
            bs.print_hidden = case.hidden;
            bs.print_paper = "a4";
            bs.print_landscape = case.landscape;
        }
        h.run_steps(2);
        let _ = std::fs::remove_file(&out);
        let before = h.state().printing.accepted;
        page_button(&h, "Print").click();
        let answered = (0..1800).any(|_| {
            h.run_steps(1);
            std::thread::sleep(std::time::Duration::from_millis(100));
            h.state().printing.accepted > before || h.state().printing.state.message.as_ref().is_some_and(|m| matches!(m, crate::printing::Feedback::Failed(_) | crate::printing::Feedback::WorkerStopped))
        });
        assert!(answered, "{}: the spooler gave no answer in 3 minutes", case.label);
        assert_eq!(h.state().printing.accepted, before + 1, "{}: the spooler accepted the job ({:?})", case.label, h.state().printing.state.message);
        let sent = h.state().printing.last_sent.clone().expect("the job as sent");
        assert_eq!(pdf_pages(&sent), case.pages, "{}: the pages laid out", case.label);
        let printed = wait_for_finished_pdf(Path::new(&out), case.label);
        println!("PRINT: {}: sent {} pages, {} came back from {printer}", case.label, case.pages, pdf_pages(&printed));
        let source = dir.join(format!("sent-{n}.pdf"));
        std::fs::write(&source, &sent).unwrap();
        let kept = dir.join(format!("printed-{n}.pdf"));
        std::fs::write(&kept, &printed).unwrap();
        let arabic_text = true;
        let mut sent_entry = json!({"label": format!("{} (sent)", case.label), "file": source.to_string_lossy(), "pages": case.pages, "arabic": arabic_text});
        let mut printed_entry = json!({"label": case.label, "file": kept.to_string_lossy(), "pages": case.pages, "arabic": arabic_text, "source": source.to_string_lossy()});
        if let Some(size) = case.size {
            sent_entry["page_size"] = json!(size);
            // Paper pages (notes, handouts) print on that paper. A slide-sized page is fitted by the
            // driver to the printer's own paper, turned to the slide's orientation: on the build
            // machine that is Letter (its default), landscape for these landscape slides.
            printed_entry["page_size"] = if case.layout == "slides" { json!(LETTER_LANDSCAPE) } else { json!(size) };
        }
        manifest.push(sent_entry);
        manifest.push(printed_entry);
    }

    // Copies: the job asks the driver for two; what a file printer makes of that is reported, not assumed.
    h.state_mut().printing.state.settings.copies = 2;
    {
        let bs = h.state_mut().backstage.as_mut().unwrap();
        bs.print_scope = PrintScope::Current;
    }
    h.run_steps(2);
    let _ = std::fs::remove_file(&out);
    let before = h.state().printing.accepted;
    page_button(&h, "Print").click();
    let answered = (0..1800).any(|_| {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(100));
        h.state().printing.accepted > before
    });
    assert!(answered, "two copies: the spooler accepted the job ({:?})", h.state().printing.state.message);
    let printed = wait_for_finished_pdf(Path::new(&out), "two copies");
    println!("PRINT: two copies of one page asked; the file printer wrote {} pages", pdf_pages(&printed));

    if let Ok(path) = std::env::var("WARAQ_PRINT_MANIFEST") {
        std::fs::write(&path, serde_json::to_string_pretty(&json!({"entries": manifest})).unwrap()).unwrap();
        println!("PRINT: manifest written to {path}");
    }
}

/// US Letter, landscape, in points: the build machine's default paper.
const LETTER_LANDSCAPE: [f64; 2] = [792.0, 612.0];

/// The PDF a file printer finished writing at `out`: its size has settled and it ends with `%%EOF`.
fn wait_for_finished_pdf(out: &Path, label: &str) -> Vec<u8> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
    let mut last = 0;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let len = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
        if len > 0
            && len == last
            && let Ok(file) = std::fs::read(out)
        {
            let end = file.iter().rposition(|b| !b.is_ascii_whitespace()).map_or(0, |i| i + 1);
            if file[..end].ends_with(b"%%EOF") {
                assert!(file.starts_with(b"%PDF-"), "{label}: the printer's file is a PDF");
                return file;
            }
        }
        last = len;
        assert!(std::time::Instant::now() < deadline, "{label}: the printer wrote no finished file at {} in 5 minutes ({len} bytes)", out.display());
    }
}
