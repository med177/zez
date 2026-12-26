//! Kod editöründen bağımsız ayrı bir pencerede çalışan Windows Explorer benzeri Dosya Yöneticisi.
//!
//! Özellikler:
//! - Kendi bağımsız penceresi (`FileManagerWindowView` + `open_file_manager_window`)
//! - Sol hızlı erişim / sürücü paneli (Kullanıcı, Masaüstü, Belgeler, İndirilenler, Resimler, Sürücüler)
//! - Tıklanabilir breadcrumb adres çubuğu + düzenlenebilir yol modu, ileri/geri/yukarı, canlı filtre
//! - Detaylar tablosu (sıralanabilir sütunlar) ve Izgara (Grid/Tiles) görünüm modu
//! - Çoklu seçim (`Ctrl+Tık`, `Shift+Tık` aralık, `Ctrl+A` tümünü seç)
//! - Kopyala / Kes / Yapıştır / Kopyasını Oluştur / Yeniden Adlandır / Sil (onaylı)
//! - Sıkıştır (ZIP) ve Arşivden Çıkar (ZIP), Yolu Kopyala, Sistemle Aç, Explorer'da Göster
//! - Sağda açılır/kapanır Özellikler (Inspector) paneli (asenkron klasör boyutu + isteğe bağlı SHA-256)
//! - Kendi penceresine özel klavye kısayolları (`Ctrl+C/X/V/A/D/L`, `F2`, `Delete`, `Enter`, `Backspace`, `Alt+←/→/↑`, `F5`)

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

static SHARED_FM_CLIPBOARD: OnceLock<Mutex<Option<FileManagerClipboard>>> = OnceLock::new();
static SHARED_FM_CLIP_EPOCH: AtomicU64 = AtomicU64::new(0);
static SHARED_FM_FS_EPOCH: AtomicU64 = AtomicU64::new(0);
static SHARED_FM_FS_EVENT: OnceLock<Mutex<(u64, Option<PathBuf>)>> = OnceLock::new();
static FM_PREFS_SAVE_GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FmDropOp {
    Move,
    Copy,
    Shortcut,
}

struct FmWindowEntry {
    id: WindowId,
    bounds: Bounds<Pixels>,
    entity: WeakEntity<FileManagerWindowView>,
    current_dir: PathBuf,
}

static SHARED_FM_WINDOWS: OnceLock<Mutex<Vec<FmWindowEntry>>> = OnceLock::new();
static SHARED_FM_ACTIVE_DRAG: OnceLock<Mutex<Option<(WindowId, FileManagerDragPayload)>>> =
    OnceLock::new();

fn register_or_update_fm_window(
    id: WindowId,
    bounds: Bounds<Pixels>,
    entity: WeakEntity<FileManagerWindowView>,
    current_dir: PathBuf,
) {
    if let Ok(mut list) = SHARED_FM_WINDOWS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
    {
        list.retain(|e| e.id != id && e.entity.upgrade().is_some());
        list.push(FmWindowEntry {
            id,
            bounds,
            entity,
            current_dir,
        });
    }
}

fn set_shared_fm_active_drag(source_id: WindowId, payload: FileManagerDragPayload) {
    if let Ok(mut g) = SHARED_FM_ACTIVE_DRAG
        .get_or_init(|| Mutex::new(None))
        .lock()
    {
        *g = Some((source_id, payload));
    }
}

fn peek_shared_fm_active_drag() -> Option<(WindowId, FileManagerDragPayload)> {
    SHARED_FM_ACTIVE_DRAG
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

fn take_shared_fm_active_drag() -> Option<(WindowId, FileManagerDragPayload)> {
    SHARED_FM_ACTIVE_DRAG
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|mut g| g.take())
}

#[cfg(target_os = "windows")]
fn win32_cursor_logical_pos(scale_factor: f32) -> Option<Point<Pixels>> {
    #[repr(C)]
    struct WinPoint {
        x: i32,
        y: i32,
    }
    extern "system" {
        fn GetCursorPos(lp_point: *mut WinPoint) -> i32;
    }
    let mut pt = WinPoint { x: 0, y: 0 };
    // Güvenli Win32 imleç konumu sorgusu; ölçek faktörüyle mantıksal piksele çevrilir.
    let ok = unsafe { GetCursorPos(&mut pt) };
    if ok == 0 {
        return None;
    }
    let scale = if scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    Some(Point::new(px(pt.x as f32 / scale), px(pt.y as f32 / scale)))
}

fn find_other_fm_window_at(
    source_id: WindowId,
    screen_pt: Point<Pixels>,
) -> Option<(WeakEntity<FileManagerWindowView>, PathBuf)> {
    let list = SHARED_FM_WINDOWS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .ok()?;
    list.iter()
        .rev()
        .find(|e| {
            e.id != source_id && e.bounds.contains(&screen_pt) && e.entity.upgrade().is_some()
        })
        .map(|e| (e.entity.clone(), e.current_dir.clone()))
}

fn spawn_cross_window_drag_tracker(source_id: WindowId, scale_factor: f32, cx: &mut App) {
    #[cfg(target_os = "windows")]
    {
        cx.spawn(async move |cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(16))
                .await;
            let Some((active_src, payload)) = peek_shared_fm_active_drag() else {
                let _ = cx.update(|cx| clear_cross_window_drag_previews(None, cx));
                break;
            };
            if active_src != source_id {
                break;
            }
            let Some(screen_pt) = win32_cursor_logical_pos(scale_factor) else {
                continue;
            };
            let _ = cx.update(|cx| {
                // İmleç kaynak pencerenin üzerindeyse diğer pencerelerdeki silik ikonu temizle.
                let over_source = SHARED_FM_WINDOWS
                    .get_or_init(|| Mutex::new(Vec::new()))
                    .lock()
                    .ok()
                    .is_some_and(|list| {
                        list.iter()
                            .any(|e| e.id == source_id && e.bounds.contains(&screen_pt))
                    });
                if over_source {
                    clear_cross_window_drag_previews(None, cx);
                } else {
                    update_cross_window_drag_previews(source_id, screen_pt, &payload, cx);
                }
            });
        })
        .detach();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (source_id, scale_factor, cx);
    }
}

fn update_cross_window_drag_previews(
    source_id: WindowId,
    screen_pt: Point<Pixels>,
    payload: &FileManagerDragPayload,
    cx: &mut App,
) {
    let snapshot: Vec<(WindowId, Bounds<Pixels>, WeakEntity<FileManagerWindowView>)> =
        match SHARED_FM_WINDOWS
            .get_or_init(|| Mutex::new(Vec::new()))
            .lock()
        {
            Ok(list) => list
                .iter()
                .filter(|e| e.id != source_id)
                .map(|e| (e.id, e.bounds, e.entity.clone()))
                .collect(),
            Err(_) => return,
        };
    let mut matched = false;
    for (_, bounds, weak) in snapshot.into_iter().rev() {
        let hit = !matched && bounds.contains(&screen_pt);
        if hit {
            matched = true;
            let local_pt = Point::new(screen_pt.x - bounds.origin.x, screen_pt.y - bounds.origin.y);
            let p_clone = payload.clone();
            let _ = weak.update(cx, |dest, cx| {
                dest.cross_drag_preview = Some((p_clone, local_pt));
                cx.notify();
            });
        } else {
            let _ = weak.update(cx, |dest, cx| {
                if dest.cross_drag_preview.take().is_some() {
                    cx.notify();
                }
            });
        }
    }
}

fn clear_cross_window_drag_previews(skip_id: Option<WindowId>, cx: &mut App) {
    let snapshot: Vec<WeakEntity<FileManagerWindowView>> = match SHARED_FM_WINDOWS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
    {
        Ok(list) => list
            .iter()
            .filter(|e| skip_id != Some(e.id))
            .map(|e| e.entity.clone())
            .collect(),
        Err(_) => return,
    };
    for weak in snapshot {
        let _ = weak.update(cx, |dest, cx| {
            if dest.cross_drag_preview.take().is_some() {
                cx.notify();
            }
        });
    }
}

fn shared_fm_clipboard() -> Option<FileManagerClipboard> {
    SHARED_FM_CLIPBOARD
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

fn set_shared_fm_clipboard(cb: Option<FileManagerClipboard>) {
    if let Ok(mut g) = SHARED_FM_CLIPBOARD.get_or_init(|| Mutex::new(None)).lock() {
        *g = cb;
    }
    SHARED_FM_CLIP_EPOCH.fetch_add(1, Ordering::Relaxed);
}

fn bump_shared_fm_fs_epoch(affected_dir: Option<PathBuf>) {
    let ep = SHARED_FM_FS_EPOCH.fetch_add(1, Ordering::Relaxed) + 1;
    if let Ok(mut g) = SHARED_FM_FS_EVENT
        .get_or_init(|| Mutex::new((0, None)))
        .lock()
    {
        *g = (ep, affected_dir);
    }
}

fn shared_fm_fs_event() -> (u64, Option<PathBuf>) {
    SHARED_FM_FS_EVENT
        .get_or_init(|| Mutex::new((0, None)))
        .lock()
        .ok()
        .map(|g| g.clone())
        .unwrap_or_else(|| (SHARED_FM_FS_EPOCH.load(Ordering::Relaxed), None))
}

impl FileManagerWindowView {
    /// Dosya sistemi değişikliğini etkilenen dizin bilgisiyle diğer pencerelere duyurur.
    fn notify_fs_changed(&mut self, affected_dir: Option<PathBuf>) {
        bump_shared_fm_fs_epoch(affected_dir);
        self.last_fs_epoch = SHARED_FM_FS_EPOCH.load(Ordering::Relaxed);
    }
}

use crate::prelude::*;
use zez::{
    all_fm_commands, create_editor_dir, create_editor_file, create_file_manager_shortcut,
    delete_editor_entry, detect_available_shells, diff_fm_keybindings_from_defaults,
    discover_vscode_icon_theme, duplicate_file_manager_entries, fm_default_keybindings_map,
    format_bytes, format_file_manager_time, format_keystroke_display, inspect_file_manager_entry,
    list_file_manager_dir, list_file_manager_quick_places, load_fm_keybindings, matches_keystroke,
    normalize_keystroke_string, open_external_terminal, open_with_system_default,
    paste_file_manager_entries, rename_editor_entry, render_image_thumbnail_rgba,
    render_pdf_page_png, resolve_fm_keybindings, reveal_in_system_explorer, run_archive,
    run_hash_file, save_fm_keybindings, split_path_breadcrumbs, validate_entry_name,
    zez_fm_keybindings_path, ArchiveAction, FileManagerClipboard, FileManagerClipboardOp,
    FileManagerEntry, FileManagerProperties, FileManagerQuickPlace, FileManagerSortColumn,
    FileManagerSortOrder, HashAlgorithm, VsCodeIconTheme,
};

/// Yeni öğe oluşturma türü.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileManagerNewKind {
    Folder,
    File,
}

