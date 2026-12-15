//! Bake the contributor credits into the binary as static Rust tables, and embed the waraq-i18n
//! interface catalogs. Nothing is read at run time.
//!
//! - contributors/contributors.json: commit stats per GitHub username, with a mark for whose
//!   people.toml entry is verified.
//! - contributors/people.toml: the names people chose for themselves. A name is used only when the
//!   JSON says the entry was verified (`people_entry`).
//!
//! A missing or malformed file gives empty tables (or no names) and a warning.
//!
//! - `WARAQ_I18N_DIR`, a waraq-i18n checkout (waraq-apps/waraq-i18n, at the SHA in
//!   `waraq-i18n.rev`): `waraq_i18n.rs` holds `WARAQ_I18N`, one (locale, shared catalog, SlidesWaraq
//!   catalog) entry per locale that has a `slideswaraq.tsv`. Unset, or not a checkout (a warning),
//!   it is empty and the interface is English only; with `WARAQ_I18N_REQUIRED=1` (releases) that
//!   is an error instead. Recipe: waraq-i18n's `docs/integration.md`.

use std::fmt::Write as _;

use serde_json::Value;

fn main() {
    // The compiled channel and the version the binary was built as. The desktop crate's build
    // script reads the same two variables, so the About dialog, the window name and the version
    // query agree in one build.
    println!("cargo::rerun-if-env-changed=SLIDESWARAQ_BUILD_CHANNEL");
    println!("cargo::rerun-if-env-changed=SLIDESWARAQ_VERSION");
    println!("cargo::rustc-check-cfg=cfg(slideswaraq_nightly_v1)");
    let nightly = match std::env::var("SLIDESWARAQ_BUILD_CHANNEL").as_deref() {
        Ok("nightly-v1") => {
            println!("cargo::rustc-cfg=slideswaraq_nightly_v1");
            true
        }
        Ok("stable" | "") | Err(std::env::VarError::NotPresent) => false,
        _ => {
            println!("cargo::error=unsupported SLIDESWARAQ_BUILD_CHANNEL (expected stable or nightly-v1)");
            std::process::exit(1);
        }
    };
    let version = if nightly {
        match std::env::var("SLIDESWARAQ_VERSION") {
            Ok(version) if version.contains("-nightly.") => version,
            _ => {
                println!("cargo::error=nightly-v1 requires an explicit SLIDESWARAQ_VERSION feed identity");
                std::process::exit(1);
            }
        }
    } else {
        std::env::var("CARGO_PKG_VERSION").unwrap_or_default()
    };
    println!("cargo::rustc-env=SLIDESWARAQ_BUILT_VERSION={version}");

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contributors");
    let json = read(&dir.join("contributors.json"), "the About window shows no contributors", |t| {
        serde_json::from_str::<Value>(t).map_err(|e| e.to_string())
    })
    .unwrap_or(Value::Null);
    let people = read(&dir.join("people.toml"), "contributors are shown by username only", |t| t.parse::<toml::Table>().map_err(|e| e.to_string()))
        .unwrap_or_default();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("credits.rs");
    if let Err(e) = std::fs::write(&out, generate(&json, &people)) {
        println!("cargo::warning=writing {}: {e}", out.display());
    }
    let out = out.with_file_name("waraq_i18n.rs");
    if let Err(e) = std::fs::write(&out, waraq_i18n()) {
        println!("cargo::error=writing {}: {e}", out.display());
    }
}

/// The catalog this app reads in each locale: `locales/<locale>/deckwaraq.tsv`.
const APP_CATALOG: &str = "deckwaraq.tsv";

/// The shared catalogs name the app by its library name: write a copy under this app's name.
fn branded(source: &std::path::Path, code: &str, file: &str) -> std::path::PathBuf {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join(format!("i18n-{code}-{file}"));
    let written = std::fs::read_to_string(source).and_then(|t| std::fs::write(&out, overlaid(&t.replace("DeckWaraq", "SlidesWaraq"), code, file)));
    if let Err(e) = written {
        println!("cargo::error=copying {}: {e}", source.display());
    }
    out
}

