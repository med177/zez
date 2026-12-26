use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// Eşzamanlı disk yazımlarının birbirini ezmesini/bozmasını önlemek için süreç içi kilit.
static CONFIG_WRITE_LOCK: Mutex<()> = Mutex::new(());
static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedHistoryEntry {
    pub tool_id: String,
    pub tool_label: String,
    pub time: String,
    pub status: String,
    pub is_error: bool,
    pub output: String,
}

/// Vektör DB / RAG arayüzü için kalıcı (API anahtarsız) kullanıcı ayarları.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedVectorSettings {
    pub qdrant_url: String,
    pub collection: String,
    pub embed_url: String,
    pub embed_model: String,
    pub chat_url: String,
    pub chat_model: String,
    pub chunk_size: String,
    pub overlap: String,
    pub top_k: String,
    pub min_score: String,
    pub extensions: String,
    pub replace_source: bool,
}

/// Bir form için kaydedilmiş adlandırılmış parametre ön ayarı.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPreset {
    pub name: String,
    pub tool_id: String,
    pub fields: BTreeMap<String, String>,
}

/// Uygulama penceresinin kalıcı konum, boyut ve durum bilgisi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedWindowBounds {
    /// `"windowed"`, `"maximized"` veya `"fullscreen"`.
    pub mode: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for SavedWindowBounds {
    fn default() -> Self {
        Self {
            mode: "windowed".to_string(),
            x: 0.0,
            y: 0.0,
            width: 1240.0,
            height: 860.0,
        }
    }
}

/// Bir kod editörü çalışma alanı (klasör) için hatırlanan ağaç ve sekme durumu.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedEditorWorkspace {
    pub expanded_dirs: Vec<String>,
    pub open_files: Vec<String>,
    pub active_file: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiConfig {
    pub dark_mode: bool,
    pub language: String,
    pub window_bounds: Option<SavedWindowBounds>,

    // Araç Kutusu (Toolkit) kalıcı durumu ve görünüm ayarları
    pub favorites: Vec<String>,
    pub history: Vec<SavedHistoryEntry>,
    pub vector: SavedVectorSettings,
    pub presets: Vec<SavedPreset>,
    pub open_tabs: Vec<String>,
    pub toolkit_active_page: Option<String>,
    /// `None`: ilk açılış varsayılanı uygulanır. `Some(vec![])`: tüm gruplar açık.
    pub toolkit_collapsed_groups: Option<Vec<String>>,
    pub toolkit_sidebar_collapsed: Option<bool>,
    pub toolkit_split_layout: Option<bool>,
    pub toolkit_main_split_width: Option<f32>,

    // Kod Editörü kalıcı durumu ve görünüm ayarları
    pub recent_editor_dirs: Vec<String>,
    pub last_editor_dir: Option<String>,
    pub last_editor_files: Vec<String>,
    pub last_editor_active_file: Option<String>,
    pub editor_font_size: Option<f32>,
    pub editor_word_wrap: Option<bool>,
    pub editor_show_line_numbers: Option<bool>,
    pub editor_show_hidden: Option<bool>,
    pub editor_ignore_noisy_dirs: Option<bool>,
    pub editor_tree_width: Option<f32>,
    pub editor_terminal_open: Option<bool>,
    pub editor_terminal_height: Option<f32>,
    pub editor_terminal_shell: Option<String>,
    pub editor_launch_action: Option<String>,
    pub editor_format_on_save: Option<bool>,
    pub editor_auto_save: Option<bool>,
    pub editor_workspaces: BTreeMap<String, SavedEditorWorkspace>,

    // Dosya Yöneticisi kalıcı görünüm ve sıralama ayarları
    pub fm_view_mode: Option<String>,
    pub fm_sort_col: Option<String>,
    pub fm_sort_order: Option<String>,
    pub fm_show_hidden: Option<bool>,
    pub fm_info_open: Option<bool>,
}

pub fn gui_config_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("zez").join("gui_state.json");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("zez").join("gui_state.json");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("zez")
            .join("gui_state.json");
    }
    PathBuf::from(".zez-state.json")
}