/// Dahili sürükle-bırak yükü (taşıma / Ctrl+Kopyala / Alt+Kısayol).
#[derive(Clone, Debug)]
struct FileManagerDragPayload {
    paths: Vec<PathBuf>,
    label: String,
    icon_svg: Option<PathBuf>,
    is_dir: bool,
    count: usize,
}

/// Sürükleme sırasında imleç odak noktasında gösterilen yarı saydam Explorer ikonu.
struct DragGhostView(FileManagerDragPayload);

fn render_drag_ghost_element(
    payload: &FileManagerDragPayload,
    primary: Hsla,
    primary_fg: Hsla,
    fg: Hsla,
    muted: Hsla,
) -> AnyElement {
    let icon_el: AnyElement = if let Some(svg_path) = &payload.icon_svg {
        img(svg_path.clone())
            .size(px(44.))
            .flex_none()
            .into_any_element()
    } else if payload.is_dir {
        Icon::new(IconName::Folder)
            .size(px(44.))
            .flex_none()
            .text_color(primary)
            .into_any_element()
    } else {
        Icon::new(IconName::File)
            .size(px(44.))
            .flex_none()
            .text_color(muted)
            .into_any_element()
    };

    div()
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .max_w(px(120.))
        .opacity(0.6)
        .child(
            div()
                .relative()
                .child(icon_el)
                .when(payload.count > 1, |d| {
                    d.child(
                        div()
                            .absolute()
                            .right(px(-6.))
                            .bottom(px(-2.))
                            .min_w(px(18.))
                            .h(px(18.))
                            .px_1()
                            .rounded_full()
                            .bg(primary)
                            .text_color(primary_fg)
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(payload.count.to_string()),
                    )
                }),
        )
        .child(
            div()
                .w_full()
                .px_1p5()
                .py_0p5()
                .rounded_sm()
                .bg(gpui::black().opacity(0.45))
                .text_xs()
                .text_center()
                .truncate()
                .text_color(fg)
                .child(payload.label.clone()),
        )
        .into_any_element()
}

impl Render for DragGhostView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        render_drag_ghost_element(
            &self.0,
            cx.theme().primary,
            cx.theme().primary_foreground,
            cx.theme().foreground,
            cx.theme().muted_foreground,
        )
    }
}

/// Sağ tık bağlam menüsü durumu.
#[derive(Clone, Debug)]
struct FileManagerContextMenu {
    pos: Point<Pixels>,
    /// `None` ise dosya listesinin boş alanına sağ tıklandı.
    target: Option<PathBuf>,
    is_dir: bool,
}

/// Dosya yöneticisi görünüm modu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileManagerViewMode {
    Details,
    Grid,
}

impl FileManagerViewMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Details => "details",
            Self::Grid => "grid",
        }
    }

    fn from_config_str(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some(s) if s.eq_ignore_ascii_case("grid") => Self::Grid,
            _ => Self::Details,
        }
    }
}

fn is_zip_archive(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("zip"))
}

fn is_image_preview_ext(ext: &str) -> bool {
    matches!(
        ext,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg"
    )
}

fn is_video_ext(ext: &str) -> bool {
    matches!(
        ext,
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "flv" | "m4v"
    )
}

fn is_pdf_ext(ext: &str) -> bool {
    ext == "pdf"
}

fn is_text_preview_ext(ext: &str) -> bool {
    matches!(
        ext,
        "txt"
            | "md"
            | "markdown"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "py"
            | "json"
            | "jsonc"
            | "toml"
            | "yaml"
            | "yml"
            | "html"
            | "htm"
            | "css"
            | "scss"
            | "xml"
            | "csv"
            | "log"
            | "ini"
            | "cfg"
            | "conf"
            | "sh"
            | "ps1"
            | "bat"
            | "cmd"
            | "sql"
            | "go"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "java"
    )
}

fn read_text_preview_snippet(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = [0u8; 640];
    let n = file.read(&mut buf).ok()?;
    if n == 0 || buf[..n].contains(&0) {
        return None;
    }
    let text = String::from_utf8_lossy(&buf[..n]);
    let snippet: Vec<&str> = text.lines().take(6).collect();
    let joined = snippet.join("\n").trim().to_string();
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

fn decode_png_to_bgra(png_bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut rgba = image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let frame = image::Frame::new(rgba);
    Some(Arc::new(RenderImage::new(vec![frame])))
}

fn decode_rgba_to_bgra(width: u32, height: u32, mut raw: Vec<u8>) -> Option<Arc<RenderImage>> {
    for pixel in raw.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let rgba = image::RgbaImage::from_raw(width, height, raw)?;
    let frame = image::Frame::new(rgba);
    Some(Arc::new(RenderImage::new(vec![frame])))
}

fn render_entry_icon_static(
    entry: &FileManagerEntry,
    size: f32,
    icon_theme: Option<&VsCodeIconTheme>,
    dark_mode: bool,
    muted: Hsla,
    primary: Hsla,
) -> AnyElement {
    if let Some(svg_path) =
        icon_theme.and_then(|t| t.resolve_icon(&entry.name, entry.is_dir, false, dark_mode))
    {
        img(svg_path.to_path_buf())
            .size(px(size))
            .flex_none()
            .into_any_element()
    } else if entry.is_dir {
        Icon::new(IconName::Folder)
            .size(px(size))
            .flex_none()
            .text_color(primary)
            .into_any_element()
    } else {
        Icon::new(IconName::File)
            .size(px(size))
            .flex_none()
            .text_color(muted)
            .into_any_element()
    }
}

/// Bağımsız Dosya Yöneticisi penceresini açar.
pub(crate) fn open_file_manager_window(
    initial_dir: Option<PathBuf>,
    dark_mode: bool,
    lang: Lang,
    cx: &mut App,
) {
    let title = if lang == Lang::En {
        "zez — File Manager"
    } else {
        "zez — Dosya Yöneticisi"
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1080.), px(720.)),
            cx,
        ))),
        window_min_size: Some(size(px(640.), px(420.))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..Default::default()
        }),
        ..Default::default()
    };

    gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| FileManagerWindowView::new(initial_dir, dark_mode, lang, window, cx))
    })
    .detach();
}

/// Kod editöründen tamamen bağımsız Dosya Yöneticisi kök pencere görünümü.
pub(crate) struct FileManagerWindowView {
    dark_mode: bool,
    lang: Lang,
    focus_handle: FocusHandle,
    icon_theme: Option<VsCodeIconTheme>,
    current_dir: PathBuf,
    history: Vec<PathBuf>,
    history_idx: usize,
    entries: Vec<FileManagerEntry>,
    loading: bool,
    error: Option<String>,
    status_message: Option<String>,
    show_hidden: bool,
    view_mode: FileManagerViewMode,
    editing_address: bool,
    sort_col: FileManagerSortColumn,
    sort_order: FileManagerSortOrder,
    selected_paths: Vec<PathBuf>,
    anchor_path: Option<PathBuf>,
    clipboard: Option<FileManagerClipboard>,
    quick_places: Vec<FileManagerQuickPlace>,
    address_input: Entity<InputState>,
    filter_input: Entity<InputState>,
    new_item_kind: Option<FileManagerNewKind>,
    new_item_input: Entity<InputState>,
    rename_target: Option<PathBuf>,
    rename_input: Entity<InputState>,
    confirm_delete: Vec<PathBuf>,
    last_click: Option<(PathBuf, Instant)>,
    refresh_gen: u64,
    // Sağ Özellikler (Inspector) paneli
    info_open: bool,
    info_loading: bool,
    info_gen: u64,
    info_props: Option<FileManagerProperties>,
    info_hash: Option<(PathBuf, String)>,
    info_hash_loading: bool,
    // Izgara ve Özellikler önizleme önbelleği
    thumb_images: HashMap<PathBuf, Arc<RenderImage>>,
    thumb_snippets: HashMap<PathBuf, String>,
    thumb_loading: HashSet<PathBuf>,
    thumb_gen: u64,
    context_menu: Option<FileManagerContextMenu>,
    // Dosya Yöneticisi özelleştirilebilir kısayollar & Ayarlar modalı
    keybindings: BTreeMap<String, String>,
    settings_open: bool,
    recording_cmd: Option<String>,
    last_clip_epoch: u64,
    last_fs_epoch: u64,
    scroll_handle: ScrollHandle,
    rows_scroll_handle: UniformListScrollHandle,
    /// Başka bir `FileManagerWindowView` penceresinden sürüklenip bu pencere üzerinde gezdirilen önizleme.
    cross_drag_preview: Option<(FileManagerDragPayload, Point<Pixels>)>,
    _subs: Vec<Subscription>,
}