/// The app catalog with this app's own rows (`i18n/<code>.tsv`) in place of waraq-i18n rows of the same
/// context and source text, so a string can be fixed here before waraq-i18n has it.
fn overlaid(text: &str, code: &str, file: &str) -> String {
    if file != APP_CATALOG {
        return text.to_string();
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n").join(format!("{code}.tsv"));
    println!("cargo::rerun-if-changed={}", path.display());
    let Ok(own) = std::fs::read_to_string(&path) else { return text.to_string() };
    let rows: Vec<&str> = own.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let key = |line: &str| -> String { line.splitn(3, '\t').take(2).collect::<Vec<_>>().join("\t") };
    let own_keys: std::collections::HashSet<String> = rows.iter().map(|l| key(l)).collect();
    let mut out = String::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() || !own_keys.contains(&key(line.trim_end_matches('\r'))) {
            out.push_str(line);
            out.push('\n');
        }
    }
    for row in rows {
        out.push_str(row);
        out.push('\n');
    }
    out
}

/// `WARAQ_I18N` from `WARAQ_I18N_DIR`: the `Embedded` list the waraq-i18n crate reads.
fn waraq_i18n() -> String {
    println!("cargo::rerun-if-env-changed=WARAQ_I18N_DIR");
    println!("cargo::rerun-if-env-changed=WARAQ_I18N_REQUIRED");
    let required = std::env::var("WARAQ_I18N_REQUIRED").is_ok_and(|v| v.trim() == "1");
    let entries = match std::env::var_os("WARAQ_I18N_DIR").filter(|d| !d.is_empty()) {
        // Not canonicalized: on Windows that gives `\\?\C:\…`, which `include_str!` can't read.
        Some(dir) => match locales(&std::path::PathBuf::from(dir).join("locales")) {
            Ok(entries) => entries,
            Err(e) => {
                let level = if required { "error" } else { "warning" };
                println!("cargo::{level}=WARAQ_I18N_DIR: {e}; the interface is English only");
                Vec::new()
            }
        },
        None => {
            if required {
                println!("cargo::error=WARAQ_I18N_REQUIRED=1 but WARAQ_I18N_DIR is unset: a release must embed the translations");
            }
            Vec::new()
        }
    };
    let mut o = String::from("/// (locale, shared catalog, SlidesWaraq's catalog), one entry per locale; `\"\"` for a missing file.\n");
    o.push_str("pub static WARAQ_I18N: &waraq_i18n::Embedded = &[\n");
    for (code, shared, app) in entries {
        // `{:?}` escapes the path (Windows backslashes) as a Rust string literal.
        let app = branded(&app, &code, APP_CATALOG);
        let shared = shared.map(|p| branded(&p, &code, "common.tsv"));
        let shared = shared.map_or_else(|| "\"\"".to_string(), |p| format!("include_str!({p:?})"));
        let _ = writeln!(o, "    ({code:?}, {shared}, include_str!({app:?})),");
    }
    o.push_str("];\n");
    o
}

/// A locale's code, its `common.tsv` if any, and its app catalog.
type Locale = (String, Option<std::path::PathBuf>, std::path::PathBuf);

