//! Uygulama içi dosya yöneticisi (Explorer benzeri) çekirdek işlevleri.
//!
//! Sürücü ve hızlı erişim noktaları, dizin listeleme/sıralama/filtreleme,
//! güvenli yinelemeli kopyala/kes/yapıştır, kopyasını oluşturma, özellik inceleme,
//! breadcrumb yol parçalama ve sistem varsayılan uygulamasıyla açma/gösterme
//! işlemlerini içerir.

use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::settings::{
    parse_keybindings_json, zez_keybindings_path, CommandDescriptor, KeybindingEntry,
};

/// Dosya Yöneticisi (Explorer) için özelleştirilebilir tüm komutların kataloğu.
pub fn all_fm_commands() -> &'static [CommandDescriptor] {
    &[
        CommandDescriptor {
            id: "fm.open",
            title_tr: "Aç / Klasöre Gir",
            title_en: "Open / Enter Folder",
            category_tr: "Dosya",
            category_en: "File",
            default_key: "enter",
        },
        CommandDescriptor {
            id: "fm.rename",
            title_tr: "Yeniden Adlandır",
            title_en: "Rename",
            category_tr: "Dosya",
            category_en: "File",
            default_key: "f2",
        },
        CommandDescriptor {
            id: "fm.delete",
            title_tr: "Sil (Onaylı)",
            title_en: "Delete (Confirm)",
            category_tr: "Dosya",
            category_en: "File",
            default_key: "delete",
        },
        CommandDescriptor {
            id: "fm.permanentDelete",
            title_tr: "Kalıcı Sil (Doğrudan)",
            title_en: "Permanent Delete (No Confirm)",
            category_tr: "Dosya",
            category_en: "File",
            default_key: "shift+delete",
        },
        CommandDescriptor {
            id: "fm.newFolder",
            title_tr: "Yeni Klasör",
            title_en: "New Folder",
            category_tr: "Dosya",
            category_en: "File",
            default_key: "ctrl+shift+n",
        },
        CommandDescriptor {
            id: "fm.properties",
            title_tr: "Özellikler Paneli",
            title_en: "Properties Inspector",
            category_tr: "Görünüm",
            category_en: "View",
            default_key: "alt+enter",
        },
        CommandDescriptor {
            id: "fm.search",
            title_tr: "Filtre / Ara",
            title_en: "Filter / Search",
            category_tr: "Gezinme",
            category_en: "Navigation",
            default_key: "f3",
        },
        CommandDescriptor {
            id: "fm.editAddress",
            title_tr: "Adres Çubuğuna Odaklan",
            title_en: "Focus Address Bar",
            category_tr: "Gezinme",
            category_en: "Navigation",
            default_key: "f4",
        },
        CommandDescriptor {
            id: "fm.refresh",
            title_tr: "Yenile",
            title_en: "Refresh",
            category_tr: "Gezinme",
            category_en: "Navigation",
            default_key: "f5",
        },
        CommandDescriptor {
            id: "fm.goBack",
            title_tr: "Geri",
            title_en: "Back",
            category_tr: "Gezinme",
            category_en: "Navigation",
            default_key: "alt+left",
        },
        CommandDescriptor {
            id: "fm.goForward",
            title_tr: "İleri",
            title_en: "Forward",
            category_tr: "Gezinme",
            category_en: "Navigation",
            default_key: "alt+right",
        },
        CommandDescriptor {
            id: "fm.goUp",
            title_tr: "Üst Klasör",
            title_en: "Parent Folder",
            category_tr: "Gezinme",
            category_en: "Navigation",
            default_key: "alt+up",
        },
        CommandDescriptor {
            id: "fm.selectAll",
            title_tr: "Tümünü Seç",
            title_en: "Select All",
            category_tr: "Düzen",
            category_en: "Edit",
            default_key: "ctrl+a",
        },
        CommandDescriptor {
            id: "fm.copy",
            title_tr: "Kopyala",
            title_en: "Copy",
            category_tr: "Düzen",
            category_en: "Edit",
            default_key: "ctrl+c",
        },
        CommandDescriptor {
            id: "fm.cut",
            title_tr: "Kes",
            title_en: "Cut",
            category_tr: "Düzen",
            category_en: "Edit",
            default_key: "ctrl+x",
        },
        CommandDescriptor {
            id: "fm.paste",
            title_tr: "Yapıştır",
            title_en: "Paste",
            category_tr: "Düzen",
            category_en: "Edit",
            default_key: "ctrl+v",
        },
        CommandDescriptor {
            id: "fm.duplicate",
            title_tr: "Kopyasını Oluştur",
            title_en: "Duplicate",
            category_tr: "Düzen",
            category_en: "Edit",
            default_key: "ctrl+d",
        },
    ]
}

/// Dosya Yöneticisi varsayılan kısayol haritasını döndürür.
pub fn fm_default_keybindings_map() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for cmd in all_fm_commands() {
        map.insert(cmd.id.to_string(), cmd.default_key.to_string());
    }
    map
}

