//! `fm` alt komutu: Dosya Yöneticisi CLI arayüzü (`ls`, `info`, `cp`, `mv`, `dup`, `mkdir`, `touch`, `rm`, `open`, `reveal`, `drives`, `gui`).

use super::prelude::*;
use anyhow::Context;

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum FmSortArg {
    Name,
    Modified,
    Type,
    Size,
}

impl From<FmSortArg> for FileManagerSortColumn {
    fn from(value: FmSortArg) -> Self {
        match value {
            FmSortArg::Name => Self::Name,
            FmSortArg::Modified => Self::Modified,
            FmSortArg::Type => Self::Type,
            FmSortArg::Size => Self::Size,
        }
    }
}

#[derive(Subcommand)]
pub enum FmAction {
    /// Dizindeki dosya ve klasörleri sıralı listeler
    Ls {
        #[arg(default_value = ".")]
        path: String,
        /// Gizli dosya ve klasörleri de göster
        #[arg(short = 'a', long)]
        all: bool,
        /// Ad filtresi
        #[arg(short, long, default_value = "")]
        filter: String,
        /// Sıralama sütunu
        #[arg(long, value_enum, default_value = "name")]
        sort: FmSortArg,
        /// Azalan (DESC) sıralama
        #[arg(long)]
        desc: bool,
    },
    /// Dosya veya klasörün ayrıntılı özelliklerini gösterir
    Info { path: String },
    /// Öğeleri hedef klasöre yinelemeli olarak kopyalar (çakışmada benzersiz ad üretir)
    Cp {
        sources: Vec<String>,
        #[arg(long)]
        to: String,
    },
    /// Öğeleri hedef klasöre taşır
    Mv {
        sources: Vec<String>,
        #[arg(long)]
        to: String,
    },
    /// Seçili öğelerin bulundukları dizinde birer kopyasını oluşturur
    Dup { paths: Vec<String> },
    /// Yeni klasör oluşturur
    Mkdir { path: String },
    /// Yeni boş dosya oluşturur
    Touch { path: String },
    /// Dosya veya klasörleri siler
    Rm { paths: Vec<String> },
    /// Dosya veya klasörü sistem varsayılan uygulamasıyla açar
    Open { path: String },
    /// Dosya veya klasörü sistem dosya yöneticisinde (Explorer/Finder) gösterir
    Reveal { path: String },
    /// Sistem sürücü köklerini listeler
    Drives,
    /// Bağımsız `zez-gui` Dosya Yöneticisi penceresini başlatır
    Gui {
        #[arg(default_value = ".")]
        path: String,
    },
}