/// Every locale under `dir` with this app's catalog, by code: (code, its `common.tsv` if any, its
/// app catalog). An error when `dir` isn't a waraq-i18n `locales/` directory.
fn locales(dir: &std::path::Path) -> Result<Vec<Locale>, String> {
    // Build scripts run in the crate's directory and `include_str!` resolves against `OUT_DIR`, so
    // a relative path would mean two different places.
    if !dir.is_absolute() {
        return Err(format!("{} is not an absolute path", dir.display()));
    }
    // Track even a missing directory: a later checkout must replace the English-only output.
    println!("cargo::rerun-if-changed={}", dir.display());
    let list = std::fs::read_dir(dir).map_err(|e| format!("{} is not a waraq-i18n checkout ({e})", dir.display()))?;
    let mut out = Vec::new();
    for entry in list.flatten() {
        let path = entry.path();
        let Some(code) = path.file_name().and_then(std::ffi::OsStr::to_str).map(str::to_string) else { continue };
        let app = path.join(APP_CATALOG);
        if !app.is_file() {
            continue;
        }
        println!("cargo::rerun-if-changed={}", app.display());
        let shared = Some(path.join("common.tsv")).filter(|p| p.is_file());
        if let Some(p) = &shared {
            println!("cargo::rerun-if-changed={}", p.display());
        }
        out.push((code, shared, app));
    }
    if out.is_empty() {
        return Err(format!("{} has no locale with a {APP_CATALOG}", dir.display()));
    }
    out.sort();
    Ok(out)
}

fn read<T>(path: &std::path::Path, fallback: &str, parse: impl Fn(&str) -> Result<T, String>) -> Option<T> {
    println!("cargo::rerun-if-changed={}", path.display());
    let r = std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| parse(&t));
    if let Err(e) = &r {
        println!("cargo::warning={}: {e}; {fallback}", path.display());
    }
    r.ok()
}

/// A non-empty string field of someone's people.toml entry, as a Rust `Option<&str>` literal.
fn name(v: Option<&str>) -> String {
    match v.map(str::trim).filter(|s| !s.is_empty()) {
        Some(x) => format!("Some({x:?})"),
        None => "None".into(),
    }
}

fn s(v: &Value, k: &str) -> String {
    format!("{:?}", v.get(k).and_then(Value::as_str).unwrap_or(""))
}

fn n(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

fn rows(json: &Value, k: &str) -> Vec<Value> {
    json.get(k).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn generate(json: &Value, people: &toml::Table) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "pub static TOTAL_COMMITS: u64 = {};", n(json, "commits"));
    let _ = writeln!(o, "pub static CONTRIBUTORS: &[Contributor] = &[");
    for c in rows(json, "contributors") {
        let login = c.get("login").and_then(Value::as_str).unwrap_or("");
        if login.is_empty() {
            continue;
        }
        // Names only from a verified, self-chosen people.toml entry.
        let entry = people.get("people").and_then(|p| p.get(login)).filter(|_| c.get("people_entry").and_then(Value::as_bool) == Some(true));
        let field = |k: &str| entry.and_then(|e| e.get(k)).and_then(toml::Value::as_str);
        let synced = entry.and_then(|e| e.get("sync_github_name")).and_then(toml::Value::as_bool) == Some(true);
        let display = field("display_name")
            .filter(|s| !s.trim().is_empty())
            .or_else(|| if synced { c.get("github_name").and_then(Value::as_str) } else { None });
        let _ = writeln!(
            o,
            "    Contributor {{ login: {login:?}, display_name: {}, real_name: {}, prs: {}, commits: {}, lines_added: {}, lines_deleted: {}, binary_added: {}, binary_deleted: {}, first_commit: {}, last_commit: {} }},",
            name(display),
            name(field("real_name")),
            n(&c, "prs"),
            n(&c, "commits"),
            n(&c, "lines_added"),
            n(&c, "lines_deleted"),
            n(&c, "binary_added"),
            n(&c, "binary_deleted"),
            s(&c, "first_commit"),
            s(&c, "last_commit"),
        );
    }
    let _ = writeln!(o, "];");
    let _ = writeln!(o, "pub static MODELS: &[Model] = &[");
    for m in rows(json, "models") {
        let _ = writeln!(
            o,
            "    Model {{ company: {}, model: {}, version: {}, commits: {}, lines_added: {}, lines_deleted: {} }},",
            s(&m, "company"),
            s(&m, "model"),
            s(&m, "version"),
            n(&m, "commits"),
            n(&m, "lines_added"),
            n(&m, "lines_deleted"),
        );
    }
    let _ = writeln!(o, "];");
    o
}
