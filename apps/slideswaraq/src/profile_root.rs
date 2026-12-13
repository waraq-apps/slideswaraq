//! SlidesWaraq's nightly profile specification and extra forbidden-root fence for `waraq-nightly`.

use std::ffi::OsString;
use std::path::PathBuf;

use waraq_nightly::AppProfileSpec;

/// Canonical application identifier for SlidesWaraq nightly profile isolation.
pub const APP_ID: &str = "slideswaraq";

const STABLE_DIR_NAMES: &[&str] = &["SlidesWaraq", "slideswaraq"];
const FOLDER_ONLY_ENTRIES: &[&str] = &["Recovery", "Dictionaries", crate::LOG_DIR];

/// Builds SlidesWaraq's [`AppProfileSpec`] for `waraq-nightly`, preserving SlidesWaraq's exact
/// stable directory names, portable markers, folder-only entries, and OS-specific extra
/// forbidden roots.
pub fn spec() -> AppProfileSpec {
    spec_with(|k| std::env::var_os(k))
}

fn spec_with(env: impl Fn(&str) -> Option<OsString>) -> AppProfileSpec {
    AppProfileSpec {
        app_id: APP_ID,
        display_name: "SlidesWaraq",
        stable_dir_names: STABLE_DIR_NAMES,
        stable_package_id: "com.waraqapps.slideswaraq",
        nightly_package_id: "com.waraqapps.slideswaraq.nightly",
        profile_root_env: None,
        forbidden_env_vars: &[],
        portable_markers: &crate::app_dirs::PORTABLE_MARKERS,
        folder_only_entries: FOLDER_ONLY_ENTRIES,
        extra_forbidden_roots: extra_forbidden_roots(env),
    }
}

#[cfg(any(unix, target_os = "windows"))]
fn non_empty_abs(env: &impl Fn(&str) -> Option<OsString>, key: &str) -> Option<PathBuf> {
    let value = env(key)?;
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    path.is_absolute().then_some(path)
}

