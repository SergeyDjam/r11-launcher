//! Minimal GNU gettext `.mo` reader for the `r11-launcher` translation
//! domain. Pure Rust, no libintl.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use r11_config::paths;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub context: Option<String>,
    pub msgid: String,
    pub msgstr: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoError {
    BadMagic(u32),
    Truncated,
}

impl std::fmt::Display for MoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MoError::BadMagic(m) => write!(f, "invalid .mo magic 0x{m:08x}"),
            MoError::Truncated => write!(f, "truncated .mo file"),
        }
    }
}

impl std::error::Error for MoError {}

impl Catalog {
    /// Build a catalog directly from parsed `.po` entries.
    pub fn from_entries(entries: Vec<Entry>) -> Self {
        Self { entries }
    }

    /// Parse a binary `.mo` file.
    pub fn parse(bytes: &[u8]) -> Result<Self, MoError> {
        if bytes.len() < 28 {
            return Err(MoError::Truncated);
        }
        let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
        let (little, _revision) = match magic {
            0x9504_12de => (true, 0u32),
            0xde12_0495 => (false, 0u32),
            other => return Err(MoError::BadMagic(other)),
        };
        let read_u32 = |off: usize| -> Result<u32, MoError> {
            let b = bytes.get(off..off + 4).ok_or(MoError::Truncated)?;
            Ok(if little {
                u32::from_le_bytes(b.try_into().unwrap())
            } else {
                u32::from_be_bytes(b.try_into().unwrap())
            })
        };
        let n = read_u32(8)? as usize;
        let orig_off = read_u32(12)? as usize;
        let trans_off = read_u32(16)? as usize;
        let mut entries = Vec::with_capacity(n);
        for i in 0..n {
            let o_entry = orig_off + i * 8;
            let t_entry = trans_off + i * 8;
            let o_len = read_u32(o_entry)? as usize;
            let o_pos = read_u32(o_entry + 4)? as usize;
            let t_len = read_u32(t_entry)? as usize;
            let t_pos = read_u32(t_entry + 4)? as usize;
            let orig = bytes.get(o_pos..o_pos + o_len).ok_or(MoError::Truncated)?;
            let trans = bytes.get(t_pos..t_pos + t_len).ok_or(MoError::Truncated)?;
            let orig = orig.strip_suffix(&[0]).unwrap_or(orig);
            let trans = trans.strip_suffix(&[0]).unwrap_or(trans);
            // Plural forms are separated by NUL: use the first form.
            let orig = orig.split(|&b| b == 0).next().unwrap_or(&[]);
            let trans = trans.split(|&b| b == 0).next().unwrap_or(&[]);
            let (context, msgid_bytes) = match orig.iter().position(|&b| b == 0x04) {
                Some(pos) => (
                    Some(String::from_utf8_lossy(&orig[..pos]).into_owned()),
                    &orig[pos + 1..],
                ),
                None => (None, orig),
            };
            entries.push(Entry {
                context,
                msgid: String::from_utf8_lossy(msgid_bytes).into_owned(),
                msgstr: String::from_utf8_lossy(trans).into_owned(),
            });
        }
        Ok(Self { entries })
    }

    /// Look up a message; returns `None` for untranslated/empty entries.
    pub fn lookup(&self, msgid: &str, context: Option<&str>) -> Option<&str> {
        self.entries
            .iter()
            .find(|e| e.msgid == msgid && e.context.as_deref() == context)
            .map(|e| e.msgstr.as_str())
            .filter(|s| !s.is_empty())
    }

    /// Translate with fallback to the original string.
    pub fn gettext<'a>(&'a self, msgid: &'a str) -> &'a str {
        self.lookup(msgid, None).unwrap_or(msgid)
    }

    pub fn pgettext<'a>(&'a self, context: &str, msgid: &'a str) -> &'a str {
        self.lookup(msgid, Some(context)).unwrap_or(msgid)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

/// Resolve the requested locale from the environment (`LC_ALL`,
/// `LC_MESSAGES`, `LANG`), normalized to `ll_CC` without encoding/modifier.
pub fn locale_from_env() -> String {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            if !value.is_empty() {
                let base = value.split('.').next().unwrap_or(&value);
                let base = base.split('@').next().unwrap_or(base);
                if base == "C" || base == "POSIX" {
                    return "C".to_string();
                }
                return base.to_string();
            }
        }
    }
    "C".to_string()
}