impl FileManagerWindowView {
    pub(crate) fn new(
        initial_dir: Option<PathBuf>,
        dark_mode: bool,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let is_en = lang == Lang::En;
        let address_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(if is_en {
                "Enter folder path…"
            } else {
                "Klasör yolu girin…"
            })
        });
        let filter_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(if is_en { "Filter…" } else { "Filtre…" })
        });
        let new_item_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(if is_en {
                "Enter name…"
            } else {
                "Ad girin…"
            })
        });
        let rename_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(if is_en {
                "New name…"
            } else {
                "Yeni ad…"
            })
        });

        let sub_addr = cx.subscribe_in(
            &address_input,
            window,
            |this, state, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    let raw = state.read(cx).value().to_string();
                    let trimmed = raw.trim();
                    this.editing_address = false;
                    if !trimmed.is_empty() {
                        let target = PathBuf::from(trimmed);
                        this.navigate_to(target, true, window, cx);
                    } else {
                        cx.notify();
                    }
                }
            },
        );
        let sub_filter = cx.subscribe(&filter_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.refresh_entries(cx);
            }
        });
        let sub_new = cx.subscribe_in(
            &new_item_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.confirm_new_item(cx);
                }
            },
        );
        let sub_rename = cx.subscribe_in(
            &rename_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.confirm_rename(cx);
                }
            },
        );

        let start_dir = initial_dir
            .filter(|p| p.is_dir())
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        let addr_text = start_dir.display().to_string();
        address_input.update(cx, |state, cx| state.set_value(addr_text, window, cx));

        let quick_places = list_file_manager_quick_places();
        let cfg = zez::load_gui_config();
        let saved_view_mode = FileManagerViewMode::from_config_str(cfg.fm_view_mode.as_deref());
        let saved_sort_col = FileManagerSortColumn::from_config_str(cfg.fm_sort_col.as_deref());
        let saved_sort_order = FileManagerSortOrder::from_config_str(cfg.fm_sort_order.as_deref());
        let saved_show_hidden = cfg.fm_show_hidden.unwrap_or(false);
        let saved_info_open = cfg.fm_info_open.unwrap_or(false);

        let mut view = Self {
            dark_mode,
            lang,
            focus_handle: cx.focus_handle(),
            icon_theme: None,
            current_dir: start_dir.clone(),
            history: vec![start_dir],
            history_idx: 0,
            entries: Vec::new(),
            loading: false,
            error: None,
            status_message: None,
            show_hidden: saved_show_hidden,
            view_mode: saved_view_mode,
            editing_address: false,
            sort_col: saved_sort_col,
            sort_order: saved_sort_order,
            selected_paths: Vec::new(),
            anchor_path: None,
            clipboard: None,
            quick_places,
            address_input,
            filter_input,
            new_item_kind: None,
            new_item_input,
            rename_target: None,
            rename_input,
            confirm_delete: Vec::new(),
            last_click: None,
            refresh_gen: 0,
            info_open: saved_info_open,
            info_loading: false,
            info_gen: 0,
            info_props: None,
            info_hash: None,
            info_hash_loading: false,
            thumb_images: HashMap::new(),
            thumb_snippets: HashMap::new(),
            thumb_loading: HashSet::new(),
            thumb_gen: 0,
            context_menu: None,
            keybindings: resolve_fm_keybindings(&load_fm_keybindings()),
            settings_open: false,
            recording_cmd: None,
            last_clip_epoch: SHARED_FM_CLIP_EPOCH.load(Ordering::Relaxed),
            last_fs_epoch: SHARED_FM_FS_EPOCH.load(Ordering::Relaxed),
            scroll_handle: ScrollHandle::new(),
            rows_scroll_handle: UniformListScrollHandle::new(),
            cross_drag_preview: None,
            _subs: vec![sub_addr, sub_filter, sub_new, sub_rename],
        };

        view.refresh_entries(cx);
        if view.info_open {
            view.refresh_inspector(cx);
        }
        view.focus_handle.focus(window, cx);

        // Açık diğer Dosya Yöneticisi pencereleriyle pano & dosya listesi senkronizasyonu.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(450))
                .await;
            let keep = this
                .update(cx, |v, cx| {
                    let clip_ep = SHARED_FM_CLIP_EPOCH.load(Ordering::Relaxed);
                    if clip_ep != v.last_clip_epoch {
                        v.last_clip_epoch = clip_ep;
                        v.clipboard = shared_fm_clipboard();
                        cx.notify();
                    }
                    let (fs_ep, affected_dir) = shared_fm_fs_event();
                    if fs_ep != v.last_fs_epoch {
                        let prev = v.last_fs_epoch;
                        v.last_fs_epoch = fs_ep;
                        // Birden fazla olay kaçırıldıysa veya hedef dizin genel/eşleşiyorsa yenile.
                        let should_refresh = fs_ep > prev + 1
                            || affected_dir
                                .as_ref()
                                .is_none_or(|dir| dir == &v.current_dir);
                        if should_refresh {
                            v.refresh_entries(cx);
                        }
                    }
                })
                .is_ok();
            if !keep {
                break;
            }
        })
        .detach();

        // VS Code dosya ikon temasını arka planda yükle (UI'ı bloke etmez).
        cx.spawn(async move |this, cx| {
            let theme = cx
                .background_executor()
                .spawn(async move { discover_vscode_icon_theme() })
                .await;
            if let Some(t) = theme {
                let _ = this.update(cx, |v, cx| {
                    v.icon_theme = Some(t);
                    cx.notify();
                });
            }
        })
        .detach();

        view
    }

    fn has_inline_input(&self) -> bool {
        self.editing_address || self.new_item_kind.is_some() || self.rename_target.is_some()
    }

    fn handle_keystroke(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let raw_key = ev.keystroke.key.trim().to_ascii_lowercase();
        let m = ev.keystroke.modifiers;

        // 1) Ayarlar modalında kısayol kaydetme modu aktifse tuşu yakala.
        if let Some(cmd_id) = self.recording_cmd.clone() {
            if matches!(
                raw_key.as_str(),
                "control" | "ctrl" | "shift" | "alt" | "meta" | "super" | "command" | ""
            ) {
                return true;
            }
            if raw_key == "escape" {
                self.recording_cmd = None;
                cx.notify();
                return true;
            }
            if raw_key == "backspace" || raw_key == "delete" {
                self.keybindings.insert(cmd_id, String::new());
                let overrides = diff_fm_keybindings_from_defaults(&self.keybindings);
                let _ = save_fm_keybindings(&overrides);
                self.recording_cmd = None;
                cx.notify();
                return true;
            }
            let mut parts: Vec<String> = Vec::new();
            if m.control {
                parts.push("ctrl".to_string());
            }
            if m.alt {
                parts.push("alt".to_string());
            }
            if m.shift {
                parts.push("shift".to_string());
            }
            if m.platform {
                parts.push("meta".to_string());
            }
            parts.push(raw_key);
            let spec = normalize_keystroke_string(&parts.join("+"));
            if !spec.is_empty() {
                self.keybindings.insert(cmd_id, spec);
                let overrides = diff_fm_keybindings_from_defaults(&self.keybindings);
                let _ = save_fm_keybindings(&overrides);
            }
            self.recording_cmd = None;
            cx.notify();
            return true;
        }

        if raw_key == "escape" {
            if self.settings_open {
                self.settings_open = false;
                self.recording_cmd = None;
                cx.notify();
                return true;
            }
            if self.context_menu.is_some() {
                self.context_menu = None;
                cx.notify();
                return true;
            }
            if self.editing_address {
                self.editing_address = false;
                self.focus_handle.focus(window, cx);
                cx.notify();
                return true;
            }
            if self.new_item_kind.is_some() {
                self.new_item_kind = None;
                self.focus_handle.focus(window, cx);
                cx.notify();
                return true;
            }
            if self.rename_target.is_some() {
                self.rename_target = None;
                self.focus_handle.focus(window, cx);
                cx.notify();
                return true;
            }
            if !self.confirm_delete.is_empty() {
                self.confirm_delete.clear();
                self.focus_handle.focus(window, cx);
                cx.notify();
                return true;
            }
            return false;
        }

        if !self.confirm_delete.is_empty() && !self.has_inline_input() {
            if raw_key == "enter" {
                self.confirm_delete(cx);
                self.focus_handle.focus(window, cx);
                return true;
            }
            if raw_key == "escape" {
                self.confirm_delete.clear();
                self.focus_handle.focus(window, cx);
                cx.notify();
                return true;
            }
            return true;
        }

        if self.settings_open || self.has_inline_input() {
            return false;
        }

        let is_filter_focused = self
            .filter_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let is_fn_key = raw_key.len() >= 2
            && raw_key.starts_with('f')
            && raw_key[1..].chars().all(|c| c.is_ascii_digit());
        if is_filter_focused && !is_fn_key && !m.alt {
            return false;
        }

        // 2) Özelleştirilebilir Explorer kısayol tablosundan eşleşen komutu bul.
        let mut matched: Option<&str> = None;
        for cmd in all_fm_commands() {
            if let Some(spec) = self.keybindings.get(cmd.id) {
                if let Some(parsed) = zez::parse_keystroke(spec) {
                    if matches_keystroke(&parsed, &raw_key, m.control, m.shift, m.alt, m.platform) {
                        matched = Some(cmd.id);
                        break;
                    }
                }
            }
        }

        if let Some(cmd_id) = matched {
            return match cmd_id {
                "fm.open" => {
                    if let Some(p) = self.selected_paths.first().cloned() {
                        self.open_entry(p, window, cx);
                        true
                    } else {
                        false
                    }
                }
                "fm.rename" => {
                    self.start_rename(window, cx);
                    true
                }
                "fm.delete" => {
                    if !self.selected_paths.is_empty() {
                        self.request_delete(cx);
                        true
                    } else {
                        false
                    }
                }
                "fm.permanentDelete" => {
                    if !self.selected_paths.is_empty() {
                        self.confirm_delete = self.selected_paths.clone();
                        self.confirm_delete(cx);
                        true
                    } else {
                        false
                    }
                }
                "fm.newFolder" => {
                    self.start_new_item(FileManagerNewKind::Folder, window, cx);
                    true
                }
                "fm.properties" => {
                    self.info_open = true;
                    self.refresh_inspector(cx);
                    cx.notify();
                    true
                }
                "fm.search" => {
                    self.filter_input.update(cx, |s, cx| s.focus(window, cx));
                    cx.notify();
                    true
                }
                "fm.editAddress" => {
                    self.enter_address_edit(window, cx);
                    true
                }
                "fm.refresh" => {
                    self.refresh_entries(cx);
                    true
                }
                "fm.goBack" => {
                    self.go_back(window, cx);
                    true
                }
                "fm.goForward" => {
                    self.go_forward(window, cx);
                    true
                }
                "fm.goUp" => {
                    self.go_up(window, cx);
                    true
                }
                "fm.selectAll" => {
                    self.select_all(cx);
                    true
                }
                "fm.copy" => {
                    self.copy_selected(FileManagerClipboardOp::Copy, cx);
                    true
                }
                "fm.cut" => {
                    self.copy_selected(FileManagerClipboardOp::Cut, cx);
                    true
                }
                "fm.paste" => {
                    self.paste(cx);
                    true
                }
                "fm.duplicate" => {
                    self.duplicate_selected(cx);
                    true
                }
                _ => false,
            };
        }

        // 3) Klasik yardımcı kısayollar (`Backspace` üst klasör, `Ctrl+L` adres çubuğu).
        let ctrl = m.control || m.platform;
        if ctrl && !m.alt && raw_key == "l" {
            self.enter_address_edit(window, cx);
            return true;
        }
        if !ctrl && !m.alt && !m.shift && raw_key == "backspace" {
            self.go_up(window, cx);
            return true;
        }

        false
    }

    fn enter_address_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let addr_text = self.current_dir.display().to_string();
        self.editing_address = true;
        self.address_input.update(cx, |state, cx| {
            state.set_value(addr_text, window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    fn select_all(&mut self, cx: &mut Context<Self>) {
        self.selected_paths = self.entries.iter().map(|e| e.path.clone()).collect();
        self.status_message = Some(if self.lang == Lang::En {
            format!("Selected all ({} items).", self.selected_paths.len())
        } else {
            format!("Tümü seçildi ({} öğe).", self.selected_paths.len())
        });
        cx.notify();
    }

    fn navigate_to(
        &mut self,
        target: PathBuf,
        push_history: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !target.exists() {
            self.error = Some(if self.lang == Lang::En {
                format!("Path not found: {}", target.display())
            } else {
                format!("Yol bulunamadı: {}", target.display())
            });
            cx.notify();
            return;
        }
        if !target.is_dir() {
            self.open_entry(target, window, cx);
            return;
        }
        if push_history {
            let next_idx = self.history_idx + 1;
            if next_idx < self.history.len() {
                self.history.truncate(next_idx);
            }
            if self.history.last() != Some(&target) {
                self.history.push(target.clone());
                self.history_idx = self.history.len() - 1;
            }
        }
        self.current_dir = target.clone();
        self.selected_paths.clear();
        self.anchor_path = None;
        self.error = None;
        self.editing_address = false;
        self.new_item_kind = None;
        self.rename_target = None;
        self.confirm_delete.clear();
        self.thumb_gen = self.thumb_gen.wrapping_add(1);
        self.thumb_images.clear();
        self.thumb_snippets.clear();
        self.thumb_loading.clear();
        self.context_menu = None;
        let addr_text = target.display().to_string();
        self.address_input
            .update(cx, |state, cx| state.set_value(addr_text, window, cx));
        self.refresh_entries(cx);
        if self.info_open {
            self.refresh_inspector(cx);
        }
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.history_idx == 0 {
            return;
        }
        self.history_idx -= 1;
        if let Some(target) = self.history.get(self.history_idx).cloned() {
            self.navigate_to(target, false, window, cx);
        }
    }

    fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.history_idx + 1 >= self.history.len() {
            return;
        }
        self.history_idx += 1;
        if let Some(target) = self.history.get(self.history_idx).cloned() {
            self.navigate_to(target, false, window, cx);
        }
    }

    fn go_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(parent) = self.current_dir.parent().map(Path::to_path_buf) {
            self.navigate_to(parent, true, window, cx);
        }
    }

    fn refresh_entries(&mut self, cx: &mut Context<Self>) {
        self.refresh_gen = self.refresh_gen.wrapping_add(1);
        let gen = self.refresh_gen;
        let dir = self.current_dir.clone();
        let show_hidden = self.show_hidden;
        let filter = self.filter_input.read(cx).value().to_string();
        let sort_col = self.sort_col;
        let sort_order = self.sort_order;
        self.loading = true;
        self.error = None;
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = list_file_manager_dir(&dir, show_hidden, &filter, sort_col, sort_order);
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let res = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(16))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| {
                if view.refresh_gen != gen {
                    return;
                }
                view.loading = false;
                match res {
                    Ok(list) => {
                        view.entries = list;
                        view.selected_paths
                            .retain(|p| view.entries.iter().any(|e| &e.path == p));
                        view.schedule_grid_previews(cx);
                    }
                    Err(e) => {
                        view.entries.clear();
                        view.error = Some(e.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_inspector(&mut self, cx: &mut Context<Self>) {
        if !self.info_open {
            return;
        }
        let target = self
            .selected_paths
            .first()
            .cloned()
            .unwrap_or_else(|| self.current_dir.clone());
        self.info_gen = self.info_gen.wrapping_add(1);
        let gen = self.info_gen;
        self.info_loading = true;
        if self.info_hash.as_ref().is_some_and(|(p, _)| p != &target) {
            self.info_hash = None;
        }
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = inspect_file_manager_entry(&target);
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let res = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(16))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| {
                if view.info_gen != gen {
                    return;
                }
                view.info_loading = false;
                if let Ok(props) = res {
                    view.info_props = Some(props);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn compute_inspector_sha256(&mut self, cx: &mut Context<Self>) {
        let Some(props) = self.info_props.as_ref() else {
            return;
        };
        if props.is_dir {
            return;
        }
        let target = props.path.clone();
        self.info_hash_loading = true;
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        let p_str = target.to_string_lossy().into_owned();
        std::thread::spawn(move || {
            let res = run_hash_file(&p_str, HashAlgorithm::Sha256, None).map(|r| r.digest);
            let _ = tx.send((target, res));
        });

        cx.spawn(async move |this, cx| {
            let (path, res) = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(16))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| {
                view.info_hash_loading = false;
                match res {
                    Ok(digest) => {
                        view.info_hash = Some((path, digest));
                    }
                    Err(e) => {
                        view.error = Some(e.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn handle_item_click(
        &mut self,
        path: PathBuf,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_handle.focus(window, cx);
        let now = Instant::now();
        let is_double = self
            .last_click
            .as_ref()
            .is_some_and(|(p, t)| p == &path && now.duration_since(*t).as_millis() <= 450);
        self.last_click = Some((path.clone(), now));

        if is_double {
            self.open_entry(path, window, cx);
            return;
        }

        if event.modifiers().shift {
            if let Some(anchor) = self.anchor_path.clone() {
                let start = self.entries.iter().position(|e| e.path == anchor);
                let end = self.entries.iter().position(|e| e.path == path);
                if let (Some(a), Some(b)) = (start, end) {
                    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                    self.selected_paths = self.entries[lo..=hi]
                        .iter()
                        .map(|e| e.path.clone())
                        .collect();
                    if self.info_open {
                        self.refresh_inspector(cx);
                    }
                    cx.notify();
                    return;
                }
            }
        }

        if event.modifiers().control || event.modifiers().platform {
            if let Some(pos) = self.selected_paths.iter().position(|p| p == &path) {
                self.selected_paths.remove(pos);
            } else {
                self.selected_paths.push(path.clone());
            }
            self.anchor_path = Some(path);
        } else {
            self.selected_paths = vec![path.clone()];
            self.anchor_path = Some(path);
        }
        if self.info_open {
            self.refresh_inspector(cx);
        }
        cx.notify();
    }

    fn clear_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
        if self.selected_paths.is_empty() && self.anchor_path.is_none() {
            return;
        }
        self.selected_paths.clear();
        self.anchor_path = None;
        self.last_click = None;
        if self.info_open {
            self.refresh_inspector(cx);
        }
        cx.notify();
    }

    fn toggle_sort(&mut self, col: FileManagerSortColumn, cx: &mut Context<Self>) {
        if self.sort_col == col {
            self.sort_order = self.sort_order.toggled();
        } else {
            self.sort_col = col;
            self.sort_order = match col {
                FileManagerSortColumn::Modified | FileManagerSortColumn::Size => {
                    FileManagerSortOrder::Desc
                }
                FileManagerSortColumn::Name | FileManagerSortColumn::Type => {
                    FileManagerSortOrder::Asc
                }
            };
        }
        zez::sort_file_manager_entries(&mut self.entries, self.sort_col, self.sort_order);
        self.persist_view_prefs();
        cx.notify();
    }

    /// Dosya yöneticisinin görsel görünüm ve sıralama tercihlerini arka planda atomik olarak kaydeder.
    pub(crate) fn persist_view_prefs(&self) {
        let seq = FM_PREFS_SAVE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
        let view_mode = self.view_mode.as_str().to_string();
        let sort_col = self.sort_col.as_str().to_string();
        let sort_order = self.sort_order.as_str().to_string();
        let show_hidden = self.show_hidden;
        let info_open = self.info_open;
        std::thread::spawn(move || {
            if FM_PREFS_SAVE_GEN.load(Ordering::SeqCst) != seq {
                return;
            }
            let mut cfg = zez::load_gui_config();
            if FM_PREFS_SAVE_GEN.load(Ordering::SeqCst) != seq {
                return;
            }
            cfg.fm_view_mode = Some(view_mode);
            cfg.fm_sort_col = Some(sort_col);
            cfg.fm_sort_order = Some(sort_order);
            cfg.fm_show_hidden = Some(show_hidden);
            cfg.fm_info_open = Some(info_open);
            let _ = zez::save_gui_config(&cfg);
        });
    }

    fn open_entry(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if path.is_dir() {
            self.navigate_to(path, true, window, cx);
            return;
        }
        match open_with_system_default(&path) {
            Ok(()) => {
                self.status_message = Some(if self.lang == Lang::En {
                    format!(
                        "Opened: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    )
                } else {
                    format!(
                        "Açıldı: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    )
                });
            }
            Err(e) => {
                self.error = Some(e.to_string());
            }
        }
        cx.notify();
    }

    fn open_in_toolkit(&mut self, target: &Path, cx: &mut Context<Self>) {
        let launch_target = if target.exists() {
            target.to_path_buf()
        } else {
            self.current_dir.clone()
        };
        let Ok(exe) = std::env::current_exe() else {
            self.error = Some(if self.lang == Lang::En {
                "Could not locate zez-gui executable.".to_string()
            } else {
                "zez-gui yürütülebilir dosyası bulunamadı.".to_string()
            });
            cx.notify();
            return;
        };
        match std::process::Command::new(&exe)
            .args(["--toolkit", &launch_target.to_string_lossy()])
            .spawn()
        {
            Ok(_) => {
                self.status_message = Some(if self.lang == Lang::En {
                    format!("Opening Toolkit with: {}", launch_target.display())
                } else {
                    format!("Araç Kutusu açılıyor: {}", launch_target.display())
                });
            }
            Err(e) => {
                self.error = Some(e.to_string());
            }
        }
        cx.notify();
    }

    fn open_in_code_editor(&mut self, target: &Path, cx: &mut Context<Self>) {
        let launch_target = if target.exists() {
            target.to_path_buf()
        } else {
            self.current_dir.clone()
        };
        let Ok(exe) = std::env::current_exe() else {
            self.error = Some(if self.lang == Lang::En {
                "Could not locate zez-gui executable.".to_string()
            } else {
                "zez-gui yürütülebilir dosyası bulunamadı.".to_string()
            });
            cx.notify();
            return;
        };
        match std::process::Command::new(&exe)
            .args(["--editor", &launch_target.to_string_lossy()])
            .spawn()
        {
            Ok(_) => {
                self.status_message = Some(if self.lang == Lang::En {
                    format!("Opening Code Editor at: {}", launch_target.display())
                } else {
                    format!("Kod editörü açılıyor: {}", launch_target.display())
                });
            }
            Err(e) => {
                self.error = Some(e.to_string());
            }
        }
        cx.notify();
    }

    fn open_terminal_at(&mut self, target: &Path, cx: &mut Context<Self>) {
        let dir = if target.is_dir() {
            target.to_path_buf()
        } else {
            target
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.current_dir.clone())
        };
        let shells = detect_available_shells();
        let Some(shell) = shells.first() else {
            self.error = Some(if self.lang == Lang::En {
                "No available terminal shell found.".to_string()
            } else {
                "Kullanılabilir terminal kabuğu bulunamadı.".to_string()
            });
            cx.notify();
            return;
        };
        match open_external_terminal(shell, &dir) {
            Ok(()) => {
                self.status_message = Some(if self.lang == Lang::En {
                    format!("Terminal opened at: {}", dir.display())
                } else {
                    format!("Terminal açıldı: {}", dir.display())
                });
            }
            Err(e) => {
                self.error = Some(e.to_string());
            }
        }
        cx.notify();
    }

    fn toggle_language(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lang = match self.lang {
            Lang::Tr => Lang::En,
            Lang::En => Lang::Tr,
        };
        let is_en = self.lang == Lang::En;
        crate::locales::set_active_lang(self.lang);
        let mut cfg = zez::load_gui_config();
        cfg.language = self.lang.code().to_string();
        let _ = zez::save_gui_config(&cfg);
        window.set_window_title(if is_en {
            "zez — File Manager"
        } else {
            "zez — Dosya Yöneticisi"
        });
        self.filter_input.update(cx, |s, cx| {
            s.set_placeholder(if is_en { "Filter…" } else { "Filtre…" }, window, cx);
        });
        self.address_input.update(cx, |s, cx| {
            s.set_placeholder(
                if is_en {
                    "Enter folder path…"
                } else {
                    "Klasör yolu girin…"
                },
                window,
                cx,
            );
        });
        self.status_message = Some(if is_en {
            "Language switched to English.".to_string()
        } else {
            "Dil Türkçe olarak ayarlandı.".to_string()
        });
        cx.notify();
    }
}

impl Render for FileManagerWindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let self_win_id = window.window_handle().window_id();
        register_or_update_fm_window(
            self_win_id,
            window.bounds(),
            cx.entity().downgrade(),
            self.current_dir.clone(),
        );
        let is_en = self.lang == Lang::En;
        let bg = cx.theme().background;
        let sidebar_bg = cx.theme().title_bar;
        let border = cx.theme().border;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;
        let row_hover = cx.theme().list_hover;
        let row_selected = primary.opacity(0.16);
        let warn_bg = cx.theme().danger.opacity(0.12);

        let can_back = self.history_idx > 0;
        let can_forward = self.history_idx + 1 < self.history.len();
        let can_up = self.current_dir.parent().is_some();
        let sel_count = self.selected_paths.len();
        let has_sel = sel_count > 0;
        let has_single_sel = sel_count == 1;
        let single_is_zip = has_single_sel
            && self
                .selected_paths
                .first()
                .is_some_and(|p| is_zip_archive(p));
        let cb_snapshot = self.clipboard.clone().or_else(shared_fm_clipboard);
        let cb_info = cb_snapshot.as_ref().map(|cb| (cb.op, cb.paths.len()));
        let can_paste = cb_info.is_some();

        // --- Adres / Breadcrumb Çubuğu ---
        let address_bar: AnyElement = if self.editing_address {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&self.address_input).small()),
                )
                .child(
                    Button::new("fm-addr-cancel")
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.editing_address = false;
                            cx.notify();
                        })),
                )
                .into_any_element()
        } else {
            let crumbs = split_path_breadcrumbs(&self.current_dir);
            let mut chip_els: Vec<AnyElement> = Vec::with_capacity(crumbs.len() * 2);
            for (i, (label, path)) in crumbs.into_iter().enumerate() {
                if i > 0 {
                    chip_els.push(
                        Icon::new(IconName::ChevronRight)
                            .size(px(12.))
                            .flex_none()
                            .text_color(muted)
                            .into_any_element(),
                    );
                }
                let drop_path = path.clone();
                chip_els.push(
                    div()
                        .id(("fm-crumb", i))
                        .cursor_pointer()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .hover(move |s| s.bg(row_hover))
                        .text_xs()
                        .text_color(fg)
                        .flex_none()
                        .child(label)
                        .drag_over::<FileManagerDragPayload>(move |s, _, _, _| {
                            s.bg(primary.opacity(0.24))
                        })
                        .on_drop(cx.listener(
                            move |this, payload: &FileManagerDragPayload, window, cx| {
                                this.handle_internal_drop(
                                    payload.paths.clone(),
                                    drop_path.clone(),
                                    window,
                                    cx,
                                );
                            },
                        ))
                        .on_mouse_down(MouseButton::Middle, {
                            let mid_path = path.clone();
                            cx.listener(move |this, _, _, cx| {
                                open_file_manager_window(
                                    Some(mid_path.clone()),
                                    this.dark_mode,
                                    this.lang,
                                    cx,
                                );
                            })
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.navigate_to(path.clone(), true, window, cx);
                        }))
                        .into_any_element(),
                );
            }
            div()
                .flex_1()
                .min_w_0()
                .h(px(28.))
                .px_1p5()
                .flex()
                .items_center()
                .gap_0p5()
                .rounded_sm()
                .border_1()
                .border_color(border)
                .bg(bg)
                .overflow_hidden()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_0p5()
                        .overflow_hidden()
                        .children(chip_els),
                )
                .child(
                    Button::new("fm-addr-edit")
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .icon(IconName::Pencil)
                        .tooltip(if is_en {
                            "Edit path (Ctrl+L)"
                        } else {
                            "Yolu düzenle (Ctrl+L)"
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.enter_address_edit(window, cx);
                        })),
                )
                .into_any_element()
        };

        let nav_bar = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1p5()
            .px_2p5()
            .py_1p5()
            .border_b_1()
            .border_color(border)
            .bg(sidebar_bg)
            .child(
                Button::new("fm-back")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!can_back)
                    .label("←")
                    .tooltip(if is_en {
                        "Back (Alt+←)"
                    } else {
                        "Geri (Alt+←)"
                    })
                    .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx))),
            )
            .child(
                Button::new("fm-forward")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!can_forward)
                    .label("→")
                    .tooltip(if is_en {
                        "Forward (Alt+→)"
                    } else {
                        "İleri (Alt+→)"
                    })
                    .on_click(cx.listener(|this, _, window, cx| this.go_forward(window, cx))),
            )
            .child(
                Button::new("fm-up")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!can_up)
                    .label("↑")
                    .tooltip(if is_en {
                        "Up (Alt+↑ / Backspace)"
                    } else {
                        "Üst Klasör (Alt+↑ / Backspace)"
                    })
                    .on_click(cx.listener(|this, _, window, cx| this.go_up(window, cx))),
            )
            .child(
                Button::new("fm-refresh")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::RefreshCw)
                    .tooltip(if is_en { "Refresh (F5)" } else { "Yenile (F5)" })
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_entries(cx))),
            )
            .child(address_bar)
            .child(
                div()
                    .w(px(180.))
                    .flex_none()
                    .child(Input::new(&self.filter_input).small()),
            )
            .child(
                Button::new("fm-lang-toggle")
                    .cursor_pointer()
                    .outline()
                    .xsmall()
                    .label(if is_en { "EN" } else { "TR" })
                    .tooltip(if is_en {
                        "Switch language (TR/EN)"
                    } else {
                        "Dil değiştir (TR/EN)"
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_language(window, cx);
                    })),
            );

        // --- İşlem Araç Çubuğu ---
        let paste_label = match cb_info {
            Some((FileManagerClipboardOp::Copy, n)) => {
                if is_en {
                    format!("Paste ({})", n)
                } else {
                    format!("Yapıştır ({})", n)
                }
            }
            Some((FileManagerClipboardOp::Cut, n)) => {
                if is_en {
                    format!("Move ({})", n)
                } else {
                    format!("Taşı ({})", n)
                }
            }
            None => {
                if is_en {
                    "Paste".to_string()
                } else {
                    "Yapıştır".to_string()
                }
            }
        };

        let toolbar = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .px_2p5()
            .py_1()
            .border_b_1()
            .border_color(border)
            .bg(bg)
            .child(
                Button::new("fm-new-folder")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::FolderPlus)
                    .label(if is_en { "New Folder" } else { "Yeni Klasör" })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.start_new_item(FileManagerNewKind::Folder, window, cx);
                    })),
            )
            .child(
                Button::new("fm-new-file")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::FilePlus)
                    .label(if is_en { "New File" } else { "Yeni Dosya" })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.start_new_item(FileManagerNewKind::File, window, cx);
                    })),
            )
            .child(div().w(px(1.)).h(px(18.)).mx_0p5().bg(border))
            .child(
                Button::new("fm-copy")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!has_sel)
                    .icon(IconName::Copy)
                    .tooltip(if is_en {
                        "Copy (Ctrl+C)"
                    } else {
                        "Kopyala (Ctrl+C)"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.copy_selected(FileManagerClipboardOp::Copy, cx);
                    })),
            )
            .child(
                Button::new("fm-cut")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!has_sel)
                    .icon(IconName::Scissors)
                    .tooltip(if is_en {
                        "Cut (Ctrl+X)"
                    } else {
                        "Kes (Ctrl+X)"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.copy_selected(FileManagerClipboardOp::Cut, cx);
                    })),
            )
            .child(
                Button::new("fm-paste")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!can_paste)
                    .icon(IconName::ClipboardCopy)
                    .label(paste_label)
                    .tooltip(if is_en {
                        "Paste (Ctrl+V)"
                    } else {
                        "Yapıştır (Ctrl+V)"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.paste(cx);
                    })),
            )
            .child(
                Button::new("fm-dup")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!has_sel)
                    .icon(IconName::CopyPlus)
                    .tooltip(if is_en {
                        "Duplicate (Ctrl+D)"
                    } else {
                        "Kopyasını Oluştur (Ctrl+D)"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.duplicate_selected(cx);
                    })),
            )
            .child(div().w(px(1.)).h(px(18.)).mx_0p5().bg(border))
            .child(
                Button::new("fm-rename")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!has_single_sel)
                    .icon(IconName::Pencil)
                    .tooltip(if is_en {
                        "Rename (F2)"
                    } else {
                        "Yeniden Adlandır (F2)"
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.start_rename(window, cx);
                    })),
            )
            .child(
                Button::new("fm-delete")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!has_sel)
                    .icon(IconName::Trash)
                    .tooltip(if is_en { "Delete (Del)" } else { "Sil (Del)" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.request_delete(cx);
                    })),
            )
            .child(div().w(px(1.)).h(px(18.)).mx_0p5().bg(border))
            .child(
                Button::new("fm-zip")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!has_single_sel)
                    .icon(IconName::Archive)
                    .label(if single_is_zip {
                        if is_en {
                            "Extract"
                        } else {
                            "Çıkar"
                        }
                    } else {
                        "ZIP"
                    })
                    .tooltip(if single_is_zip {
                        if is_en {
                            "Extract ZIP archive here"
                        } else {
                            "ZIP arşivini buraya çıkar"
                        }
                    } else if is_en {
                        "Compress to ZIP"
                    } else {
                        "ZIP olarak sıkıştır"
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if single_is_zip {
                            this.extract_selected(cx);
                        } else {
                            this.archive_selected(cx);
                        }
                    })),
            )
            .child(
                Button::new("fm-open")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(!has_single_sel)
                    .icon(IconName::ExternalLink)
                    .label(if is_en { "Open" } else { "Aç" })
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Some(p) = this.selected_paths.first().cloned() {
                            this.open_entry(p, window, cx);
                        }
                    })),
            )
            .child(
                Button::new("fm-copy-path")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::Link)
                    .tooltip(if is_en {
                        "Copy full path(s)"
                    } else {
                        "Tam yolu panoya kopyala"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.copy_paths_to_system_clipboard(cx);
                    })),
            )
            .child(
                Button::new("fm-open-terminal")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::SquareTerminal)
                    .tooltip(if is_en {
                        "Open terminal in selected folder"
                    } else {
                        "Seçili dizinde terminali başlat"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        let target = this
                            .selected_paths
                            .first()
                            .cloned()
                            .unwrap_or_else(|| this.current_dir.clone());
                        this.open_terminal_at(&target, cx);
                    })),
            )
            .child(
                Button::new("fm-open-editor")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::Code)
                    .tooltip(if is_en {
                        "Open in zez Code Editor"
                    } else {
                        "Seçili dizini Kod Editörüyle aç"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        let target = this
                            .selected_paths
                            .first()
                            .cloned()
                            .unwrap_or_else(|| this.current_dir.clone());
                        this.open_in_code_editor(&target, cx);
                    })),
            )
            .child(
                Button::new("fm-reveal")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::Search)
                    .tooltip(if is_en {
                        "Show in Windows Explorer"
                    } else {
                        "Windows Explorer'da Göster"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        let target = this
                            .selected_paths
                            .first()
                            .cloned()
                            .unwrap_or_else(|| this.current_dir.clone());
                        if let Err(e) = reveal_in_system_explorer(&target) {
                            this.error = Some(e.to_string());
                            cx.notify();
                        }
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("fm-view-mode")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(match self.view_mode {
                        FileManagerViewMode::Details => IconName::LayoutGrid,
                        FileManagerViewMode::Grid => IconName::Table,
                    })
                    .tooltip(match self.view_mode {
                        FileManagerViewMode::Details => {
                            if is_en {
                                "Switch to Grid view"
                            } else {
                                "Izgara görünümüne geç"
                            }
                        }
                        FileManagerViewMode::Grid => {
                            if is_en {
                                "Switch to Details view"
                            } else {
                                "Detay tablo görünümüne geç"
                            }
                        }
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.view_mode = match this.view_mode {
                            FileManagerViewMode::Details => FileManagerViewMode::Grid,
                            FileManagerViewMode::Grid => FileManagerViewMode::Details,
                        };
                        this.persist_view_prefs();
                        if this.view_mode == FileManagerViewMode::Grid {
                            this.schedule_grid_previews(cx);
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button::new("fm-hidden")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::Eye)
                    .tooltip(if self.show_hidden {
                        if is_en {
                            "Hide hidden files"
                        } else {
                            "Gizli dosyaları gizle"
                        }
                    } else if is_en {
                        "Show hidden files"
                    } else {
                        "Gizli dosyaları göster"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_hidden = !this.show_hidden;
                        this.persist_view_prefs();
                        this.refresh_entries(cx);
                    })),
            )
            .child(
                Button::new("fm-open-toolkit")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::LayoutGrid)
                    .label(if is_en { "Toolkit" } else { "Araç Kutusu" })
                    .tooltip(if is_en {
                        "Open zez Toolkit with current path"
                    } else {
                        "Mevcut/seçili yol ile zez Araç Kutusunu aç"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        let target = this
                            .selected_paths
                            .first()
                            .cloned()
                            .unwrap_or_else(|| this.current_dir.clone());
                        this.open_in_toolkit(&target, cx);
                    })),
            )
            .child(
                Button::new("fm-settings-toggle")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::Braces)
                    .tooltip(if is_en {
                        "File Manager Settings & Shortcuts"
                    } else {
                        "Dosya Yöneticisi Ayarları & Kısayolları"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings_open = true;
                        this.recording_cmd = None;
                        this.keybindings = resolve_fm_keybindings(&load_fm_keybindings());
                        cx.notify();
                    })),
            )
            .child(
                Button::new("fm-info-toggle")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .icon(IconName::FileBadge)
                    .label(if is_en { "Info" } else { "Bilgi" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.info_open = !this.info_open;
                        this.persist_view_prefs();
                        if this.info_open {
                            this.refresh_inspector(cx);
                        }
                        cx.notify();
                    })),
            );

        // --- Satır İçi Oluştur / Yeniden Adlandır / Silme Onayı / Hata Çubukları ---
        let mut inline_banners: Vec<AnyElement> = Vec::new();
        if let Some(kind) = self.new_item_kind {
            let prompt = match (is_en, kind) {
                (true, FileManagerNewKind::Folder) => "New folder name:",
                (true, FileManagerNewKind::File) => "New file name:",
                (false, FileManagerNewKind::Folder) => "Yeni klasör adı:",
                (false, FileManagerNewKind::File) => "Yeni dosya adı:",
            };
            inline_banners.push(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(border)
                    .bg(primary.opacity(0.08))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(prompt),
                    )
                    .child(
                        div()
                            .w(px(260.))
                            .child(Input::new(&self.new_item_input).small()),
                    )
                    .child(
                        Button::new("fm-new-ok")
                            .cursor_pointer()
                            .primary()
                            .xsmall()
                            .icon(IconName::Check)
                            .label(if is_en { "Create" } else { "Oluştur" })
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_new_item(cx))),
                    )
                    .child(
                        Button::new("fm-new-cancel")
                            .cursor_pointer()
                            .outline()
                            .xsmall()
                            .label(if is_en { "Cancel" } else { "İptal" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.new_item_kind = None;
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
        }

        if let Some(err) = &self.error {
            inline_banners.push(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(cx.theme().danger)
                    .bg(warn_bg)
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .child(err.clone()),
                    )
                    .child(
                        Button::new("fm-err-dismiss")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .icon(IconName::X)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.error = None;
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
        }

        // --- Sol Hızlı Erişim & Sürücüler Paneli ---
        let mut quick_items: Vec<AnyElement> = Vec::new();
        for (i, place) in self.quick_places.iter().enumerate() {
            let p = place.path.clone();
            let active = self.current_dir == p;
            let icon = if place.is_drive {
                IconName::HardDrive
            } else if i == 0 {
                IconName::House
            } else {
                IconName::Folder
            };
            let drop_qp = p.clone();
            quick_items.push(
                div()
                    .id(("fm-qp", i))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded_sm()
                    .bg(if active {
                        row_selected
                    } else {
                        gpui::transparent_black()
                    })
                    .when(
                        !(self.context_menu.is_some()
                            || self.settings_open
                            || !self.confirm_delete.is_empty()),
                        move |d| {
                            d.hover(move |s| s.bg(if active { row_selected } else { row_hover }))
                        },
                    )
                    .text_xs()
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(Icon::new(icon).size(px(14.)).text_color(muted))
                    .child(div().truncate().child(place.label.clone()))
                    .drag_over::<FileManagerDragPayload>(move |s, _, _, _| {
                        s.bg(primary.opacity(0.24))
                    })
                    .on_drop(cx.listener(
                        move |this, payload: &FileManagerDragPayload, window, cx| {
                            this.handle_internal_drop(
                                payload.paths.clone(),
                                drop_qp.clone(),
                                window,
                                cx,
                            );
                        },
                    ))
                    .on_mouse_down(MouseButton::Middle, {
                        let mid_qp = p.clone();
                        cx.listener(move |this, _, _, cx| {
                            open_file_manager_window(
                                Some(mid_qp.clone()),
                                this.dark_mode,
                                this.lang,
                                cx,
                            );
                        })
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.navigate_to(p.clone(), true, window, cx);
                    }))
                    .into_any_element(),
            );
        }

        let quick_sidebar = div()
            .id("fm-quick-scroll")
            .flex_none()
            .w(px(176.))
            .h_full()
            .overflow_y_scrollbar()
            .p_1p5()
            .flex()
            .flex_col()
            .gap_0p5()
            .border_r_1()
            .border_color(border)
            .bg(sidebar_bg)
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(muted)
                    .child(if is_en {
                        "Quick Access"
                    } else {
                        "Hızlı Erişim"
                    }),
            )
            .children(quick_items);

        let overlay_active =
            self.context_menu.is_some() || self.settings_open || !self.confirm_delete.is_empty();
        let selected_set: HashSet<&Path> =
            self.selected_paths.iter().map(PathBuf::as_path).collect();
        let cut_set: HashSet<&Path> = self
            .clipboard
            .as_ref()
            .filter(|cb| cb.op == FileManagerClipboardOp::Cut)
            .map(|cb| cb.paths.iter().map(PathBuf::as_path).collect())
            .unwrap_or_default();

        // --- Orta İçerik (Detay Tablo veya Izgara) ---
        let center_content: AnyElement = if self.loading && self.entries.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(muted)
                .child(if is_en {
                    "Loading…"
                } else {
                    "Yükleniyor…"
                })
                .into_any_element()
        } else if self.entries.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(muted)
                .child(if is_en {
                    "This folder is empty."
                } else {
                    "Bu klasör boş."
                })
                .into_any_element()
        } else {
            match self.view_mode {
                FileManagerViewMode::Details => {
                    let sort_indicator = |col: FileManagerSortColumn| {
                        if self.sort_col == col {
                            match self.sort_order {
                                FileManagerSortOrder::Asc => " ▲",
                                FileManagerSortOrder::Desc => " ▼",
                            }
                        } else {
                            ""
                        }
                    };

                    let table_header = div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px_2p5()
                        .border_b_1()
                        .border_color(border)
                        .bg(sidebar_bg)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(muted)
                        .child(
                            div()
                                .id("fm-sort-name")
                                .cursor_pointer()
                                .flex_1()
                                .min_w(px(160.))
                                .hover(move |s| s.text_color(fg))
                                .child(format!(
                                    "{}{}",
                                    if is_en { "Name" } else { "Ad" },
                                    sort_indicator(FileManagerSortColumn::Name)
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_sort(FileManagerSortColumn::Name, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("fm-sort-mod")
                                .cursor_pointer()
                                .w(px(140.))
                                .flex_none()
                                .hover(move |s| s.text_color(fg))
                                .child(format!(
                                    "{}{}",
                                    if is_en {
                                        "Date Modified"
                                    } else {
                                        "Değiştirme Tarihi"
                                    },
                                    sort_indicator(FileManagerSortColumn::Modified)
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_sort(FileManagerSortColumn::Modified, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("fm-sort-type")
                                .cursor_pointer()
                                .w(px(130.))
                                .flex_none()
                                .hover(move |s| s.text_color(fg))
                                .child(format!(
                                    "{}{}",
                                    if is_en { "Type" } else { "Tür" },
                                    sort_indicator(FileManagerSortColumn::Type)
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_sort(FileManagerSortColumn::Type, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("fm-sort-size")
                                .cursor_pointer()
                                .w(px(90.))
                                .flex_none()
                                .text_right()
                                .hover(move |s| s.text_color(fg))
                                .child(format!(
                                    "{}{}",
                                    if is_en { "Size" } else { "Boyut" },
                                    sort_indicator(FileManagerSortColumn::Size)
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_sort(FileManagerSortColumn::Size, cx);
                                })),
                        );

                    let entries_for_list = self.entries.clone();
                    let selected_owned: HashSet<PathBuf> =
                        self.selected_paths.iter().cloned().collect();
                    let cut_owned: HashSet<PathBuf> =
                        cut_set.iter().map(|p| (*p).to_path_buf()).collect();
                    let row_count = entries_for_list.len();
                    let fm_entity = cx.entity().clone();
                    let rename_target = self.rename_target.clone();
                    let rename_input = self.rename_input.clone();
                    let icon_theme = self.icon_theme.clone();
                    let dark_mode = self.dark_mode;
                    let lang = self.lang;
                    let handle = self.rows_scroll_handle.clone();
                    let list =
                        uniform_list("fm-rows-uniform-list", row_count, move |range, _, _| {
                            let mut rows = Vec::with_capacity(range.len());
                            for idx in range {
                                let Some(entry) = entries_for_list.get(idx) else {
                                    continue;
                                };
                                let path = entry.path.clone();
                                let is_selected = selected_owned.contains(&path);
                                let is_cut = cut_owned.contains(&path);
                                let mod_str = format_file_manager_time(entry.modified);
                                let size_str = if entry.is_dir {
                                    String::new()
                                } else {
                                    format_bytes(entry.size)
                                };
                                let icon_el = render_entry_icon_static(
                                    entry,
                                    16.0,
                                    icon_theme.as_ref(),
                                    dark_mode,
                                    muted,
                                    primary,
                                );

                                let is_renaming = rename_target.as_ref() == Some(&path);
                                let name_el: AnyElement = if is_renaming {
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .child(Input::new(&rename_input).xsmall())
                                        .into_any_element()
                                } else {
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_weight(if entry.is_dir {
                                            FontWeight::MEDIUM
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(fg)
                                        .child(entry.name.clone())
                                        .into_any_element()
                                };

                                let drag_paths = if is_selected {
                                    selected_owned.iter().cloned().collect()
                                } else {
                                    vec![entry.path.clone()]
                                };
                                let count = drag_paths.len();
                                let drag_label = if count == 1 {
                                    entry.name.clone()
                                } else if lang == Lang::En {
                                    format!("{} items", count)
                                } else {
                                    format!("{} öğe", count)
                                };
                                let icon_svg = icon_theme
                                    .as_ref()
                                    .and_then(|t| {
                                        t.resolve_icon(&entry.name, entry.is_dir, false, dark_mode)
                                    })
                                    .map(Path::to_path_buf);
                                let drag_payload = FileManagerDragPayload {
                                    paths: drag_paths,
                                    label: drag_label,
                                    icon_svg,
                                    is_dir: entry.is_dir,
                                    count,
                                };

                                let fm_click = fm_entity.clone();
                                let fm_ctx = fm_entity.clone();
                                let click_path = path.clone();
                                let ctx_path = path.clone();
                                let is_dir = entry.is_dir;

                                rows.push(
                                    div()
                                        .id(("fm-row", idx))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .w_full()
                                        .h(px(28.))
                                        .px_2p5()
                                        .border_b_1()
                                        .border_color(border.opacity(0.4))
                                        .bg(if is_selected {
                                            row_selected
                                        } else {
                                            gpui::transparent_black()
                                        })
                                        .opacity(if is_cut || entry.is_hidden { 0.6 } else { 1.0 })
                                        .when(!overlay_active, move |d| {
                                            d.hover(move |s| {
                                                s.bg(if is_selected {
                                                    row_selected
                                                } else {
                                                    row_hover
                                                })
                                            })
                                        })
                                        .text_xs()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(160.))
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .overflow_hidden()
                                                .child(icon_el)
                                                .child(name_el),
                                        )
                                        .child(
                                            div()
                                                .w(px(140.))
                                                .flex_none()
                                                .truncate()
                                                .text_color(muted)
                                                .child(mod_str),
                                        )
                                        .child(
                                            div()
                                                .w(px(130.))
                                                .flex_none()
                                                .truncate()
                                                .text_color(muted)
                                                .child(entry.kind_label.clone()),
                                        )
                                        .child(
                                            div()
                                                .w(px(90.))
                                                .flex_none()
                                                .text_right()
                                                .text_color(muted)
                                                .child(size_str),
                                        )
                                        .on_click(move |event: &ClickEvent, window, cx| {
                                            cx.stop_propagation();
                                            fm_click.update(cx, |this, cx| {
                                                this.handle_item_click(
                                                    click_path.clone(),
                                                    event,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            move |ev: &MouseDownEvent, _, cx| {
                                                cx.stop_propagation();
                                                fm_ctx.update(cx, |this, cx| {
                                                    if !this.selected_paths.contains(&ctx_path) {
                                                        this.selected_paths =
                                                            vec![ctx_path.clone()];
                                                    }
                                                    this.context_menu =
                                                        Some(FileManagerContextMenu {
                                                            pos: ev.position,
                                                            target: Some(ctx_path.clone()),
                                                            is_dir,
                                                        });
                                                    cx.notify();
                                                });
                                            },
                                        )
                                        .on_drag(drag_payload, move |p, _, window, cx| {
                                            let src_id = window.window_handle().window_id();
                                            let scale = window.scale_factor();
                                            set_shared_fm_active_drag(src_id, p.clone());
                                            spawn_cross_window_drag_tracker(src_id, scale, cx);
                                            cx.new(|_| DragGhostView(p.clone()))
                                        })
                                        .when(is_dir, |d| {
                                            let drop_dir = path.clone();
                                            let mid_dir = path.clone();
                                            let fm_drop = fm_entity.clone();
                                            d.on_mouse_down(MouseButton::Middle, move |_, _, cx| {
                                                open_file_manager_window(
                                                    Some(mid_dir.clone()),
                                                    dark_mode,
                                                    lang,
                                                    cx,
                                                );
                                            })
                                            .drag_over::<FileManagerDragPayload>(
                                                move |s, _, _, _| s.bg(primary.opacity(0.24)),
                                            )
                                            .on_drop(
                                                move |payload: &FileManagerDragPayload,
                                                      window,
                                                      cx| {
                                                    fm_drop.update(cx, |this, cx| {
                                                        this.handle_internal_drop(
                                                            payload.paths.clone(),
                                                            drop_dir.clone(),
                                                            window,
                                                            cx,
                                                        );
                                                    });
                                                },
                                            )
                                        })
                                        .into_any_element(),
                                );
                            }
                            rows
                        })
                        .size_full()
                        .track_scroll(&handle);

                    div()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(table_header)
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_h_0()
                                .child(list)
                                .vertical_scrollbar(&handle),
                        )
                        .into_any_element()
                }
                FileManagerViewMode::Grid => {
                    let mut tiles: Vec<AnyElement> = Vec::with_capacity(self.entries.len());
                    for (idx, entry) in self.entries.iter().enumerate() {
                        let path = entry.path.clone();
                        let is_selected = selected_set.contains(path.as_path());
                        let is_cut = cut_set.contains(path.as_path());
                        let preview_el = self.render_grid_preview(entry, cx);
                        let is_renaming = self.rename_target.as_ref() == Some(&path);
                        let label_el: AnyElement = if is_renaming {
                            div()
                                .w_full()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .child(Input::new(&self.rename_input).xsmall())
                                .into_any_element()
                        } else if is_selected {
                            div()
                                .w_full()
                                .text_xs()
                                .text_center()
                                .whitespace_normal()
                                .text_color(fg)
                                .child(entry.name.clone())
                                .into_any_element()
                        } else {
                            div()
                                .w_full()
                                .text_xs()
                                .text_center()
                                .truncate()
                                .text_color(fg)
                                .child(entry.name.clone())
                                .into_any_element()
                        };
                        tiles.push(
                            div()
                                .id(("fm-tile", idx))
                                .cursor_pointer()
                                .w(px(136.))
                                .when(is_selected || is_renaming, |d| d.min_h(px(116.)))
                                .when(!is_selected && !is_renaming, |d| d.h(px(116.)))
                                .p_2()
                                .rounded_md()
                                .border_1()
                                .border_color(if is_selected {
                                    primary
                                } else {
                                    gpui::transparent_black()
                                })
                                .bg(if is_selected {
                                    row_selected
                                } else {
                                    gpui::transparent_black()
                                })
                                .opacity(if is_cut || entry.is_hidden { 0.6 } else { 1.0 })
                                .when(!overlay_active, move |d| {
                                    d.hover(move |s| {
                                        s.bg(if is_selected { row_selected } else { row_hover })
                                    })
                                })
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .child(preview_el)
                                .child(label_el)
                                .on_click(cx.listener(
                                    move |this, event: &ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.handle_item_click(path.clone(), event, window, cx);
                                    },
                                ))
                                .on_mouse_down(MouseButton::Right, {
                                    let ctx_path = entry.path.clone();
                                    let is_dir = entry.is_dir;
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        if !this.selected_paths.contains(&ctx_path) {
                                            this.selected_paths = vec![ctx_path.clone()];
                                        }
                                        this.context_menu = Some(FileManagerContextMenu {
                                            pos: ev.position,
                                            target: Some(ctx_path.clone()),
                                            is_dir,
                                        });
                                        cx.notify();
                                    })
                                })
                                .on_drag(self.make_drag_payload(entry), move |p, _, window, cx| {
                                    let src_id = window.window_handle().window_id();
                                    let scale = window.scale_factor();
                                    set_shared_fm_active_drag(src_id, p.clone());
                                    spawn_cross_window_drag_tracker(src_id, scale, cx);
                                    cx.new(|_| DragGhostView(p.clone()))
                                })
                                .when(entry.is_dir, |d| {
                                    let drop_dir = entry.path.clone();
                                    let mid_dir = entry.path.clone();
                                    d.on_mouse_down(
                                        MouseButton::Middle,
                                        cx.listener(move |this, _, _, cx| {
                                            open_file_manager_window(
                                                Some(mid_dir.clone()),
                                                this.dark_mode,
                                                this.lang,
                                                cx,
                                            );
                                        }),
                                    )
                                    .drag_over::<FileManagerDragPayload>(move |s, _, _, _| {
                                        s.bg(primary.opacity(0.24)).border_1().border_color(primary)
                                    })
                                    .on_drop(cx.listener(
                                        move |this,
                                              payload: &FileManagerDragPayload,
                                              window,
                                              cx| {
                                            this.handle_internal_drop(
                                                payload.paths.clone(),
                                                drop_dir.clone(),
                                                window,
                                                cx,
                                            );
                                        },
                                    ))
                                })
                                .into_any_element(),
                        );
                    }

                    div()
                        .id("fm-grid-scroll")
                        .track_scroll(&self.scroll_handle)
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .p_3()
                        .flex()
                        .flex_wrap()
                        .content_start()
                        .gap_2()
                        .children(tiles)
                        .into_any_element()
                }
            }
        };

        // --- Alt Durum Çubuğu ---
        let total_items = self.entries.len();
        let selected_size: u64 = self
            .entries
            .iter()
            .filter(|e| !e.is_dir && selected_set.contains(e.path.as_path()))
            .map(|e| e.size)
            .sum();

        let status_left = if sel_count > 0 {
            if is_en {
                format!(
                    "{} items  |  {} selected ({})",
                    total_items,
                    sel_count,
                    format_bytes(selected_size)
                )
            } else {
                format!(
                    "{} öğe  |  {} seçili ({})",
                    total_items,
                    sel_count,
                    format_bytes(selected_size)
                )
            }
        } else if is_en {
            format!("{} items", total_items)
        } else {
            format!("{} öğe", total_items)
        };

        let status_right = self.status_message.clone().unwrap_or_else(|| {
            if is_en {
                "Double-click open · Ctrl/Shift select · F2 rename · Del delete · Ctrl+D duplicate"
                    .to_string()
            } else {
                "Çift tık aç · Ctrl/Shift seçim · F2 adlandır · Del sil · Ctrl+D çoğalt".to_string()
            }
        });

        let footer = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .h(px(26.))
            .px_3()
            .border_t_1()
            .border_color(border)
            .bg(sidebar_bg)
            .text_xs()
            .text_color(muted)
            .child(status_left)
            .child(div().truncate().child(status_right));

        let inspector = self.info_open.then(|| self.render_inspector(cx));

        let ctx_overlay = self
            .context_menu
            .as_ref()
            .map(|m| self.render_context_menu(m, window, cx));
        let settings_overlay = self.settings_open.then(|| self.render_settings_modal(cx));
        let delete_overlay =
            (!self.confirm_delete.is_empty()).then(|| self.render_delete_confirm_modal(cx));
        let cross_drag_active = self.cross_drag_preview.is_some();
        let cross_drag_overlay = self.cross_drag_preview.as_ref().map(|(payload, pos)| {
            div()
                .absolute()
                .left(pos.x - px(28.))
                .top(pos.y - px(28.))
                .child(render_drag_ghost_element(
                    payload,
                    primary,
                    cx.theme().primary_foreground,
                    fg,
                    muted,
                ))
        });

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .bg(bg)
            .text_color(fg)
            .track_focus(&self.focus_handle)
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.handle_keystroke(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.handle_keystroke(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.handle_external_drop(paths.paths(), cx);
            }))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseUpEvent, window, cx| {
                    let self_id = window.window_handle().window_id();
                    // Kendi entity'si zaten borrow edilmiş olduğundan doğrudan temizle.
                    if this.cross_drag_preview.take().is_some() {
                        cx.notify();
                    }
                    clear_cross_window_drag_previews(Some(self_id), cx);
                    let Some((src_id, payload)) = take_shared_fm_active_drag() else {
                        return;
                    };
                    if src_id != self_id {
                        return;
                    }
                    #[cfg(target_os = "windows")]
                    let screen_pt =
                        win32_cursor_logical_pos(window.scale_factor()).unwrap_or_else(|| {
                            Point::new(
                                window.bounds().origin.x + ev.position.x,
                                window.bounds().origin.y + ev.position.y,
                            )
                        });
                    #[cfg(not(target_os = "windows"))]
                    let screen_pt = Point::new(
                        window.bounds().origin.x + ev.position.x,
                        window.bounds().origin.y + ev.position.y,
                    );
                    // İmleç kaynak pencerenin içine geri döndüyse taşıma yapma.
                    let over_source = window.bounds().contains(&screen_pt);
                    if over_source {
                        return;
                    }
                    let mods = window.modifiers();
                    let op = if mods.alt {
                        FmDropOp::Shortcut
                    } else if mods.control || mods.platform {
                        FmDropOp::Copy
                    } else {
                        FmDropOp::Move
                    };
                    if let Some((dest_weak, dest_dir)) = find_other_fm_window_at(src_id, screen_pt)
                    {
                        let _ = dest_weak.update(cx, |dest, cx| {
                            dest.handle_internal_drop_with_op(payload.paths, dest_dir, op, cx);
                        });
                    }
                }),
            )
            .child(nav_bar)
            .child(toolbar)
            .children(inline_banners)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .flex()
                    .overflow_hidden()
                    .child(quick_sidebar)
                    .child(
                        div()
                            .id("fm-content-drop-zone")
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .when(cross_drag_active, |d| {
                                d.bg(primary.opacity(0.06))
                                    .border_1()
                                    .border_color(primary.opacity(0.55))
                            })
                            .drag_over::<FileManagerDragPayload>(move |s, _, _, _| {
                                s.bg(primary.opacity(0.06))
                                    .border_1()
                                    .border_color(primary.opacity(0.55))
                            })
                            .on_drop(cx.listener(
                                |this, payload: &FileManagerDragPayload, window, cx| {
                                    let target_dir = this.current_dir.clone();
                                    this.handle_internal_drop(
                                        payload.paths.clone(),
                                        target_dir,
                                        window,
                                        cx,
                                    );
                                },
                            ))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_selection(window, cx);
                            }))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                    this.context_menu = Some(FileManagerContextMenu {
                                        pos: ev.position,
                                        target: None,
                                        is_dir: true,
                                    });
                                    cx.notify();
                                }),
                            )
                            .child(center_content),
                    )
                    .children(inspector),
            )
            .child(footer)
            .children(ctx_overlay)
            .children(settings_overlay)
            .children(delete_overlay)
            .children(cross_drag_overlay)
            .into_any_element()
    }
}

#[path = "fm_modals.rs"]
mod fm_modals;
#[path = "fm_ops.rs"]
mod fm_ops;
#[path = "fm_preview.rs"]
mod fm_preview;