/// Dosya Yöneticisi özel kısayol dosyasının (`fm_keybindings.json`) yolunu döndürür.
pub fn zez_fm_keybindings_path() -> PathBuf {
    let base = zez_keybindings_path();
    base.parent()
        .unwrap_or_else(|| Path::new("."))
        .join("fm_keybindings.json")
}

/// Kayıtlı Dosya Yöneticisi kısayol geçersiz kılmalarını yükler.
pub fn load_fm_keybindings() -> Vec<KeybindingEntry> {
    let path = zez_fm_keybindings_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_keybindings_json(&raw).unwrap_or_default()
}

/// Dosya Yöneticisi kısayol geçersiz kılmalarını `fm_keybindings.json` dosyasına yazar.
pub fn save_fm_keybindings(entries: &[KeybindingEntry]) -> Result<()> {
    let path = zez_fm_keybindings_path();
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .with_context(|| format!("Ayar dizini oluşturulamadı: {}", parent.display()))?;
    }
    let json = crate::tools::settings::format_keybindings_json(entries);
    fs::write(&path, json)
        .with_context(|| format!("fm_keybindings.json yazılamadı: {}", path.display()))?;
    Ok(())
}

/// Varsayılanlar üzerine kullanıcı geçersiz kılmalarını uygulayarak etkin FM kısayol haritasını üretir.
pub fn resolve_fm_keybindings(overrides: &[KeybindingEntry]) -> BTreeMap<String, String> {
    let mut map = fm_default_keybindings_map();
    for entry in overrides {
        let cmd = entry.command.trim();
        if cmd.is_empty() {
            continue;
        }
        map.insert(cmd.to_string(), entry.key.trim().to_ascii_lowercase());
    }
    map
}

/// Güncel FM kısayol haritasından yalnızca varsayılandan farklı olan girişleri çıkarır.
pub fn diff_fm_keybindings_from_defaults(
    current: &BTreeMap<String, String>,
) -> Vec<KeybindingEntry> {
    let defaults = fm_default_keybindings_map();
    let mut out = Vec::new();
    for (cmd, key) in current {
        let def = defaults.get(cmd).map(String::as_str).unwrap_or("");
        if !key.trim().eq_ignore_ascii_case(def.trim()) {
            out.push(KeybindingEntry {
                command: cmd.clone(),
                key: key.trim().to_ascii_lowercase(),
                when: None,
            });
        }
    }
    out
}

/// Dosya yöneticisinde sıralama sütunu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileManagerSortColumn {
    Name,
    Modified,
    Type,
    Size,
}

impl FileManagerSortColumn {
    /// Yapılandırma dosyasında saklanacak sabit anahtar.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Modified => "modified",
            Self::Type => "type",
            Self::Size => "size",
        }
    }

    /// Yapılandırma anahtarından sıralama sütununu çözer; bilinmeyen değerlerde `Name` döner.
    pub fn from_config_str(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some(s) if s.eq_ignore_ascii_case("modified") => Self::Modified,
            Some(s) if s.eq_ignore_ascii_case("type") => Self::Type,
            Some(s) if s.eq_ignore_ascii_case("size") => Self::Size,
            _ => Self::Name,
        }
    }
}

/// Dosya yöneticisinde sıralama yönü.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileManagerSortOrder {
    Asc,
    Desc,
}

impl FileManagerSortOrder {
    /// Sıralama yönünü tersine çevirir.
    pub fn toggled(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }

    /// Yapılandırma dosyasında saklanacak sabit anahtar.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }

    /// Yapılandırma anahtarından sıralama yönünü çözer; bilinmeyen değerlerde `Asc` döner.
    pub fn from_config_str(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some(s) if s.eq_ignore_ascii_case("desc") => Self::Desc,
            _ => Self::Asc,
        }
    }
}

/// Dosya yöneticisi listesindeki tek bir dosya veya klasör kaydı.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileManagerEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub is_hidden: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub ext: String,
    pub kind_label: String,
}

/// Seçili öğe için ayrıntılı özellik bilgisi (sağ Özellikler paneli için).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileManagerProperties {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub is_hidden: bool,
    pub readonly: bool,
    pub kind_label: String,
    pub total_size: u64,
    pub file_count: usize,
    pub dir_count: usize,
    pub truncated: bool,
    pub modified: Option<SystemTime>,
    pub created: Option<SystemTime>,
}

/// Dosya yöneticisi pano işlemi türü.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileManagerClipboardOp {
    Copy,
    Cut,
}

/// Dosya yöneticisi içi kopyala/kes panosu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileManagerClipboard {
    pub op: FileManagerClipboardOp,
    pub paths: Vec<PathBuf>,
}

/// Sol hızlı erişim / sürücü paneli öğesi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileManagerQuickPlace {
    pub label: String,
    pub path: PathBuf,
    pub is_drive: bool,
}

/// Sistemde mevcut sürücü köklerini listeler.
pub fn list_file_manager_drives() -> Vec<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let mut drives = Vec::new();
        for letter in b'A'..=b'Z' {
            let root = format!("{}:\\", letter as char);
            let path = PathBuf::from(&root);
            if fs::metadata(&path).is_ok() {
                drives.push(path);
            }
        }
        drives
    }
    #[cfg(not(target_os = "windows"))]
    {
        vec![PathBuf::from("/")]
    }
}