fn extra_forbidden_roots(env: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let mut roots = Vec::new();
        // The MSI's default per-user and per-machine folders (install-policy.wxi).
        if let Some(local) = non_empty_abs(&env, "LOCALAPPDATA") {
            roots.push(local.join("Programs").join("Waraq").join("SlidesWaraq"));
        }
        for key in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(base) = non_empty_abs(&env, key) {
                roots.push(base.join("Waraq").join("SlidesWaraq"));
            }
        }
        roots
    }
    #[cfg(target_os = "macos")]
    {
        let mut roots = vec![PathBuf::from("/Applications/SlidesWaraq.app")];
        if let Some(home) = non_empty_abs(&env, "HOME") {
            let library = home.join("Library");
            roots.push(library.join("Preferences/com.waraqapps.slideswaraq.plist"));
            roots.push(library.join("Saved Application State/com.waraqapps.slideswaraq.savedState"));
            roots.push(home.join("Applications/SlidesWaraq.app"));
        }
        roots
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let mut roots = vec![PathBuf::from("/usr/bin/slideswaraq"), PathBuf::from("/usr/local/bin/slideswaraq"), PathBuf::from("/opt/slideswaraq")];
        // The stable Flatpak keeps its data in its own per-app folder.
        if let Some(home) = non_empty_abs(&env, "HOME") {
            roots.push(home.join(".var/app/com.waraqapps.slideswaraq"));
        }
        roots
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        let _ = env;
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};

    use waraq_nightly::{ProfileError, validate_and_prepare_root};

    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = loop {
                let candidate = std::env::temp_dir().join(format!(
                    "slideswaraq-profile-spec-{label}-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match std::fs::create_dir(&candidate) {
                    Ok(()) => break std::fs::canonicalize(candidate).unwrap(),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("cannot create temp dir: {error}"),
                }
            };
            Self(root)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn spec_preserves_slideswaraq_isolation_constants() {
        let s = spec();
        assert_eq!(s.app_id, "slideswaraq");
        assert_eq!(s.display_name, "SlidesWaraq");
        assert_eq!(s.stable_dir_names, &["SlidesWaraq", "slideswaraq"]);
        assert_eq!(s.stable_package_id, "com.waraqapps.slideswaraq");
        assert_eq!(s.nightly_package_id, "com.waraqapps.slideswaraq.nightly");
        assert_eq!(s.profile_root_env, None);
        assert!(s.forbidden_env_vars.is_empty());
        assert_eq!(s.portable_markers, &["portable.txt"]);
        assert_eq!(s.folder_only_entries, &["Recovery", "Dictionaries", "logs"]);
    }

    #[test]
    fn extra_forbidden_roots_cover_platform_install_and_stable_paths() {
        let mut env = BTreeMap::<String, OsString>::new();
        if cfg!(target_os = "windows") {
            env.insert("LOCALAPPDATA".into(), r"C:\Users\me\AppData\Local".into());
            env.insert("ProgramFiles".into(), r"C:\Program Files".into());
        } else {
            env.insert("HOME".into(), "/home/me".into());
        }
        let roots = extra_forbidden_roots(|key| env.get(key).cloned());
        #[cfg(target_os = "windows")]
        {
            assert!(roots.contains(&PathBuf::from(r"C:\Users\me\AppData\Local\Programs\Waraq\SlidesWaraq")));
            assert!(roots.contains(&PathBuf::from(r"C:\Program Files\Waraq\SlidesWaraq")));
        }
        #[cfg(target_os = "macos")]
        {
            assert!(roots.contains(&PathBuf::from("/Applications/SlidesWaraq.app")));
            assert!(roots.contains(&PathBuf::from("/home/me/Applications/SlidesWaraq.app")));
            assert!(roots.contains(&PathBuf::from("/home/me/Library/Preferences/com.waraqapps.slideswaraq.plist")));
            assert!(roots.contains(&PathBuf::from("/home/me/Library/Saved Application State/com.waraqapps.slideswaraq.savedState")));
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            assert!(roots.contains(&PathBuf::from("/usr/bin/slideswaraq")));
            assert!(roots.contains(&PathBuf::from("/usr/local/bin/slideswaraq")));
            assert!(roots.contains(&PathBuf::from("/opt/slideswaraq")));
            assert!(roots.contains(&PathBuf::from("/home/me/.var/app/com.waraqapps.slideswaraq")));
        }
    }

    #[test]
    fn valid_profile_root_reopens_and_enforces_folder_only_entries() {
        let tmp = TempDir::new("reopen");
        let profile = tmp.path().join("nightly-profile");
        let s = spec();

        let prepared = validate_and_prepare_root(&profile, &s).unwrap();
        assert_eq!(prepared, profile);

        for file_name in ["ui.json", "prefs.json", "nightly-session.lock", "nightly-session.json"] {
            std::fs::write(prepared.join(file_name), b"saved profile data").unwrap();
        }
        for dir_name in FOLDER_ONLY_ENTRIES {
            std::fs::create_dir(prepared.join(dir_name)).unwrap();
        }
        assert_eq!(validate_and_prepare_root(&profile, &s).unwrap(), prepared);
        for name in ["ui.json", "prefs.json", "nightly-session.lock", "nightly-session.json"] {
            assert_eq!(std::fs::read(prepared.join(name)).unwrap(), b"saved profile data", "{name} changed when reopening");
        }

        for dir_name in FOLDER_ONLY_ENTRIES {
            let entry = prepared.join(dir_name);
            std::fs::remove_dir(&entry).unwrap();
            std::fs::write(&entry, b"not a directory").unwrap();
            assert!(matches!(validate_and_prepare_root(&profile, &s), Err(ProfileError::ExpectedDirectoryEntry(_))));
            std::fs::remove_file(&entry).unwrap();
            std::fs::create_dir(&entry).unwrap();
        }
    }

    #[test]
    fn a_non_directory_profile_stops_startup_without_installing_a_profile() {
        let temp = TempDir::new("invalid-root");
        let root = temp.path().join("ordinary-file");
        std::fs::write(&root, b"existing file").unwrap();
        let argv = waraq_nightly::launch_arguments(&root, &[]);
        assert!(waraq_nightly::current().is_none());
        let result = crate::launch_profile::prepare(waraq_nightly::BuildFlavor::NightlyV1, argv);
        assert!(matches!(result, Err(ProfileError::NotADirectory(_))));
        assert!(waraq_nightly::current().is_none());
        assert_eq!(std::fs::read(root).unwrap(), b"existing file");
    }

    #[test]
    fn relative_and_traversal_profile_roots_are_refused() {
        let tmp = TempDir::new("lexical");
        let s = spec();
        assert!(matches!(validate_and_prepare_root(Path::new("relative/nightly"), &s), Err(ProfileError::RelativeProfileRoot(_))));
        assert!(matches!(validate_and_prepare_root(&tmp.path().join("nightly/../escape"), &s), Err(ProfileError::ParentTraversalInProfileRoot(_))));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_inside_profile_root_is_refused() {
        let tmp = TempDir::new("symlink");
        let outside = tmp.path().join("outside");
        let profile = tmp.path().join("nightly-profile");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&profile).unwrap();
        std::os::unix::fs::symlink(&outside, profile.join("Recovery")).unwrap();

        let s = spec();
        assert!(matches!(validate_and_prepare_root(&profile, &s), Err(ProfileError::SymlinkEntry(_))));
    }
}
