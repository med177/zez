pub mod config;
pub mod devtools;
pub mod devtools_extra;
pub mod devtools_more;
pub mod devtools_plus;
pub mod devtools_roadmap;
pub mod editor;
pub mod editor_git;
pub mod editor_github;
pub mod editor_icons;
pub mod editor_launch;
pub mod editor_lsp;
pub mod editor_preview;
pub mod editor_terminal;
pub mod extras;
pub mod file_manager;
pub mod files;
pub mod files_extra;
pub mod files_more;
pub mod files_roadmap;
pub mod network;
pub mod network_extra;
pub mod network_more;
pub mod network_roadmap;
pub mod pipeline;
pub mod plugins;
pub mod plugins_extra;
pub mod settings;
pub mod vector;
pub mod vector_roadmap;

use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

/// Verilen yolu mümkünse tam (mutlak) yola çevirir.
/// Kullanıcıya kaydedilen dosyanın tam olarak nerede olduğunu göstermek için kullanılır.
pub fn resolve_absolute_path(path: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(path) {
        #[cfg(target_os = "windows")]
        {
            let s = canon.to_string_lossy();
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                return PathBuf::from(stripped);
            }
        }
        return canon;
    }
    if path.is_absolute() {
        return path.to_path_buf();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(path),
        Err(_) => path.to_path_buf(),
    }
}

/// Metin parametresi veya dosya yolundan girdi içeriğini okur.
/// Dosya yolu verilirse öncelikle dosyadan UTF-8 olarak okunur.
pub fn resolve_text_or_file(
    text: Option<String>,
    file: Option<&str>,
    field_name: &str,
) -> Result<String> {
    if let Some(path) = file.map(str::trim).filter(|s| !s.is_empty()) {
        return fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("Girdi dosyası okunamadı ({}): {}", path, e));
    }
    match text {
        Some(t) => Ok(t),
        None => anyhow::bail!(
            "Lütfen {} metnini girin veya --file <yol> ile bir dosya belirtin.",
            field_name
        ),
    }
}