/// Kullanıcı ev dizini, Masaüstü, Belgeler, İndirilenler ve sürücüleri döner.
pub fn list_file_manager_quick_places() -> Vec<FileManagerQuickPlace> {
    let mut places = Vec::new();
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);

    if let Some(home_dir) = home {
        if home_dir.is_dir() {
            places.push(FileManagerQuickPlace {
                label: "Kullanıcı".to_string(),
                path: home_dir.clone(),
                is_drive: false,
            });
            for (label, sub) in [
                ("Masaüstü", "Desktop"),
                ("Belgeler", "Documents"),
                ("İndirilenler", "Downloads"),
                ("Resimler", "Pictures"),
            ] {
                let candidate = home_dir.join(sub);
                if candidate.is_dir() {
                    places.push(FileManagerQuickPlace {
                        label: label.to_string(),
                        path: candidate,
                        is_drive: false,
                    });
                }
            }
        }
    }

    for drive in list_file_manager_drives() {
        let label = drive.to_string_lossy().into_owned();
        places.push(FileManagerQuickPlace {
            label,
            path: drive,
            is_drive: true,
        });
    }

    places
}

/// Verilen yolu tıklanabilir breadcrumb parçalarına (`(etiket, tam_yol)`) böler.
pub fn split_path_breadcrumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut crumbs = Vec::new();
    let mut acc = PathBuf::new();

    for comp in path.components() {
        match comp {
            Component::Prefix(prefix) => {
                acc.push(prefix.as_os_str());
            }
            Component::RootDir => {
                acc.push(comp.as_os_str());
                let label = acc.to_string_lossy().into_owned();
                crumbs.push((label, acc.clone()));
            }
            Component::Normal(name) => {
                acc.push(name);
                crumbs.push((name.to_string_lossy().into_owned(), acc.clone()));
            }
            Component::CurDir | Component::ParentDir => {}
        }
    }

    if crumbs.is_empty() && !path.as_os_str().is_empty() {
        crumbs.push((path.display().to_string(), path.to_path_buf()));
    }
    crumbs
}

/// Uzantıya veya klasör durumuna göre kısa tür etiketi üretir.
pub fn file_manager_kind_label(is_dir: bool, ext: &str) -> String {
    if is_dir {
        return "Klasör".to_string();
    }
    if ext.is_empty() {
        return "Dosya".to_string();
    }
    match ext {
        "rs" => "Rust Kaynağı".to_string(),
        "ts" | "tsx" => "TypeScript".to_string(),
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript".to_string(),
        "py" => "Python".to_string(),
        "json" | "jsonc" => "JSON".to_string(),
        "toml" => "TOML".to_string(),
        "yaml" | "yml" => "YAML".to_string(),
        "md" | "markdown" => "Markdown".to_string(),
        "txt" | "log" => "Metin Belgesi".to_string(),
        "html" | "htm" => "HTML Belgesi".to_string(),
        "css" | "scss" | "sass" => "Stil Dosyası".to_string(),
        "svg" => "SVG Görseli".to_string(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" => {
            format!("{} Görseli", ext.to_ascii_uppercase())
        }
        "pdf" => "PDF Belgesi".to_string(),
        "zip" | "rar" | "7z" | "tar" | "gz" => "Arşiv".to_string(),
        "exe" | "msi" | "bat" | "cmd" | "ps1" => "Uygulama / Betik".to_string(),
        _ => format!("{} Dosyası", ext.to_ascii_uppercase()),
    }
}