/// Candidate locale names (e.g. `ru_RU.UTF-8` -> `["ru_RU", "ru"]`).
pub fn locale_candidates(locale: &str) -> Vec<String> {
    let base = locale.split('.').next().unwrap_or(locale);
    let base = base.split('@').next().unwrap_or(base);
    let mut out = Vec::new();
    if base != "C" && base != "POSIX" && !base.is_empty() {
        out.push(base.to_string());
        if let Some((lang, _)) = base.split_once('_') {
            if !out.iter().any(|x| x == lang) {
                out.push(lang.to_string());
            }
        }
    }
    out
}

/// Candidate locales for the current environment following GNU gettext:
/// when the effective locale is not C/POSIX, `LANGUAGE` (colon-separated
/// list) takes precedence over `LC_ALL`/`LC_MESSAGES`/`LANG`.
pub fn preferred_locale_candidates_from(locale: &str, language: Option<&str>) -> Vec<String> {
    let base = locale.split('.').next().unwrap_or(locale);
    let base = base.split('@').next().unwrap_or(base);
    let mut out: Vec<String> = Vec::new();
    if base != "C" && base != "POSIX" && !base.is_empty() {
        if let Some(language) = language {
            for part in language.split(':').filter(|p| !p.trim().is_empty()) {
                for cand in locale_candidates(part) {
                    if !out.iter().any(|c| c == &cand) {
                        out.push(cand);
                    }
                }
            }
        }
    }
    for cand in locale_candidates(locale) {
        if !out.iter().any(|c| c == &cand) {
            out.push(cand);
        }
    }
    out
}

/// Candidate locales for explicit environment variable values, skipping
/// C/POSIX values. `LANGUAGE` (colon-separated) comes first, then `LC_ALL`,
/// `LC_MESSAGES` and `LANG`. A `C.UTF-8` value (often set by tooling/session
/// defaults) no longer hides an explicit `LANGUAGE`/`LC_MESSAGES` choice.
pub fn preferred_locale_candidates_from_env_values(
    language: Option<&str>,
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let add = |candidates: Vec<String>, out: &mut Vec<String>| {
        for cand in candidates {
            if !out.iter().any(|existing| existing == &cand) {
                out.push(cand);
            }
        }
    };
    if let Some(language) = language {
        for part in language.split(':').filter(|p| !p.trim().is_empty()) {
            add(locale_candidates(part.trim()), &mut out);
        }
    }
    for value in [lc_all, lc_messages, lang].into_iter().flatten() {
        add(locale_candidates(value), &mut out);
    }
    out
}

/// Candidate locales for the current process environment (see
/// `preferred_locale_candidates_from_env_values`).
pub fn preferred_locale_candidates() -> Vec<String> {
    let language = std::env::var("LANGUAGE").ok();
    let lc_all = std::env::var("LC_ALL").ok();
    let lc_messages = std::env::var("LC_MESSAGES").ok();
    let lang = std::env::var("LANG").ok();
    preferred_locale_candidates_from_env_values(
        language.as_deref(),
        lc_all.as_deref(),
        lc_messages.as_deref(),
        lang.as_deref(),
    )
}