pub async fn run(action: FmAction) -> Result<()> {
    match action {
        FmAction::Ls {
            path,
            all,
            filter,
            sort,
            desc,
        } => {
            let dir = Path::new(&path);
            let order = if desc {
                FileManagerSortOrder::Desc
            } else {
                FileManagerSortOrder::Asc
            };
            let entries = list_file_manager_dir(dir, all, &filter, sort.into(), order)?;
            let json_items: Vec<serde_json::Value> = entries
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "name": e.name,
                        "path": e.path.to_string_lossy(),
                        "is_dir": e.is_dir,
                        "is_hidden": e.is_hidden,
                        "size": e.size,
                        "kind": e.kind_label,
                        "modified": format_file_manager_time(e.modified),
                    })
                })
                .collect();
            emit_data(&json_items);
            if entries.is_empty() {
                out!("(klasör boş)");
            } else {
                for e in &entries {
                    let kind = if e.is_dir { "DIR " } else { "FILE" };
                    let size_s = if e.is_dir {
                        "-".to_string()
                    } else {
                        format_bytes(e.size)
                    };
                    out!(
                        "{}  {:>10}  {}  {}  {}",
                        kind,
                        size_s,
                        format_file_manager_time(e.modified),
                        e.name,
                        if e.is_hidden { "(gizli)" } else { "" }
                    );
                }
            }
        }
        FmAction::Info { path } => {
            let props = inspect_file_manager_entry(Path::new(&path))?;
            emit_data(&serde_json::json!({
                "path": props.path.to_string_lossy(),
                "name": props.name,
                "is_dir": props.is_dir,
                "is_hidden": props.is_hidden,
                "readonly": props.readonly,
                "kind": props.kind_label,
                "total_size": props.total_size,
                "file_count": props.file_count,
                "dir_count": props.dir_count,
                "truncated": props.truncated,
                "modified": format_file_manager_time(props.modified),
                "created": format_file_manager_time(props.created),
            }));
            out!("Ad:         {}", props.name);
            out!("Yol:        {}", props.path.display());
            out!("Tür:        {}", props.kind_label);
            let sz = if props.truncated {
                format!("≥ {}", format_bytes(props.total_size))
            } else {
                format_bytes(props.total_size)
            };
            out!("Boyut:      {}", sz);
            if props.is_dir {
                out!(
                    "İçerik:     {} dosya, {} klasör",
                    props.file_count,
                    props.dir_count
                );
            }
            out!("Değiştirme: {}", format_file_manager_time(props.modified));
            out!("Oluşturma:  {}", format_file_manager_time(props.created));
            out!(
                "Öznitelik:  salt_okunur={}, gizli={}",
                props.readonly,
                props.is_hidden
            );
        }
        FmAction::Cp { sources, to } => {
            if sources.is_empty() {
                bail!("En az bir kaynak yol belirtin.");
            }
            let cb = FileManagerClipboard {
                op: FileManagerClipboardOp::Copy,
                paths: sources.into_iter().map(PathBuf::from).collect(),
            };
            let created = paste_file_manager_entries(&cb, Path::new(&to))?;
            emit_data(
                &created
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect::<Vec<_>>(),
            );
            for p in &created {
                out!("✓ Kopyalandı: {}", p.display());
            }
        }
        FmAction::Mv { sources, to } => {
            if sources.is_empty() {
                bail!("En az bir kaynak yol belirtin.");
            }
            let cb = FileManagerClipboard {
                op: FileManagerClipboardOp::Cut,
                paths: sources.into_iter().map(PathBuf::from).collect(),
            };
            let moved = paste_file_manager_entries(&cb, Path::new(&to))?;
            emit_data(
                &moved
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect::<Vec<_>>(),
            );
            for p in &moved {
                out!("✓ Taşındı: {}", p.display());
            }
        }
        FmAction::Dup { paths } => {
            if paths.is_empty() {
                bail!("En az bir yol belirtin.");
            }
            let list: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
            let created = duplicate_file_manager_entries(&list)?;
            emit_data(
                &created
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect::<Vec<_>>(),
            );
            for p in &created {
                out!("✓ Çoğaltıldı: {}", p.display());
            }
        }
        FmAction::Mkdir { path } => {
            let p = Path::new(&path);
            create_editor_dir(p)?;
            emit_data(&serde_json::json!({ "created": path }));
            out!("✓ Klasör oluşturuldu: {}", p.display());
        }
        FmAction::Touch { path } => {
            let p = Path::new(&path);
            create_editor_file(p)?;
            emit_data(&serde_json::json!({ "created": path }));
            out!("✓ Dosya oluşturuldu: {}", p.display());
        }
        FmAction::Rm { paths } => {
            if paths.is_empty() {
                bail!("En az bir silinecek yol belirtin.");
            }
            let mut deleted = Vec::new();
            for s in &paths {
                let p = Path::new(s);
                delete_editor_entry(p)?;
                deleted.push(s.clone());
                out!("✓ Silindi: {}", p.display());
            }
            emit_data(&deleted);
        }
        FmAction::Open { path } => {
            let p = Path::new(&path);
            open_with_system_default(p)?;
            emit_data(&serde_json::json!({ "opened": path }));
            out!("✓ Sistem uygulamasıyla açıldı: {}", p.display());
        }
        FmAction::Reveal { path } => {
            let p = Path::new(&path);
            reveal_in_system_explorer(p)?;
            emit_data(&serde_json::json!({ "revealed": path }));
            out!("✓ Dosya yöneticisinde gösterildi: {}", p.display());
        }
        FmAction::Drives => {
            let drives = list_file_manager_drives();
            emit_data(
                &drives
                    .iter()
                    .map(|d| d.to_string_lossy().into_owned())
                    .collect::<Vec<_>>(),
            );
            for d in &drives {
                out!("{}", d.display());
            }
        }
        FmAction::Gui { path } => {
            let abs = resolve_absolute_path(Path::new(&path));
            let gui_exe = std::env::current_exe()
                .ok()
                .and_then(|exe| {
                    let sib_name = if cfg!(target_os = "windows") {
                        "zez-gui.exe"
                    } else {
                        "zez-gui"
                    };
                    exe.parent().map(|d| d.join(sib_name))
                })
                .filter(|p| p.is_file())
                .unwrap_or_else(|| {
                    PathBuf::from(if cfg!(target_os = "windows") {
                        "zez-gui.exe"
                    } else {
                        "zez-gui"
                    })
                });
            std::process::Command::new(&gui_exe)
                .args(["--fm", &abs.to_string_lossy()])
                .spawn()
                .with_context(|| {
                    format!(
                        "zez-gui başlatılamadı ({}). GUI derlenmiş olmalı veya PATH içinde bulunmalıdır.",
                        gui_exe.display()
                    )
                })?;
            emit_data(
                &serde_json::json!({ "launched": gui_exe.to_string_lossy(), "path": abs.to_string_lossy() }),
            );
            out!("✓ Dosya Yöneticisi penceresi açılıyor: {}", abs.display());
        }
    }
    Ok(())
}