/// Bir dosya veya klasörün gizli olup olmadığını kontrol eder.
fn is_entry_hidden(name: &str, _metadata: &fs::Metadata) -> bool {
    if name.starts_with('.') {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        (_metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN) != 0
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Belirtilen dizini okur, filtreler ve sıralar (klasörler her zaman üstte).
pub fn list_file_manager_dir(
    dir: &Path,
    show_hidden: bool,
    filter: &str,
    sort_col: FileManagerSortColumn,
    sort_order: FileManagerSortOrder,
) -> Result<Vec<FileManagerEntry>> {
    if !dir.exists() {
        bail!("Dizin bulunamadı: {}", dir.display());
    }
    if !dir.is_dir() {
        bail!("Yol bir dizin değil: {}", dir.display());
    }

    let filter_lower = filter.trim().to_lowercase();
    let mut entries = Vec::new();
    let read_dir =
        fs::read_dir(dir).with_context(|| format!("Dizin okunamadı: {}", dir.display()))?;

    for item in read_dir {
        let Ok(entry) = item else {
            continue;
        };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !filter_lower.is_empty() && !name.to_lowercase().contains(&filter_lower) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let hidden = is_entry_hidden(&name, &meta);
        if hidden && !show_hidden {
            continue;
        }
        let is_dir = meta.is_dir();
        let size = if is_dir { 0 } else { meta.len() };
        let modified = meta.modified().ok();
        let ext = if is_dir {
            String::new()
        } else {
            path.extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default()
        };
        let kind_label = file_manager_kind_label(is_dir, &ext);
        entries.push(FileManagerEntry {
            path,
            name,
            is_dir,
            is_hidden: hidden,
            size,
            modified,
            ext,
            kind_label,
        });
    }

    sort_file_manager_entries(&mut entries, sort_col, sort_order);
    Ok(entries)
}

/// Dosya yöneticisi kayıtlarını klasörler üstte olacak şekilde sıralar.
pub fn sort_file_manager_entries(
    entries: &mut [FileManagerEntry],
    sort_col: FileManagerSortColumn,
    sort_order: FileManagerSortOrder,
) {
    let desc = sort_order == FileManagerSortOrder::Desc;
    match sort_col {
        FileManagerSortColumn::Name => {
            entries.sort_by_cached_key(|e| (!e.is_dir, e.name.to_lowercase()));
        }
        FileManagerSortColumn::Modified => {
            entries.sort_by_cached_key(|e| (!e.is_dir, e.modified.unwrap_or(UNIX_EPOCH)));
        }
        FileManagerSortColumn::Type => {
            entries.sort_by_cached_key(|e| {
                (
                    !e.is_dir,
                    e.kind_label.to_lowercase(),
                    e.name.to_lowercase(),
                )
            });
        }
        FileManagerSortColumn::Size => {
            entries.sort_by_cached_key(|e| (!e.is_dir, e.size, e.name.to_lowercase()));
        }
    }
    if desc {
        // Klasörler her zaman üstte kalır; her grup kendi içinde ters çevrilir.
        let split = entries.partition_point(|e| e.is_dir);
        entries[..split].reverse();
        entries[split..].reverse();
    }
}

/// Dosya veya klasörün sembolik bağlantı ya da Windows junction (reparse point) olup olmadığını kontrol eder.
fn is_symlink_or_reparse_point(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Dosya veya klasörün ayrıntılı özelliklerini hesaplar (klasörler için güvenli üst sınırla).
pub fn inspect_file_manager_entry(path: &Path) -> Result<FileManagerProperties> {
    let meta = fs::symlink_metadata(path)
        .with_context(|| format!("Öğe bulunamadı veya bilgi okunamadı: {}", path.display()))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let is_link = is_symlink_or_reparse_point(&meta);
    let is_dir = !is_link && meta.is_dir();
    let is_hidden = is_entry_hidden(&name, &meta);
    let readonly = meta.permissions().readonly();
    let ext = if is_dir {
        String::new()
    } else {
        path.extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    };
    let kind_label = if is_link {
        "Sembolik Bağlantı".to_string()
    } else {
        file_manager_kind_label(is_dir, &ext)
    };
    let modified = meta.modified().ok();
    let created = meta.created().ok();

    let mut total_size = if is_dir { 0 } else { meta.len() };
    let mut file_count = if is_dir { 0 } else { 1 };
    let mut dir_count = 0usize;
    let mut truncated = false;

    if is_dir {
        const MAX_INSPECT_ENTRIES: usize = 25_000;
        let mut stack = vec![path.to_path_buf()];
        while let Some(cur) = stack.pop() {
            let Ok(rd) = fs::read_dir(&cur) else {
                continue;
            };
            for item in rd.flatten() {
                if file_count + dir_count >= MAX_INSPECT_ENTRIES {
                    truncated = true;
                    break;
                }
                let child_path = item.path();
                let Ok(m) = fs::symlink_metadata(&child_path) else {
                    continue;
                };
                if is_symlink_or_reparse_point(&m) {
                    // Symlink/junction döngülerini önlemek için içine inme.
                    file_count += 1;
                } else if m.is_dir() {
                    dir_count += 1;
                    stack.push(child_path);
                } else {
                    file_count += 1;
                    total_size = total_size.saturating_add(m.len());
                }
            }
            if truncated {
                break;
            }
        }
    }

    Ok(FileManagerProperties {
        path: path.to_path_buf(),
        name,
        is_dir,
        is_hidden,
        readonly,
        kind_label,
        total_size,
        file_count,
        dir_count,
        truncated,
        modified,
        created,
    })
}

/// Hedef dizinde aynı isimde öğe varsa `ad (1).uzantı` biçiminde benzersiz yol üretir.
pub fn unique_destination_path(target_dir: &Path, file_name: &str) -> PathBuf {
    let candidate = target_dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }

    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.to_string());
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();

    for idx in 1..=9999 {
        let new_name = if ext.is_empty() {
            format!("{} ({})", stem, idx)
        } else {
            format!("{} ({}).{}", stem, idx, ext)
        };
        let next = target_dir.join(new_name);
        if !next.exists() {
            return next;
        }
    }
    target_dir.join(format!("{}_kopya", file_name))
}

/// Hedef yol henüz var olmasa bile mevcut en derin ata dizini canonicalize eder.
fn canonicalize_with_existing_ancestor(path: &Path) -> PathBuf {
    if let Ok(c) = fs::canonicalize(path) {
        return c;
    }
    let mut missing = Vec::new();
    let mut cur = path;
    while !cur.as_os_str().is_empty() {
        if let Ok(c) = fs::canonicalize(cur) {
            let mut out = c;
            for comp in missing.into_iter().rev() {
                out.push(comp);
            }
            return out;
        }
        if let Some(name) = cur.file_name() {
            missing.push(name.to_os_string());
        }
        match cur.parent() {
            Some(p) if p != cur => cur = p,
            _ => break,
        }
    }
    path.to_path_buf()
}

/// Windows `\\?\` verbatim önekini temizler.
#[cfg(target_os = "windows")]
fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{}", rest))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

/// Karşılaştırma için yolu canonicalize eder; Windows'ta `\\?\` önekini ve harf büyüklüğünü normalize eder.
fn normalize_for_descendant_check(path: &Path) -> PathBuf {
    let canon = canonicalize_with_existing_ancestor(path);
    #[cfg(target_os = "windows")]
    {
        let stripped = strip_windows_verbatim_prefix(&canon);
        PathBuf::from(stripped.to_string_lossy().to_lowercase())
    }
    #[cfg(not(target_os = "windows"))]
    {
        canon
    }
}

/// `dst` yolunun `src` dizininin kendisi veya alt dizini olup olmadığını kontrol eder.
fn is_same_or_descendant(src: &Path, dst: &Path) -> bool {
    let src_norm = normalize_for_descendant_check(src);
    let dst_norm = normalize_for_descendant_check(dst);
    dst_norm.starts_with(&src_norm)
}

fn copy_entry_recursive_inner(src: &Path, dst: &Path, is_root: bool) -> Result<()> {
    let src_meta = fs::symlink_metadata(src)
        .with_context(|| format!("Kaynak bulunamadı: {}", src.display()))?;
    if is_symlink_or_reparse_point(&src_meta) {
        if is_root {
            bail!(
                "Sembolik bağlantı veya junction doğrudan kopyalanamaz: {}",
                src.display()
            );
        }
        // Yinelemeli kopyalama sırasında sonsuz döngüyü önlemek için bağlantıyı atla.
        return Ok(());
    }
    if src_meta.is_dir() {
        if is_same_or_descendant(src, dst) {
            bail!(
                "Bir klasör kendi içine veya alt klasörüne kopyalanamaz: {}",
                src.display()
            );
        }
        fs::create_dir_all(dst)
            .with_context(|| format!("Hedef klasör oluşturulamadı: {}", dst.display()))?;
        for item in fs::read_dir(src)
            .with_context(|| format!("Kaynak klasör okunamadı: {}", src.display()))?
        {
            let entry =
                item.with_context(|| format!("Dizin girdisi okunamadı: {}", src.display()))?;
            let child_src = entry.path();
            let child_dst = dst.join(entry.file_name());
            copy_entry_recursive_inner(&child_src, &child_dst, false)?;
        }
    } else {
        if let Some(parent) = dst.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .with_context(|| format!("Hedef üst dizin oluşturulamadı: {}", parent.display()))?;
        }
        fs::copy(src, dst).with_context(|| {
            format!(
                "Dosya kopyalanamadı: {} -> {}",
                src.display(),
                dst.display()
            )
        })?;
    }
    Ok(())
}

