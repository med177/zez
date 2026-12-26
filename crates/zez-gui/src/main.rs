// Windows'ta uygulama doğrudan açıldığında arkada konsol penceresi oluşturma.
#![windows_subsystem = "windows"]

mod app;
mod app_actions;
mod cli_preview;
mod editor_actions;
mod editor_file_manager_ui;
mod editor_git_ui;
mod editor_github_ui;
mod editor_launch;
mod editor_preview_ui;
mod editor_search_ui;
mod editor_settings_ui;
mod editor_terminal;
mod editor_tree;
mod editor_view;
mod form_states;
mod forms_devtools;
mod forms_devtools_more;
mod forms_extras;
mod forms_files;
mod forms_files_more;
mod forms_network;
mod forms_network_more;
mod forms_plugins;
mod forms_plus;
mod forms_roadmap;
mod forms_vector;
mod forms_vector_chat;
mod forms_vector_ingest;
mod i18n;
mod locales;
mod page;
mod prelude;
mod presets;
mod startup;
mod table_view;
mod theme;
mod tray;
mod ui_fields;
mod ui_header;
mod ui_output;
mod ui_palette;
mod ui_root;
mod ui_sidebar;

#[allow(unused_imports)]
use crate::prelude::*;
use std::borrow::Cow;

actions!(
    zez_gui,
    [
        OpenPalette,
        ClosePalette,
        ClearOutput,
        ToggleHistory,
        CopyOutput,
        SaveEditorFile,
        SaveAllEditorFiles,
        CloseEditorTab,
        NextEditorTab,
        PrevEditorTab,
        QuickOpenEditor,
        GlobalSearchEditor,
        ShowGitDiff,
        ToolJsonPretty,
        ToolB64Decode,
        ToolB64Encode,
        ToolJwtDecode,
        ToolSha256,
        FormatEditorFile,
        GoToEditorLine,
        ZoomInEditor,
        ZoomOutEditor,
        ZoomResetEditor,
        ToggleEditorTerminal,
        RunLaunchConfig,
        BuildLaunchConfig,
        GotoDefinition
    ]
);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum OutputViewMode {
    Raw,
    Markdown,
    Table,
}

const APP_ICON_ASSET: &str = "app-icon.png";
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app-icon.png");

/// `gpui_kit::assets::AllAssets` tam Lucide ikon setini koruyarak uygulama ikonunu gÃ¶mer.
struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == APP_ICON_ASSET {
            return Ok(Some(Cow::Borrowed(APP_ICON_PNG)));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::AllAssets.list(path)?;
        if APP_ICON_ASSET.starts_with(path) && !paths.iter().any(|p| p.as_ref() == APP_ICON_ASSET) {
            paths.push(SharedString::from(APP_ICON_ASSET));
        }
        Ok(paths)
    }
}

pub(crate) fn app_icon(size_px: f32) -> impl IntoElement {
    img(APP_ICON_ASSET)
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .object_fit(ObjectFit::Contain)
}

/// Responsive yerleÅŸim kÄ±rÄ±lÄ±m noktalarÄ± (mantÄ±ksal piksel).
pub(crate) const SIDEBAR_WIDTH_PX: f32 = 255.;
pub(crate) const SIDEBAR_AUTO_COLLAPSE_PX: f32 = 860.;
pub(crate) const SPLIT_BREAKPOINT_PX: f32 = 1000.;
pub(crate) const COMPACT_BREAKPOINT_PX: f32 = 720.;
pub(crate) const WIDE_PADDING_BREAKPOINT_PX: f32 = 1400.;

pub(crate) use app::{MedCliApp, RagChatTurn};

fn parse_fm_launch_arg() -> Option<Option<PathBuf>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--fm" || a == "--explorer" || a == "--file-manager" {
            let next = args
                .get(i + 1)
                .filter(|s| !s.starts_with('-'))
                .map(PathBuf::from);
            return Some(next);
        }
        if let Some(rest) = a
            .strip_prefix("--fm=")
            .or_else(|| a.strip_prefix("--explorer="))
            .or_else(|| a.strip_prefix("--file-manager="))
        {
            let trimmed = rest.trim();
            return Some((!trimmed.is_empty()).then(|| PathBuf::from(trimmed)));
        }
        i += 1;
    }
    None
}