pub fn load_gui_config() -> GuiConfig {
    let path = gui_config_path();
    if path.exists() {
        return load_gui_config_from(&path).unwrap_or_default();
    }
    // Eski `med-cli-rs` kurulumundan tek seferlik geriye dönük uyumluluk
    if let Some(parent) = path.parent().and_then(|p| p.parent()) {
        let legacy = parent.join("med-cli-rs").join("gui_state.json");
        if legacy.exists() {
            if let Ok(cfg) = load_gui_config_from(&legacy) {
                return cfg;
            }
        }
    }
    GuiConfig::default()
}

pub fn load_gui_config_from(path: &std::path::Path) -> Result<GuiConfig> {
    let content = fs::read_to_string(path)?;
    let mut cfg: GuiConfig = serde_json::from_str(&content)?;
    dedup_recent_dirs(&mut cfg.recent_editor_dirs);
    Ok(cfg)
}

/// Dizin karşılaştırması için yol anahtarı üretir (Windows'ta harf duyarsız, sondaki ayırıcılar kırpılır).
fn normalize_dir_key(dir: &str) -> String {
    let trimmed = dir.trim();
    let trimmed = if trimmed.len() > 1 {
        let s = trimmed.trim_end_matches(['\\', '/']);
        if s.ends_with(':') {
            trimmed
        } else {
            s
        }
    } else {
        trimmed
    };
    #[cfg(target_os = "windows")]
    {
        trimmed.replace('/', "\\").to_lowercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        trimmed.to_string()
    }
}

/// Son açılan klasör listesini sırasını koruyarak tekilleştirir (ilk/en yeni kayıt tutulur).
pub fn dedup_recent_dirs(dirs: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| {
        let trimmed = d.trim();
        if trimmed.is_empty() {
            return false;
        }
        seen.insert(normalize_dir_key(trimmed))
    });
}

pub fn save_gui_config(cfg: &GuiConfig) -> Result<()> {
    let path = gui_config_path();
    save_gui_config_to(&path, cfg)
}