/// Dosya veya klasörü hedef yola güvenli biçimde (yinelemeli) kopyalar.
pub fn copy_entry_recursive(src: &Path, dst: &Path) -> Result<()> {
    copy_entry_recursive_inner(src, dst, true)
}

/// Seçili öğelerin bulundukları dizinde hemen birer kopyasını oluşturur.
pub fn duplicate_file_manager_entries(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    if paths.is_empty() {
        bail!("Kopyalanacak öğe seçilmedi.");
    }
    let mut created = Vec::with_capacity(paths.len());
    for src in paths {
        if !src.exists() {
            bail!("Kaynak öğe bulunamadı: {}", src.display());
        }
        let Some(parent) = src.parent() else {
            bail!("Kök dizinin kopyası oluşturulamaz: {}", src.display());
        };
        let Some(name) = src.file_name() else {
            bail!("Geçersiz kaynak yolu: {}", src.display());
        };
        let dst = unique_destination_path(parent, &name.to_string_lossy());
        copy_entry_recursive(src, &dst)?;
        created.push(dst);
    }
    Ok(created)
}

/// Pano içeriğini hedef dizine kopyalar veya taşır; oluşan hedef yolları döner.
pub fn paste_file_manager_entries(
    clipboard: &FileManagerClipboard,
    target_dir: &Path,
) -> Result<Vec<PathBuf>> {
    if clipboard.paths.is_empty() {
        bail!("Panoda yapıştırılacak öğe yok.");
    }
    if !target_dir.exists() || !target_dir.is_dir() {
        bail!("Geçerli bir hedef dizin değil: {}", target_dir.display());
    }

    let mut created = Vec::with_capacity(clipboard.paths.len());
    for src in &clipboard.paths {
        if !src.exists() {
            bail!("Kaynak öğe artık mevcut değil: {}", src.display());
        }
        let Some(name) = src.file_name() else {
            bail!("Geçersiz kaynak yolu: {}", src.display());
        };
        let name_str = name.to_string_lossy().into_owned();

        match clipboard.op {
            FileManagerClipboardOp::Copy => {
                if src.is_dir() && is_same_or_descendant(src, target_dir) {
                    bail!(
                        "Bir klasör kendi içine veya alt klasörüne kopyalanamaz: {}",
                        src.display()
                    );
                }
                let dst = unique_destination_path(target_dir, &name_str);
                copy_entry_recursive(src, &dst)?;
                created.push(dst);
            }
            FileManagerClipboardOp::Cut => {
                if src.is_dir() && is_same_or_descendant(src, target_dir) {
                    bail!(
                        "Bir klasör kendi içine veya alt klasörüne taşınamaz: {}",
                        src.display()
                    );
                }
                let same_parent = src.parent().is_some_and(|p| p == target_dir);
                if same_parent {
                    created.push(src.clone());
                    continue;
                }
                let dst = unique_destination_path(target_dir, &name_str);
                if fs::rename(src, &dst).is_err() {
                    // Farklı sürücüler arası taşıma yedeği
                    copy_entry_recursive(src, &dst)?;
                    if src.is_dir() {
                        fs::remove_dir_all(src).with_context(|| {
                            format!("Taşınan kaynak klasör silinemedi: {}", src.display())
                        })?;
                    } else {
                        fs::remove_file(src).with_context(|| {
                            format!("Taşınan kaynak dosya silinemedi: {}", src.display())
                        })?;
                    }
                }
                created.push(dst);
            }
        }
    }

    Ok(created)
}