/// Search for `<domain>.mo` for an explicit ordered locale candidate list.
pub fn find_mo_file_for_locales(
    domain: &str,
    locales: &[String],
    data_dirs: &[PathBuf],
) -> Option<PathBuf> {
    for lang in locales {
        for base in data_dirs {
            let candidate = base
                .join("locale")
                .join(lang)
                .join("LC_MESSAGES")
                .join(format!("{domain}.mo"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Search for `<domain>.mo` in the locale dirs under the given data dirs.
pub fn find_mo_file(domain: &str, locale: &str, data_dirs: &[PathBuf]) -> Option<PathBuf> {
    find_mo_file_for_locales(domain, &locale_candidates(locale), data_dirs)
}

/// Reference translations compiled into the binary as a fallback when the
/// installed `.mo` files are absent (e.g. running from a build tree).
const EMBEDDED_CATALOGS: &[(&str, &str)] = &[
    ("ar", include_str!("../../../po/ar/r11-launcher.po")),
    ("de", include_str!("../../../po/de/r11-launcher.po")),
    ("es", include_str!("../../../po/es/r11-launcher.po")),
    ("et", include_str!("../../../po/et/r11-launcher.po")),
    ("eu", include_str!("../../../po/eu/r11-launcher.po")),
    ("fr", include_str!("../../../po/fr/r11-launcher.po")),
    ("it", include_str!("../../../po/it/r11-launcher.po")),
    ("pt_BR", include_str!("../../../po/pt_BR/r11-launcher.po")),
    ("ru", include_str!("../../../po/ru/r11-launcher.po")),
    ("sl", include_str!("../../../po/sl/r11-launcher.po")),
    ("sw", include_str!("../../../po/sw/r11-launcher.po")),
    ("tr", include_str!("../../../po/tr/r11-launcher.po")),
    ("zh_TW", include_str!("../../../po/zh_TW/r11-launcher.po")),
];

/// Load one of the bundled reference catalogs matching an ordered locale
/// candidate list (for example `["ru_RU", "ru"]`).
pub fn embedded_catalog_for_locales(locales: &[String]) -> Option<Catalog> {
    for locale in locales {
        if let Some((_, po)) = EMBEDDED_CATALOGS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(locale))
        {
            let entries = parse_po(po).ok()?;
            return Some(Catalog::from_entries(entries));
        }
    }
    None
}

/// Load the catalog for `domain` for the current environment locale.
/// Prefers installed `.mo` files from XDG data dirs and falls back to the
/// bundled reference translations for the `r11-launcher` domain.
pub fn load_default(domain: &str) -> Option<Catalog> {
    let locales = preferred_locale_candidates();
    if locales.is_empty() {
        return None;
    }
    let mut dirs = vec![paths::xdg_data_home()];
    dirs.extend(paths::xdg_data_dirs());
    if let Some(path) = find_mo_file_for_locales(domain, &locales, &dirs) {
        if let Ok(bytes) = fs::read(path) {
            if let Ok(cat) = Catalog::parse(&bytes) {
                return Some(cat);
            }
        }
    }
    if domain == "r11-launcher" {
        return embedded_catalog_for_locales(&locales);
    }
    None
}

pub fn load_file(path: &Path) -> Result<Catalog, MoError> {
    let bytes = fs::read(path).map_err(|_| MoError::Truncated)?;
    Catalog::parse(&bytes)
}

/// Parse a gettext `.po` file into catalog entries.
pub fn parse_po(text: &str) -> Result<Vec<Entry>, MoError> {
    #[derive(Default)]
    struct Raw {
        context: Option<String>,
        msgid: Option<String>,
        msgstr: Option<String>,
    }
    fn unescape(value: &str) -> String {
        let mut out = String::new();
        let mut chars = value.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        }
        out
    }
    fn quoted(text: &str) -> Option<String> {
        let t = text.trim();
        if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
            Some(unescape(&t[1..t.len() - 1]))
        } else {
            None
        }
    }
    let mut entries = Vec::new();
    let mut cur = Raw::default();
    let mut last_field: Option<&'static str> = None;
    let mut skip_until_blank = false;
    let mut finish = |cur: &mut Raw| {
        if let Some(msgid) = cur.msgid.take() {
            let msgstr = cur.msgstr.take().unwrap_or_default();
            entries.push(Entry {
                context: cur.context.take(),
                msgid,
                msgstr,
            });
        }
        cur.context = None;
    };
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            last_field = None;
            skip_until_blank = false;
            continue;
        }
        if line.starts_with('#') {
            if last_field.is_some() && line.starts_with("#~") {
                // obsolete entries are ignored until the next blank line
                skip_until_blank = true;
            }
            continue;
        }
        if skip_until_blank {
            continue;
        }
        if line.starts_with('"') {
            let Some(cont) = quoted(line) else {
                return Err(MoError::Truncated);
            };
            match last_field {
                Some("msgctxt") => {
                    cur.context.get_or_insert_with(String::new).push_str(&cont);
                }
                Some("msgid") => {
                    cur.msgid.get_or_insert_with(String::new).push_str(&cont);
                }
                Some("msgstr") => {
                    cur.msgstr.get_or_insert_with(String::new).push_str(&cont);
                }
                Some("msgid_plural") | Some("msgstr_plural") => {}
                _ => {}
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("msgctxt ") {
            if cur.msgstr.is_some() {
                finish(&mut cur);
            }
            cur.context = quoted(rest);
            last_field = Some("msgctxt");
        } else if let Some(rest) = line.strip_prefix("msgid_plural ") {
            // Only the singular form is used by the launcher.
            let _ = quoted(rest);
            last_field = Some("msgid_plural");
        } else if let Some(rest) = line.strip_prefix("msgid ") {
            if cur.msgid.is_some() && cur.msgstr.is_some() {
                finish(&mut cur);
            }
            cur.msgid = quoted(rest);
            last_field = Some("msgid");
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            cur.msgstr = quoted(rest);
            last_field = Some("msgstr");
        } else if line.starts_with("msgstr[") {
            // Plural translation: keep msgstr[0] as the singular form.
            if let Some(rest) = line.split_once(' ') {
                if line.starts_with("msgstr[0]") && cur.msgstr.is_none() {
                    cur.msgstr = quoted(rest.1);
                }
            }
            last_field = Some("msgstr_plural");
        }
    }
    finish(&mut cur);
    Ok(entries)
}

/// Serialize entries into a little-endian GNU `.mo` catalog.
pub fn write_mo(entries: &[Entry]) -> Vec<u8> {
    let n = entries.len();
    let header_size = 28usize + n * 16;
    let mut originals = Vec::with_capacity(n);
    let mut translations = Vec::with_capacity(n);
    let mut orig_bytes = Vec::new();
    let mut trans_bytes = Vec::new();
    let mut offset = header_size as u32;
    for e in entries {
        let mut orig = Vec::new();
        if let Some(ctx) = &e.context {
            orig.extend_from_slice(ctx.as_bytes());
            orig.push(0x04);
        }
        orig.extend_from_slice(e.msgid.as_bytes());
        orig.push(0);
        originals.push((orig.len() as u32, offset));
        orig_bytes.extend_from_slice(&orig);
        offset += orig.len() as u32;
    }
    for e in entries {
        let mut trans = e.msgstr.as_bytes().to_vec();
        trans.push(0);
        translations.push((trans.len() as u32, offset));
        trans_bytes.extend_from_slice(&trans);
        offset += trans.len() as u32;
    }
    let mut out = Vec::with_capacity(offset as usize);
    out.extend_from_slice(&0x9504_12deu32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&28u32.to_le_bytes());
    out.extend_from_slice(&(28u32 + n as u32 * 8).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for (len, pos) in originals.iter().chain(translations.iter()) {
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&pos.to_le_bytes());
    }
    out.extend_from_slice(&orig_bytes);
    out.extend_from_slice(&trans_bytes);
    out
}

/// Compile `<po_root>/<lang>/<domain>.po` into
/// `<out_root>/<lang>/LC_MESSAGES/<domain>.mo`.
pub fn compile_directory(
    po_root: &Path,
    out_root: &Path,
    domain: &str,
) -> Result<Vec<(String, std::path::PathBuf)>, MoError> {
    let rd = fs::read_dir(po_root).map_err(|_| MoError::Truncated)?;
    let mut langs: Vec<_> = rd.flatten().collect();
    langs.sort_by_key(|e| e.file_name());
    let mut out_files = Vec::new();
    for entry in langs {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let lang = entry.file_name().to_string_lossy().into_owned();
        let po_path = dir.join(format!("{domain}.po"));
        if !po_path.is_file() {
            continue;
        }
        let text = fs::read_to_string(&po_path).map_err(|_| MoError::Truncated)?;
        let entries = parse_po(&text)?;
        let bytes = write_mo(&entries);
        let target_dir = out_root.join(&lang).join("LC_MESSAGES");
        fs::create_dir_all(&target_dir).map_err(|_| MoError::Truncated)?;
        let target = target_dir.join(format!("{domain}.mo"));
        fs::write(&target, bytes).map_err(|_| MoError::Truncated)?;
        out_files.push((lang, target));
    }
    Ok(out_files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_mo(entries: &[(&str, Option<&str>, &str)]) -> Vec<u8> {
        // Build a minimal little-endian .mo file.
        let mut originals = Vec::new();
        let mut translations = Vec::new();
        let mut orig_meta = Vec::new();
        let mut trans_meta = Vec::new();
        let strings_start = (28 + entries.len() * 16) as u32;
        let mut offset = strings_start;
        for (msgid, ctx, _msgstr) in entries {
            let mut orig = Vec::new();
            if let Some(c) = ctx {
                orig.extend_from_slice(c.as_bytes());
                orig.push(0x04);
            }
            orig.extend_from_slice(msgid.as_bytes());
            orig.push(0);
            orig_meta.push((orig.len() as u32, offset));
            originals.extend_from_slice(&orig);
            offset += orig.len() as u32;
        }
        for (_msgid, _ctx, msgstr) in entries {
            let mut trans = msgstr.as_bytes().to_vec();
            trans.push(0);
            trans_meta.push((trans.len() as u32, offset));
            translations.extend_from_slice(&trans);
            offset += trans.len() as u32;
        }
        let mut out = Vec::new();
        out.extend_from_slice(&0x9504_12deu32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        let orig_table = 28u32;
        let trans_table = 28 + entries.len() as u32 * 8;
        out.extend_from_slice(&orig_table.to_le_bytes());
        out.extend_from_slice(&trans_table.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for (len, pos) in &orig_meta {
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&pos.to_le_bytes());
        }
        for (len, pos) in &trans_meta {
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&pos.to_le_bytes());
        }
        out.extend_from_slice(&originals);
        out.extend_from_slice(&translations);
        out
    }

    #[test]
    fn parse_and_lookup_with_context() {
        let bytes = write_mo(&[
            ("", None, "Content-Type: text/plain; charset=UTF-8\n"),
            ("Applications", None, "Приложения"),
            (
                "Browse the web",
                Some("KFile System Bookmarks"),
                "Веб-обозреватель",
            ),
        ]);
        let cat = Catalog::parse(&bytes).unwrap();
        assert_eq!(cat.gettext("Applications"), "Приложения");
        assert_eq!(
            cat.pgettext("KFile System Bookmarks", "Browse the web"),
            "Веб-обозреватель"
        );
        assert_eq!(cat.gettext("Missing"), "Missing");
    }

    #[test]
    fn rejects_invalid_input() {
        assert_eq!(Catalog::parse(&[0u8; 4]), Err(MoError::Truncated));
        let mut bad = vec![0u8; 28];
        bad[0..4].copy_from_slice(&0x1234_5678u32.to_le_bytes());
        assert!(matches!(Catalog::parse(&bad), Err(MoError::BadMagic(_))));
    }

    #[test]
    fn parse_po_compile_mo_and_lookup() {
        let po = r#"
msgid ""
msgstr ""
"Content-Type: text/plain; charset=UTF-8\n"

#: src/qml/BottomBar.qml:80
msgid "Welcome"
msgstr ""
"Приветствие"

msgctxt "KFile System Bookmarks"
msgid "Documents"
msgstr "Документы"

msgid "one item"
msgid_plural "many items"
msgstr[0] "один"
msgstr[1] "много"
"#;
        let entries = parse_po(po).unwrap();
        assert!(entries.len() >= 4);
        let mo = super::write_mo(&entries);
        let cat = Catalog::parse(&mo).unwrap();
        assert_eq!(cat.gettext("Welcome"), "Приветствие");
        assert_eq!(
            cat.pgettext("KFile System Bookmarks", "Documents"),
            "Документы"
        );
        assert_eq!(cat.gettext("one item"), "один");
    }

    #[test]
    fn compile_reference_locales() {
        let po_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../po");
        if !po_root.is_dir() {
            return;
        }
        let out = tempfile::tempdir().unwrap();
        let files = compile_directory(&po_root, out.path(), "r11-launcher").unwrap();
        assert_eq!(files.len(), 13, "expected 13 locales, got {}", files.len());
        for (lang, path) in &files {
            let cat = load_file(path).unwrap_or_else(|e| panic!("{lang}: {e}"));
            assert!(!cat.entries().is_empty(), "{lang} catalog empty");
        }
        let ru = load_file(&out.path().join("ru/LC_MESSAGES/r11-launcher.mo")).unwrap();
        assert_eq!(ru.gettext("Welcome"), "Приветствие");
        assert_eq!(ru.gettext("Applications"), "Приложения");
        let zh = load_file(&out.path().join("zh_TW/LC_MESSAGES/r11-launcher.mo")).unwrap();
        assert_ne!(zh.gettext("Welcome"), "Welcome");
    }

    #[test]
    fn locale_candidates_and_lookup() {
        assert_eq!(locale_candidates("ru_RU.UTF-8"), vec!["ru_RU", "ru"]);
        assert_eq!(locale_candidates("C"), Vec::<String>::new());
        // GNU gettext LANGUAGE priority list (only outside C/POSIX).
        assert_eq!(
            preferred_locale_candidates_from("en_US.UTF-8", Some("de:fr:de")),
            vec!["de", "fr", "en_US", "en"]
        );
        assert_eq!(
            preferred_locale_candidates_from("ru_RU.UTF-8", Some("en_US")),
            vec!["en_US", "en", "ru_RU", "ru"]
        );
        assert_eq!(
            preferred_locale_candidates_from("C", Some("ru")),
            Vec::<String>::new()
        );
        assert_eq!(
            preferred_locale_candidates_from("ru_RU.UTF-8", None),
            vec!["ru_RU", "ru"]
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("locale/zh_TW/LC_MESSAGES/r11-launcher.mo");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, write_mo(&[("Search", None, "搜尋")])).unwrap();
        let found =
            find_mo_file("r11-launcher", "zh_TW.UTF-8", &[dir.path().to_path_buf()]).unwrap();
        assert_eq!(found, file);
        assert_eq!(load_file(&found).unwrap().gettext("Search"), "搜尋");
    }

    #[test]
    fn env_candidates_ignore_c_locale_when_explicit_language_exists() {
        // Typical R11.1 session: LC_ALL=C.UTF-8, LANGUAGE/LC_MESSAGES=ru_RU.
        assert_eq!(
            preferred_locale_candidates_from_env_values(
                Some("ru_RU.UTF-8:ru"),
                Some("C.UTF-8"),
                Some("ru_RU.UTF-8"),
                Some("C.UTF-8"),
            ),
            vec!["ru_RU", "ru"]
        );
        assert_eq!(
            preferred_locale_candidates_from_env_values(None, Some("C"), Some("POSIX"), Some("C")),
            Vec::<String>::new()
        );
        assert_eq!(
            preferred_locale_candidates_from_env_values(
                Some("de:fr"),
                Some("en_US.UTF-8"),
                Some("ru_RU.UTF-8"),
                Some("ru_RU.UTF-8"),
            ),
            vec!["de", "fr", "en_US", "en", "ru_RU", "ru"]
        );
    }

    #[test]
    fn embedded_reference_catalogs_translate_ui() {
        assert_eq!(EMBEDDED_CATALOGS.len(), 13);
        let ru = embedded_catalog_for_locales(&["ru_RU".into(), "ru".into()]).unwrap();
        assert_eq!(ru.gettext("Welcome"), "Приветствие");
        assert_eq!(ru.gettext("Applications"), "Приложения");
        assert_eq!(ru.gettext("Recent Documents"), "Недавние документы");
        let zh = embedded_catalog_for_locales(&["zh_TW".into()]).unwrap();
        assert_ne!(zh.gettext("Welcome"), "Welcome");
        assert!(embedded_catalog_for_locales(&["zz".into()]).is_none());
    }
}