/// Yapılandırmayı süreç içi kilit ve geçici dosya + rename ile atomik olarak kaydeder.
/// Böylece eşzamanlı kayıtlarda dosyanın yarım/bozuk yazılması engellenir.
pub fn save_gui_config_to(path: &std::path::Path, cfg: &GuiConfig) -> Result<()> {
    let _guard = CONFIG_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_string_pretty(cfg)?;
    let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("gui_state.json");
    let tmp_path = path.with_file_name(format!("{}.tmp.{}.{}", file_name, pid, seq));
    if let Err(err) = fs::write(&tmp_path, json.as_bytes()) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legacy_config_defaults() {
        let legacy_json = r#"{
            "dark_mode": true,
            "language": "tr",
            "favorites": ["request", "json"],
            "editor_font_size": 16.0
        }"#;
        let cfg: GuiConfig = serde_json::from_str(legacy_json).expect("legacy json parse");
        assert!(cfg.dark_mode);
        assert_eq!(cfg.language, "tr");
        assert_eq!(cfg.favorites, vec!["request", "json"]);
        assert_eq!(cfg.editor_font_size, Some(16.0));
        assert!(cfg.window_bounds.is_none());
        assert!(cfg.toolkit_collapsed_groups.is_none());
        assert!(cfg.editor_workspaces.is_empty());
        assert!(cfg.fm_view_mode.is_none());
        assert!(cfg.fm_sort_col.is_none());
        assert!(cfg.fm_sort_order.is_none());
        assert!(cfg.fm_show_hidden.is_none());
        assert!(cfg.fm_info_open.is_none());
    }

    #[test]
    fn test_atomic_save_and_roundtrip() {
        let unique = format!(
            "zez_cfg_test_{}_{}.json",
            std::process::id(),
            TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(unique);
        let mut cfg = GuiConfig {
            dark_mode: false,
            language: "en".to_string(),
            window_bounds: Some(SavedWindowBounds {
                mode: "maximized".to_string(),
                x: 40.0,
                y: 50.0,
                width: 1440.0,
                height: 900.0,
            }),
            favorites: vec!["hash".to_string()],
            toolkit_active_page: Some("json".to_string()),
            toolkit_collapsed_groups: Some(vec![]),
            toolkit_sidebar_collapsed: Some(false),
            toolkit_split_layout: Some(true),
            toolkit_main_split_width: Some(512.0),
            editor_font_size: Some(18.0),
            editor_word_wrap: Some(true),
            editor_show_line_numbers: Some(false),
            editor_show_hidden: Some(true),
            editor_ignore_noisy_dirs: Some(false),
            editor_tree_width: Some(320.0),
            editor_terminal_open: Some(true),
            editor_terminal_height: Some(280.0),
            editor_terminal_shell: Some("PowerShell".to_string()),
            editor_launch_action: Some("build".to_string()),
            last_editor_active_file: Some("src/main.rs".to_string()),
            fm_view_mode: Some("grid".to_string()),
            fm_sort_col: Some("modified".to_string()),
            fm_sort_order: Some("desc".to_string()),
            fm_show_hidden: Some(true),
            fm_info_open: Some(true),
            ..Default::default()
        };
        cfg.editor_workspaces.insert(
            "D:\\proj".to_string(),
            SavedEditorWorkspace {
                expanded_dirs: vec!["D:\\proj".to_string(), "D:\\proj\\src".to_string()],
                open_files: vec!["D:\\proj\\src\\main.rs".to_string()],
                active_file: Some("D:\\proj\\src\\main.rs".to_string()),
            },
        );

        save_gui_config_to(&path, &cfg).expect("ilk kayıt");
        let loaded = load_gui_config_from(&path).expect("yeniden okuma");
        assert_eq!(loaded.window_bounds, cfg.window_bounds);
        assert_eq!(loaded.favorites, vec!["hash"]);
        assert_eq!(loaded.toolkit_active_page.as_deref(), Some("json"));
        assert_eq!(loaded.toolkit_collapsed_groups, Some(vec![]));
        assert_eq!(loaded.toolkit_main_split_width, Some(512.0));
        assert_eq!(loaded.editor_font_size, Some(18.0));
        assert_eq!(loaded.editor_word_wrap, Some(true));
        assert_eq!(loaded.editor_show_line_numbers, Some(false));
        assert_eq!(loaded.editor_tree_width, Some(320.0));
        assert_eq!(loaded.editor_terminal_height, Some(280.0));
        assert_eq!(loaded.editor_terminal_shell.as_deref(), Some("PowerShell"));
        assert_eq!(loaded.editor_workspaces, cfg.editor_workspaces);
        assert_eq!(loaded.fm_view_mode.as_deref(), Some("grid"));
        assert_eq!(loaded.fm_sort_col.as_deref(), Some("modified"));
        assert_eq!(loaded.fm_sort_order.as_deref(), Some("desc"));
        assert_eq!(loaded.fm_show_hidden, Some(true));
        assert_eq!(loaded.fm_info_open, Some(true));

        // Üzerine yazma testi (geçici dosya kalmamalı)
        cfg.editor_font_size = Some(20.0);
        save_gui_config_to(&path, &cfg).expect("ikinci kayıt");
        let loaded2 = load_gui_config_from(&path).expect("ikinci okuma");
        assert_eq!(loaded2.editor_font_size, Some(20.0));

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_dedup_recent_dirs_preserves_order() {
        let mut dirs = vec![
            "D:\\zez".to_string(),
            "D:\\other".to_string(),
            "D:\\zez".to_string(),
            "  ".to_string(),
            "D:\\zez\\".to_string(),
        ];
        #[cfg(target_os = "windows")]
        dirs.push("d:/zez".to_string());
        dedup_recent_dirs(&mut dirs);
        assert_eq!(dirs, vec!["D:\\zez", "D:\\other"]);
    }
}