/// Hedef dosya veya klasör için belirtilen dizinde kısayol (`.lnk` / symlink) oluşturur.
pub fn create_file_manager_shortcut(target: &Path, shortcut_dir: &Path) -> Result<PathBuf> {
    if !target.exists() {
        bail!("Kısayol hedefi bulunamadı: {}", target.display());
    }
    if !shortcut_dir.is_dir() {
        bail!("Kısayol dizini geçerli değil: {}", shortcut_dir.display());
    }
    let base_name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "kisayol".to_string());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let lnk_name = format!("{} - Kısayol.lnk", base_name);
        let lnk_path = unique_destination_path(shortcut_dir, &lnk_name);
        let lnk_escaped = lnk_path.to_string_lossy().replace('\'', "''");
        let tgt_escaped = target.to_string_lossy().replace('\'', "''");
        let work_dir = if target.is_dir() {
            target
        } else {
            target.parent().unwrap_or(shortcut_dir)
        };
        let work_escaped = work_dir.to_string_lossy().replace('\'', "''");
        let script = format!(
            "$ws = New-Object -ComObject WScript.Shell; $sc = $ws.CreateShortcut('{}'); $sc.TargetPath = '{}'; $sc.WorkingDirectory = '{}'; $sc.Save()",
            lnk_escaped, tgt_escaped, work_escaped
        );
        let status = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .with_context(|| "PowerShell ile kısayol oluşturulamadı")?;
        if !status.success() {
            bail!("Kısayol oluşturma başarısız oldu: {}", lnk_path.display());
        }
        Ok(lnk_path)
    }

    #[cfg(unix)]
    {
        let link_name = format!("{} - symlink", base_name);
        let link_path = unique_destination_path(shortcut_dir, &link_name);
        std::os::unix::fs::symlink(target, &link_path).with_context(|| {
            format!("Sembolik bağlantı oluşturulamadı: {}", link_path.display())
        })?;
        Ok(link_path)
    }
}

/// Dosya veya klasörü işletim sisteminin varsayılan uygulamasıyla açar.
pub fn open_with_system_default(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("Açılacak yol bulunamadı: {}", path.display());
    }
    #[cfg(target_os = "windows")]
    {
        // `cmd /C start` yerine doğrudan `explorer.exe` kullan: `&`, `%`, `^`, `(`, `)` gibi
        // kabuk karakterleri yorumlanmadan doğrudan argüman olarak aktarılır.
        let clean_path = strip_windows_verbatim_prefix(path);
        std::process::Command::new("explorer.exe")
            .arg(&clean_path)
            .spawn()
            .with_context(|| format!("Sistem uygulaması başlatılamadı: {}", path.display()))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .with_context(|| format!("Dosya açılamadı: {}", path.display()))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .with_context(|| format!("Dosya açılamadı: {}", path.display()))?;
    }
    Ok(())
}

/// Dosya veya klasörü sistem dosya yöneticisinde (Windows Explorer / Finder) gösterir.
pub fn reveal_in_system_explorer(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("Gösterilecek yol bulunamadı: {}", path.display());
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("explorer.exe");
        if path.is_dir() {
            cmd.arg(path);
        } else {
            cmd.arg(format!("/select,{}", path.display()));
        }
        cmd.spawn()
            .with_context(|| format!("Explorer açılamadı: {}", path.display()))?;
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        if path.is_dir() {
            cmd.arg(path);
        } else {
            cmd.args(["-R", &path.to_string_lossy()]);
        }
        cmd.spawn()
            .with_context(|| format!("Finder açılamadı: {}", path.display()))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .with_context(|| format!("Dosya yöneticisi açılamadı: {}", target.display()))?;
    }
    Ok(())
}