fn parse_editor_launch_arg() -> Option<Option<PathBuf>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--editor" || a == "--code" {
            let next = args
                .get(i + 1)
                .filter(|s| !s.starts_with('-'))
                .map(PathBuf::from);
            return Some(next);
        }
        if let Some(rest) = a
            .strip_prefix("--editor=")
            .or_else(|| a.strip_prefix("--code="))
        {
            let trimmed = rest.trim();
            return Some((!trimmed.is_empty()).then(|| PathBuf::from(trimmed)));
        }
        i += 1;
    }
    None
}

fn parse_toolkit_launch_arg() -> Option<Option<PathBuf>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--toolkit" {
            let next = args
                .get(i + 1)
                .filter(|s| !s.starts_with('-'))
                .map(PathBuf::from);
            return Some(next);
        }
        if let Some(rest) = a.strip_prefix("--toolkit=") {
            let trimmed = rest.trim();
            return Some((!trimmed.is_empty()).then(|| PathBuf::from(trimmed)));
        }
        i += 1;
    }
    None
}

fn main() {
    let fm_launch = parse_fm_launch_arg();
    let editor_launch = parse_editor_launch_arg();
    let toolkit_launch = parse_toolkit_launch_arg();
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::install_vscode_dark_theme(cx);

            if let Some(initial_dir) = fm_launch.clone() {
                let saved = load_gui_config();
                let dark_mode = if !saved.language.is_empty() {
                    saved.dark_mode
                } else {
                    true
                };
                let lang = Lang::from_code(&saved.language);
                crate::locales::set_active_lang(lang);
                let mode = if dark_mode {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                };
                Theme::change(mode, None, cx);
                editor_file_manager_ui::open_file_manager_window(initial_dir, dark_mode, lang, cx);
                return;
            }
            cx.bind_keys([
                KeyBinding::new("ctrl-k", OpenPalette, None),
                KeyBinding::new("escape", ClosePalette, None),
                KeyBinding::new("ctrl-l", ClearOutput, None),
                KeyBinding::new("ctrl-h", ToggleHistory, None),
                KeyBinding::new("ctrl-shift-c", CopyOutput, None),
                KeyBinding::new("ctrl-s", SaveEditorFile, None),
                KeyBinding::new("ctrl-shift-s", SaveAllEditorFiles, None),
                KeyBinding::new("ctrl-w", CloseEditorTab, None),
                KeyBinding::new("ctrl-tab", NextEditorTab, None),
                KeyBinding::new("ctrl-shift-tab", PrevEditorTab, None),
                KeyBinding::new("ctrl-p", QuickOpenEditor, None),
                KeyBinding::new("ctrl-shift-f", GlobalSearchEditor, None),
                KeyBinding::new("alt-shift-f", FormatEditorFile, None),
                KeyBinding::new("ctrl-g", GoToEditorLine, None),
                KeyBinding::new("ctrl-=", ZoomInEditor, None),
                KeyBinding::new("ctrl-+", ZoomInEditor, None),
                KeyBinding::new("ctrl-shift-=", ZoomInEditor, None),
                KeyBinding::new("ctrl--", ZoomOutEditor, None),
                KeyBinding::new("ctrl-0", ZoomResetEditor, None),
                KeyBinding::new("ctrl-`", ToggleEditorTerminal, None),
                KeyBinding::new("ctrl-j", ToggleEditorTerminal, None),
                KeyBinding::new("f5", RunLaunchConfig, None),
                KeyBinding::new("ctrl-shift-b", BuildLaunchConfig, None),
                KeyBinding::new("f12", GotoDefinition, None),
            ]);

            let saved_bounds = load_gui_config()
                .window_bounds
                .and_then(|sb| startup::gpui_bounds_from_saved(&sb));
            let initial_bounds = saved_bounds.unwrap_or_else(|| {
                WindowBounds::Windowed(Bounds::centered(None, size(px(1240.), px(860.)), cx))
            });

            let options = WindowOptions {
                window_bounds: Some(initial_bounds),
                window_min_size: Some(size(px(480.), px(520.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("zez — Araç Kutusu & Kod Editörü".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            let initial_editor_dir = editor_launch.clone().flatten().filter(|p| p.exists());
            let initial_toolkit_path = toolkit_launch.clone().flatten().filter(|p| p.exists());
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| {
                    startup::AppShell::new_with_launch(
                        initial_editor_dir,
                        initial_toolkit_path,
                        window,
                        cx,
                    )
                })
            })
            .detach();
        });
}