/// Görsel dosyasını arka planda küçültüp (`max_w` × `max_h`) ham RGBA8 piksel verisi olarak döner.
pub fn render_image_thumbnail_rgba(
    path: &Path,
    max_w: u32,
    max_h: u32,
) -> Result<(u32, u32, Vec<u8>)> {
    let img = image::open(path).with_context(|| format!("Görsel açılamadı: {}", path.display()))?;
    let thumb = img.thumbnail(max_w, max_h);
    let rgba = thumb.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok((w, h, rgba.into_raw()))
}

/// `SystemTime` değerini kısa `YYYY-MM-DD HH:MM` (UTC) metnine dönüştürür.
pub fn format_file_manager_time(time: Option<SystemTime>) -> String {
    let Some(t) = time else {
        return "—".to_string();
    };
    let Ok(dur) = t.duration_since(UNIX_EPOCH) else {
        return "—".to_string();
    };
    let secs = dur.as_secs() as i64;
    crate::tools::devtools::format_unix_utc(secs)
        .chars()
        .take(16)
        .collect::<String>()
        .replace('T', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "zez_fm_{}_{}_{}",
            label,
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn test_list_and_sort_file_manager_dir() {
        let dir = temp_test_dir("list_sort");
        fs::create_dir_all(dir.join("beta_dir")).expect("mkdir beta");
        fs::create_dir_all(dir.join("alpha_dir")).expect("mkdir alpha");
        fs::write(dir.join("small.txt"), "hi").expect("write small");
        fs::write(
            dir.join("large.rs"),
            "fn main() { println!(\"hello world\"); }",
        )
        .expect("write large");
        fs::write(dir.join(".hidden"), "secret").expect("write hidden");

        let visible = list_file_manager_dir(
            &dir,
            false,
            "",
            FileManagerSortColumn::Name,
            FileManagerSortOrder::Asc,
        )
        .expect("list visible");
        assert_eq!(visible.len(), 4);
        assert!(visible[0].is_dir);
        assert_eq!(visible[0].name, "alpha_dir");
        assert_eq!(visible[1].name, "beta_dir");
        assert_eq!(visible[2].name, "large.rs");
        assert_eq!(visible[3].name, "small.txt");

        let by_size_desc = list_file_manager_dir(
            &dir,
            false,
            "",
            FileManagerSortColumn::Size,
            FileManagerSortOrder::Desc,
        )
        .expect("list by size desc");
        // Klasörler her zaman üstte kalır
        assert!(by_size_desc[0].is_dir && by_size_desc[1].is_dir);
        assert_eq!(by_size_desc[2].name, "large.rs");
        assert_eq!(by_size_desc[3].name, "small.txt");

        let filtered = list_file_manager_dir(
            &dir,
            true,
            "hidden",
            FileManagerSortColumn::Name,
            FileManagerSortOrder::Asc,
        )
        .expect("list filtered");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, ".hidden");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_unique_destination_and_copy_cut_paste() {
        let root = temp_test_dir("copy_cut");
        let src_dir = root.join("src_box");
        let dst_dir = root.join("dst_box");
        fs::create_dir_all(&src_dir).expect("mkdir src");
        fs::create_dir_all(&dst_dir).expect("mkdir dst");

        let file_a = src_dir.join("note.txt");
        fs::write(&file_a, "merhaba").expect("write note");
        let sub = src_dir.join("sub");
        fs::create_dir_all(&sub).expect("mkdir sub");
        fs::write(sub.join("inner.txt"), "ic").expect("write inner");

        // Aynı dizine kopyalama -> note (1).txt
        let cb_copy_same = FileManagerClipboard {
            op: FileManagerClipboardOp::Copy,
            paths: vec![file_a.clone()],
        };
        let created = paste_file_manager_entries(&cb_copy_same, &src_dir).expect("copy same");
        assert_eq!(created.len(), 1);
        assert_eq!(
            created[0].file_name().unwrap().to_string_lossy(),
            "note (1).txt"
        );

        // Kendi içine kopyalama engeli
        let cb_self = FileManagerClipboard {
            op: FileManagerClipboardOp::Copy,
            paths: vec![src_dir.clone()],
        };
        assert!(paste_file_manager_entries(&cb_self, &sub).is_err());

        // Yinelemeli kopyala -> dst_dir
        let cb_copy_sub = FileManagerClipboard {
            op: FileManagerClipboardOp::Copy,
            paths: vec![sub.clone()],
        };
        paste_file_manager_entries(&cb_copy_sub, &dst_dir).expect("copy sub");
        assert!(dst_dir.join("sub").join("inner.txt").exists());

        // Kes / Taşı -> dst_dir
        let cb_cut = FileManagerClipboard {
            op: FileManagerClipboardOp::Cut,
            paths: vec![created[0].clone()],
        };
        let moved = paste_file_manager_entries(&cb_cut, &dst_dir).expect("cut move");
        assert!(moved[0].exists());
        assert!(!created[0].exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_inspect_duplicate_and_breadcrumbs() {
        let root = temp_test_dir("inspect_dup");
        let sub = root.join("alpha");
        fs::create_dir_all(&sub).expect("mkdir alpha");
        let f1 = sub.join("hello.txt");
        fs::write(&f1, "12345").expect("write f1");

        let dups = duplicate_file_manager_entries(std::slice::from_ref(&f1)).expect("duplicate");
        assert_eq!(dups.len(), 1);
        assert_eq!(
            dups[0].file_name().unwrap().to_string_lossy(),
            "hello (1).txt"
        );

        let props = inspect_file_manager_entry(&sub).expect("inspect dir");
        assert!(props.is_dir);
        assert_eq!(props.file_count, 2);
        assert_eq!(props.total_size, 10);
        assert!(!props.truncated);

        let crumbs = split_path_breadcrumbs(&sub);
        assert!(!crumbs.is_empty());
        assert_eq!(crumbs.last().unwrap().0, "alpha");
        assert_eq!(crumbs.last().unwrap().1, sub);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_fm_keybindings_catalog_and_resolve() {
        let defaults = fm_default_keybindings_map();
        assert_eq!(
            defaults.get("fm.delete").map(String::as_str),
            Some("delete")
        );
        assert_eq!(
            defaults.get("fm.permanentDelete").map(String::as_str),
            Some("shift+delete")
        );
        assert_eq!(defaults.get("fm.search").map(String::as_str), Some("f3"));
        assert_eq!(defaults.get("fm.rename").map(String::as_str), Some("f2"));

        let resolved = resolve_fm_keybindings(&[KeybindingEntry {
            command: "fm.search".to_string(),
            key: "ctrl+f".to_string(),
            when: None,
        }]);
        assert_eq!(
            resolved.get("fm.search").map(String::as_str),
            Some("ctrl+f")
        );
        let diff = diff_fm_keybindings_from_defaults(&resolved);
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0].command, "fm.search");
    }

    #[test]
    fn test_is_same_or_descendant_nonexistent_and_verbatim() {
        let root = temp_test_dir("descendant");
        let foo = root.join("foo");
        let foobar = root.join("foobar");
        fs::create_dir_all(&foo).expect("mkdir foo");
        fs::create_dir_all(&foobar).expect("mkdir foobar");

        // Henüz var olmayan alt klasör de yakalanmalı.
        let nonexistent_child = foo.join("missing_a").join("missing_b");
        assert!(is_same_or_descendant(&foo, &nonexistent_child));
        assert!(is_same_or_descendant(&foo, &foo));
        // Aynı önekli kardeş klasör yanlışlıkla alt klasör sayılmamalı.
        assert!(!is_same_or_descendant(&foo, &foobar));
        assert!(copy_entry_recursive(&foo, &nonexistent_child).is_err());

        #[cfg(target_os = "windows")]
        {
            let foo_canon = fs::canonicalize(&foo).expect("canon foo");
            assert!(is_same_or_descendant(&foo_canon, &nonexistent_child));
            let upper = PathBuf::from(foo.to_string_lossy().to_uppercase());
            assert!(is_same_or_descendant(&upper, &nonexistent_child));
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_symlink_or_junction_loop_protection() {
        let root = temp_test_dir("loop_guard");
        let src = root.join("src");
        let dst = root.join("dst");
        fs::create_dir_all(&src).expect("mkdir src");
        fs::write(src.join("normal.txt"), "ok").expect("write normal");

        let loop_link = src.join("loop_to_self");
        let mut created_link = false;

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            if let Ok(status) = std::process::Command::new("cmd")
                .args([
                    "/C",
                    "mklink",
                    "/J",
                    &loop_link.to_string_lossy(),
                    &src.to_string_lossy(),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
            {
                created_link = status.success();
            }
        }
        #[cfg(unix)]
        {
            if std::os::unix::fs::symlink(&src, &loop_link).is_ok() {
                created_link = true;
            }
        }

        if created_link {
            let props = inspect_file_manager_entry(&src).expect("inspect with loop");
            assert_eq!(props.dir_count, 0);
            assert_eq!(props.file_count, 2); // normal.txt + loop_to_self

            copy_entry_recursive(&src, &dst).expect("copy with loop");
            assert!(dst.join("normal.txt").exists());
            assert!(!dst.join("loop_to_self").exists());

            // Doğrudan bağlantıyı kopyalama denemesi güvenli hata vermeli.
            assert!(copy_entry_recursive(&loop_link, &root.join("direct_dst")).is_err());

            #[cfg(target_os = "windows")]
            {
                let _ = fs::remove_dir(&loop_link);
            }
            #[cfg(unix)]
            {
                let _ = fs::remove_file(&loop_link);
            }
        }

        let _ = fs::remove_dir_all(&root);
    }
}
