//! Bağımsız yerleşik kod editörü görünümü (`CodeEditorView`).
//!
//! Mevcut 87 araçlı `MedCliApp` araç kutusundan ayrı bir kök görünüm olarak çalışır.
//! Dizin ağacı, çoklu sekme ve `gpui-kit` `Editor` (`tree-sitter`) bileşenini barındırır.

use std::collections::BTreeMap;

use crate::prelude::*;
use zez::{detect_editor_language_label, format_bytes, EditorEncoding, EditorEntry, LineEnding};

pub(crate) const DEFAULT_EDITOR_TREE_WIDTH: f32 = 268.0;
pub(crate) const DEFAULT_EDITOR_TERM_HEIGHT: f32 = 240.0;

pub(crate) fn launch_action_to_str(action: zez::LaunchAction) -> &'static str {
    match action {
        zez::LaunchAction::Run => "run",
        zez::LaunchAction::Build => "build",
        zez::LaunchAction::Test => "test",
    }
}

pub(crate) fn launch_action_from_str(s: Option<&str>) -> zez::LaunchAction {
    match s {
        Some("build") => zez::LaunchAction::Build,
        Some("test") => zez::LaunchAction::Test,
        _ => zez::LaunchAction::Run,
    }
}

/// Kod editörünün üst `AppShell`'e ilettiği tam kalıcı ayar anlık görüntüsü.
#[derive(Clone, Debug)]
pub(crate) struct EditorConfigSnapshot {
    pub(crate) dark_mode: bool,
    pub(crate) lang: Lang,
    pub(crate) recent_editor_dirs: Vec<String>,
    pub(crate) last_editor_dir: Option<String>,
    pub(crate) last_editor_files: Vec<String>,
    pub(crate) last_editor_active_file: Option<String>,
    pub(crate) editor_font_size: f32,
    pub(crate) word_wrap: bool,
    pub(crate) show_line_numbers: bool,
    pub(crate) show_hidden: bool,
    pub(crate) ignore_noisy_dirs: bool,
    pub(crate) tree_width: f32,
    pub(crate) terminal_open: bool,
    pub(crate) terminal_height: f32,
    pub(crate) terminal_shell: Option<String>,
    pub(crate) launch_action: String,
    pub(crate) format_on_save: bool,
    pub(crate) auto_save: bool,
    pub(crate) workspaces: BTreeMap<String, SavedEditorWorkspace>,
}

/// `CodeEditorView` tarafından üst `AppShell`'e iletilen gezinme ve ayar olayları.
#[derive(Clone, Debug)]
pub(crate) enum EditorShellEvent {
    ConfigChanged(Box<EditorConfigSnapshot>),
}

/// Orta fare tuşuyla otomatik kaydırma (tık-kilit veya basılı sürükleme) hedefi.
#[derive(Clone)]
pub(crate) enum AutoScrollTarget {
    Code(Entity<EditorState>),
    Scroll(ScrollHandle),
}

/// Aktif otomatik kaydırma kilidi durumu.
#[derive(Clone)]
pub(crate) struct AutoScrollState {
    pub(crate) anchor_pos: Point<Pixels>,
    pub(crate) current_pos: Point<Pixels>,
    pub(crate) started_at: std::time::Instant,
    pub(crate) is_dragging: bool,
    pub(crate) middle_down: bool,
    pub(crate) target: AutoScrollTarget,
}

/// Boyama aşamasında güncellenen orta alan / bölünmüş panel sınır kutuları.
#[derive(Default)]
pub(crate) struct EditorPaneBounds {
    pub(crate) area: std::cell::Cell<Option<Bounds<Pixels>>>,
    pub(crate) left: std::cell::Cell<Option<Bounds<Pixels>>>,
    pub(crate) right: std::cell::Cell<Option<Bounds<Pixels>>>,
}

/// Editörde açık olan tek bir dosya sekmesi.
pub(crate) struct EditorTab {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) language: &'static str,
    pub(crate) encoding: EditorEncoding,
    pub(crate) line_ending: LineEnding,
    pub(crate) size: u64,
    pub(crate) dirty: bool,
    /// VS Code tarzı tek tık önizleme sekmesi mi (çift tık veya düzenleme ile kalıcı olur).
    pub(crate) is_preview: bool,
    pub(crate) edit_gen: u64,
    pub(crate) last_disk_mtime: Option<std::time::SystemTime>,
    pub(crate) disk_changed: bool,
    pub(crate) preview_kind: Option<zez::EditorPreviewKind>,
    pub(crate) preview_mode: crate::editor_preview_ui::EditorPreviewMode,
    pub(crate) preview_zoom: f32,
    pub(crate) preview_revision: u64,
    pub(crate) preview_debounce_gen: u64,
    pub(crate) preview_pending: bool,
    pub(crate) preview_cache: std::cell::RefCell<crate::editor_preview_ui::PreviewRenderCache>,
    pub(crate) preview_scroll_handle: ScrollHandle,
    pub(crate) image_meta: Option<zez::ImageInfoReport>,
    pub(crate) image_zoom: Option<f32>,
    pub(crate) image_show_exif: bool,
    pub(crate) pdf_state: Option<crate::editor_preview_ui::PdfTabState>,
    pub(crate) state: Entity<EditorState>,
    pub(crate) _subscription: Subscription,
}

impl EditorTab {
    pub(crate) fn is_binary_preview(&self) -> bool {
        self.preview_kind.is_some_and(|k| k.is_binary_viewer())
    }
}

/// Editör içi modal diyalog türleri.
pub(crate) enum EditorModal {
    NewFile {
        parent_dir: PathBuf,
    },
    NewDir {
        parent_dir: PathBuf,
    },
    Rename {
        target: PathBuf,
        current_name: String,
    },
    ConfirmDelete {
        target: PathBuf,
        name: String,
        is_dir: bool,
    },
    ConfirmCloseDirty {
        tab_index: usize,
        name: String,
    },
    GoToLine {
        max_lines: usize,
    },
    QuickOpen,
    TriggerWorkflow {
        workflow: zez::GitHubWorkflow,
    },
    ActionsLog {
        run_id: u64,
        title: String,
        url: String,
    },
    ActionsSettingEdit {
        kind: crate::editor_github_ui::ActionsSettingKind,
        editing_existing: bool,
    },
    ConfirmActionsSettingDelete {
        kind: crate::editor_github_ui::ActionsSettingKind,
        name: String,
    },
    ConfirmGitDiscard {
        path: PathBuf,
        rel_path: String,
        is_untracked: bool,
    },
    GitBranchPicker,
    GitCreateBranch {
        start_point: Option<String>,
    },
    GitCheckoutDetached,
    ToolResult {
        title: String,
    },
    #[allow(dead_code)]
    AskProject,
    EncodingAndEol,
    LaunchConfigs,
    Preferences,
}

/// Ağaç satırı için önbelleklenmiş düzleştirilmiş görünüm modeli.
pub(crate) struct FlatTreeRow {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) label: SharedString,
    pub(crate) is_dir: bool,
    pub(crate) depth: usize,
    pub(crate) is_expanded: bool,
    pub(crate) is_filtered: bool,
    pub(crate) resolved_icon: Option<Arc<std::path::Path>>,
    pub(crate) git_badge: Option<SharedString>,
}

pub(crate) struct CodeEditorView {
    pub(crate) dark_mode: bool,
    pub(crate) lang: Lang,
    pub(crate) root_dir: Option<PathBuf>,
    pub(crate) recent_dirs: Vec<String>,
    pub(crate) expanded_dirs: HashSet<PathBuf>,
    pub(crate) dir_cache: HashMap<PathBuf, Vec<EditorEntry>>,
    pub(crate) show_hidden: bool,
    pub(crate) ignore_noisy_dirs: bool,
    pub(crate) word_wrap: bool,
    pub(crate) show_line_numbers: bool,
    pub(crate) font_size: f32,
    pub(crate) tree_width: f32,
    pub(crate) terminal_height: f32,
    pub(crate) tree_split_state: Entity<ResizableState>,
    pub(crate) term_split_state: Entity<ResizableState>,
    pub(crate) workspaces: BTreeMap<String, SavedEditorWorkspace>,
    pub(crate) tree_filter: Entity<InputState>,
    pub(crate) tree_filter_text: String,
    pub(crate) search_results: Vec<EditorEntry>,
    pub(crate) tree_cache: std::cell::RefCell<crate::editor_tree::FlatTreeCache>,
    pub(crate) tree_scroll_handle: UniformListScrollHandle,
    pub(crate) _filter_sub: Subscription,

    pub(crate) tabs: Vec<EditorTab>,
    pub(crate) active_tab: Option<usize>,
    pub(crate) split_tab: Option<usize>,
    pub(crate) code_split_state: Entity<ResizableState>,

    // Hafif Git durumu (branch, dosya rozetleri, Kaynak Kontrol paneli ve renkli editör içi Diff)
    pub(crate) sidebar_mode: crate::editor_git_ui::EditorSidebarMode,
    pub(crate) git_branch: Option<String>,
    pub(crate) git_status: Option<zez::GitRepoStatus>,
    pub(crate) git_statuses: HashMap<PathBuf, String>,
    pub(crate) git_commits: Vec<zez::GitCommitSummary>,
    pub(crate) git_refs: Vec<zez::GitRefItem>,
    pub(crate) git_refs_loading: bool,
    pub(crate) git_branch_selected: usize,
    pub(crate) git_branch_pick_base: bool,
    pub(crate) diff_side_by_side: bool,
    pub(crate) git_commit_input: Entity<InputState>,
    pub(crate) git_busy: bool,
    pub(crate) git_refresh_in_flight: bool,
    pub(crate) git_refresh_pending: bool,
    pub(crate) last_git_poll: std::time::Instant,
    pub(crate) ext_check_in_flight: bool,
    pub(crate) git_diff_gen: u64,
    pub(crate) git_diff_cache: HashMap<(PathBuf, bool), crate::editor_git_ui::ActiveGitDiff>,
    pub(crate) active_diff: Option<crate::editor_git_ui::ActiveGitDiff>,
    pub(crate) tool_result_state: Entity<TextareaState>,
    pub(crate) _git_commit_sub: Subscription,

    // Yerel SQLite RAG ("Projeme Sor") durumu
    pub(crate) rag_query_input: Entity<InputState>,
    pub(crate) rag_hits: Vec<RagSourceHit>,
    pub(crate) rag_busy: bool,
    pub(crate) _rag_sub: Subscription,

    pub(crate) modal: Option<EditorModal>,
    pub(crate) modal_input: Entity<InputState>,
    pub(crate) quick_open_files: Vec<EditorEntry>,
    pub(crate) quick_open_results: Vec<EditorEntry>,
    pub(crate) quick_open_selected: usize,
    pub(crate) quick_open_gen: u64,
    pub(crate) quick_open_loading: bool,
    pub(crate) global_search_input: Entity<InputState>,
    pub(crate) global_replace_input: Entity<InputState>,
    pub(crate) global_search_case: bool,
    pub(crate) global_search_whole_word: bool,
    pub(crate) global_search_regex: bool,
    pub(crate) global_search_preserve_case: bool,
    pub(crate) global_search_show_replace: bool,
    pub(crate) global_search_busy: bool,
    pub(crate) global_search_gen: u64,
    pub(crate) global_search_debounce_gen: u64,
    pub(crate) global_search_collapsed: HashSet<PathBuf>,
    pub(crate) global_search_hits: Vec<zez::GlobalSearchHit>,
    pub(crate) _global_search_sub: Subscription,

    // GitHub Actions paneli durumu
    pub(crate) gh_workflows: Vec<zez::GitHubWorkflow>,
    pub(crate) gh_runs: Vec<zez::GitHubWorkflowRun>,
    pub(crate) gh_available: bool,
    pub(crate) gh_loading: bool,
    pub(crate) gh_busy: bool,
    pub(crate) gh_error: Option<String>,
    // VS Code tarzı daraltılabilir bölümler ve ağaç durumu
    pub(crate) gh_sec_current_branch_open: bool,
    pub(crate) gh_sec_workflows_open: bool,
    pub(crate) gh_sec_settings_open: bool,
    pub(crate) gh_expanded_runs: HashSet<u64>,
    pub(crate) gh_expanded_jobs: HashSet<u64>,
    pub(crate) gh_expanded_workflows: HashSet<String>,
    pub(crate) gh_run_jobs: HashMap<u64, Vec<zez::GitHubWorkflowJob>>,
    pub(crate) gh_run_jobs_loading: HashSet<u64>,
    pub(crate) gh_run_jobs_errors: HashMap<u64, String>,
    // Settings (Environments / Secrets / Variables)
    pub(crate) gh_set_envs_open: bool,
    pub(crate) gh_set_secrets_open: bool,
    pub(crate) gh_set_vars_open: bool,
    pub(crate) gh_environments: Vec<zez::GitHubEnvironment>,
    pub(crate) gh_secrets: Vec<zez::GitHubSecret>,
    pub(crate) gh_variables: Vec<zez::GitHubVariable>,
    pub(crate) gh_envs_loaded: bool,
    pub(crate) gh_secrets_loaded: bool,
    pub(crate) gh_vars_loaded: bool,
    pub(crate) gh_envs_loading: bool,
    pub(crate) gh_secrets_loading: bool,
    pub(crate) gh_vars_loading: bool,
    pub(crate) gh_envs_error: Option<String>,
    pub(crate) gh_secrets_error: Option<String>,
    pub(crate) gh_vars_error: Option<String>,
    pub(crate) gh_dispatch_branch_input: Entity<InputState>,
    pub(crate) gh_dispatch_inputs: Vec<(zez::WorkflowInput, Entity<InputState>)>,
    pub(crate) gh_setting_name_input: Entity<InputState>,
    pub(crate) gh_setting_value_input: Entity<InputState>,
    pub(crate) gh_log_raw: String,
    pub(crate) gh_log_lines: Vec<zez::ParsedActionsLogLine>,
    pub(crate) gh_log_errors_only: bool,
    pub(crate) gh_log_filter_job: Option<String>,
    pub(crate) gh_log_filter_step: Option<String>,
    pub(crate) format_on_save: bool,
    pub(crate) auto_save: bool,
    pub(crate) auto_save_gen: u64,
    pub(crate) status_msg: Option<(bool, SharedString)>,
    pub(crate) _modal_input_sub: Subscription,

    // Alt entegre terminal paneli durumu
    pub(crate) terminal_open: bool,
    pub(crate) terminal_shells: Vec<zez::TerminalShell>,
    pub(crate) terminal_selected_shell: usize,
    pub(crate) terminal_cwd: Option<PathBuf>,
    pub(crate) terminal_input: Entity<InputState>,
    pub(crate) terminal_output: crate::editor_terminal::TerminalBuffer,
    pub(crate) terminal_output_state: Entity<TextareaState>,
    pub(crate) terminal_history: Vec<String>,
    pub(crate) terminal_history_idx: Option<usize>,
    pub(crate) terminal_history_draft: String,
    pub(crate) terminal_error_links: Vec<zez::TerminalFileLocation>,
    pub(crate) terminal_running: bool,
    pub(crate) terminal_cancel: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) terminal_last_result: Option<(bool, String)>,
    pub(crate) _terminal_input_sub: Subscription,

    // VS Code `.vscode/launch.json` / otomatik çalıştırma yapılandırmaları
    pub(crate) launch_configs: Vec<zez::LaunchConfig>,
    pub(crate) selected_launch_idx: usize,
    pub(crate) selected_launch_action: zez::LaunchAction,

    // VS Code dosya ikonu teması (ör. Material Icon Theme)
    pub(crate) icon_theme: Option<zez::VsCodeIconTheme>,
    pub(crate) icon_theme_installing: bool,
    pub(crate) icon_theme_gen: u64,

    // Fare ile zoom (Ctrl+MouseScroll) ve orta tuş otomatik kaydırma durumu
    pub(crate) pane_bounds: std::rc::Rc<EditorPaneBounds>,
    pub(crate) ctrl_scroll_accum: f32,
    pub(crate) autoscroll: Option<AutoScrollState>,
    pub(crate) autoscroll_gen: u64,
    pub(crate) diff_scroll_handle: ScrollHandle,

    // VS Code tarzı Ayarlar / Tercihler (`settings.json` & `keybindings.json`) durumu
    pub(crate) focus_handle: FocusHandle,
    pub(crate) user_settings: zez::UserSettings,
    pub(crate) keybindings: BTreeMap<String, String>,
    pub(crate) fm_keybindings: BTreeMap<String, String>,
    pub(crate) pref_tab: crate::editor_settings_ui::PreferencesTab,
    pub(crate) pref_search_input: Entity<InputState>,
    pub(crate) pref_settings_json: Entity<TextareaState>,
    pub(crate) pref_keybinds_json: Entity<TextareaState>,
    pub(crate) pref_error: Option<String>,
    pub(crate) recording_keybind_cmd: Option<String>,
    pub(crate) _pref_search_sub: Subscription,
}

impl EventEmitter<EditorShellEvent> for CodeEditorView {}

impl CodeEditorView {
    pub(crate) fn new(
        dark_mode: bool,
        lang: Lang,
        cfg: &GuiConfig,
        initial_dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let recent_dirs = cfg.recent_editor_dirs.clone();
        let initial_files: Vec<PathBuf> = cfg
            .last_editor_files
            .iter()
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .collect();
        let initial_active_file = cfg.last_editor_active_file.as_ref().map(PathBuf::from);
        let initial_font_size = cfg.editor_font_size.unwrap_or(13.0).clamp(10.0, 28.0);
        let word_wrap = cfg.editor_word_wrap.unwrap_or(false);
        let show_line_numbers = cfg.editor_show_line_numbers.unwrap_or(true);
        let show_hidden = cfg.editor_show_hidden.unwrap_or(false);
        let ignore_noisy_dirs = cfg.editor_ignore_noisy_dirs.unwrap_or(true);
        let tree_width = cfg
            .editor_tree_width
            .unwrap_or(DEFAULT_EDITOR_TREE_WIDTH)
            .clamp(190.0, 520.0);
        let terminal_open = cfg.editor_terminal_open.unwrap_or(false);
        let terminal_height = cfg
            .editor_terminal_height
            .unwrap_or(DEFAULT_EDITOR_TERM_HEIGHT)
            .clamp(120.0, 1200.0);
        let launch_action = launch_action_from_str(cfg.editor_launch_action.as_deref());
        let format_on_save = cfg.editor_format_on_save.unwrap_or(false);
        let auto_save = cfg.editor_auto_save.unwrap_or(false);
        let workspaces = cfg.editor_workspaces.clone();

        let tree_split_state = cx.new(|_| ResizableState::default());
        let term_split_state = cx.new(|_| ResizableState::default());
        let code_split_state = cx.new(|_| ResizableState::default());
        let git_commit_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::locales::tr("commit_message_ph"))
        });
        let tool_result_state = cx.new(|cx| TextareaState::new(window, cx));
        let rag_query_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::locales::tr("ask_project_placeholder"))
        });

        let tree_filter = cx
            .new(|cx| InputState::new(window, cx).placeholder(crate::locales::tr("search_files")));
        let modal_input = cx.new(|cx| InputState::new(window, cx));
        let global_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::locales::tr("global_search_placeholder"))
        });
        let global_replace_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(crate::locales::tr("global_replace_placeholder"))
        });
        let gh_dispatch_branch_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::locales::tr("gh_branch_label"))
        });
        let gh_setting_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::locales::tr("gh_setting_name"))
        });
        let gh_setting_value_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::locales::tr("gh_setting_value"))
        });
        let terminal_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::locales::tr(
                "type_a_command_and_press_enter_e_g_git_status",
            ))
        });
        let terminal_output_state = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(crate::locales::tr(
                "type_a_command_below_and_press_enter_to_run_it",
            ))
        });

        let user_settings = zez::load_user_settings();
        let keybindings = zez::resolve_keybindings(&zez::load_user_keybindings());
        let fm_keybindings = zez::resolve_fm_keybindings(&zez::load_fm_keybindings());
        let focus_handle = cx.focus_handle();
        let pref_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(if lang == Lang::En {
                "Search commands or shortcuts…"
            } else {
                "Komut veya kısayol ara…"
            })
        });
        let pref_settings_json = cx.new(|cx| TextareaState::new(window, cx));
        let pref_keybinds_json = cx.new(|cx| TextareaState::new(window, cx));
        let pref_search_sub = cx.subscribe(&pref_search_input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        let filter_sub = cx.subscribe(&tree_filter, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let q = state.read(cx).value().to_string();
                this.tree_filter_text = q;
                this.refresh_search_results();
                this.invalidate_tree_rows();
                cx.notify();
            }
        });

        let modal_input_sub = cx.subscribe_in(
            &modal_input,
            window,
            |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    this.submit_modal(window, cx);
                }
                InputEvent::Change => {
                    if matches!(this.modal, Some(EditorModal::QuickOpen)) {
                        let q = state.read(cx).value().to_string();
                        this.update_quick_open_results(&q);
                        cx.notify();
                    } else if matches!(this.modal, Some(EditorModal::GitBranchPicker)) {
                        this.git_branch_selected = 0;
                        cx.notify();
                    }
                }
                _ => {}
            },
        );

        let terminal_input_sub = cx.subscribe_in(
            &terminal_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.run_terminal_input(window, cx);
                }
            },
        );

        let global_search_sub = cx.subscribe_in(
            &global_search_input,
            window,
            |this, _, event: &InputEvent, _window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    this.global_search_debounce_gen =
                        this.global_search_debounce_gen.wrapping_add(1);
                    this.run_global_search_async(cx);
                }
                InputEvent::Change => {
                    this.schedule_global_search(cx);
                }
                _ => {}
            },
        );

        let git_commit_sub = cx.subscribe_in(
            &git_commit_input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    this.git_commit_staged(window, cx);
                }
                InputEvent::Change => {
                    cx.notify();
                }
                _ => {}
            },
        );

        let rag_sub = cx.subscribe_in(
            &rag_query_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.run_project_rag(false, window, cx);
                }
            },
        );

        let terminal_shells = zez::detect_available_shells();
        let terminal_selected_shell = cfg
            .editor_terminal_shell
            .as_deref()
            .and_then(|saved| terminal_shells.iter().position(|s| s.label == saved))
            .unwrap_or(0);

        let mut view = Self {
            dark_mode,
            lang,
            root_dir: None,
            recent_dirs,
            expanded_dirs: HashSet::new(),
            dir_cache: HashMap::new(),
            show_hidden,
            ignore_noisy_dirs,
            word_wrap,
            show_line_numbers,
            font_size: initial_font_size,
            tree_width,
            terminal_height,
            tree_split_state,
            term_split_state,
            workspaces,
            tree_filter,
            tree_filter_text: String::new(),
            search_results: Vec::new(),
            tree_cache: std::cell::RefCell::new(crate::editor_tree::FlatTreeCache::new()),
            tree_scroll_handle: UniformListScrollHandle::new(),
            _filter_sub: filter_sub,
            tabs: Vec::new(),
            active_tab: None,
            split_tab: None,
            code_split_state,
            sidebar_mode: crate::editor_git_ui::EditorSidebarMode::Explorer,
            git_branch: None,
            git_status: None,
            git_statuses: HashMap::new(),
            git_commits: Vec::new(),
            git_refs: Vec::new(),
            git_refs_loading: false,
            git_branch_selected: 0,
            git_branch_pick_base: false,
            diff_side_by_side: true,
            git_commit_input,
            git_busy: false,
            git_refresh_in_flight: false,
            git_refresh_pending: false,
            last_git_poll: std::time::Instant::now(),
            ext_check_in_flight: false,
            git_diff_gen: 0,
            git_diff_cache: HashMap::new(),
            active_diff: None,
            tool_result_state,
            _git_commit_sub: git_commit_sub,
            rag_query_input,
            rag_hits: Vec::new(),
            rag_busy: false,
            _rag_sub: rag_sub,
            modal: None,
            modal_input,
            quick_open_files: Vec::new(),
            quick_open_results: Vec::new(),
            quick_open_selected: 0,
            quick_open_gen: 0,
            quick_open_loading: false,
            global_search_input,
            global_replace_input,
            global_search_case: false,
            global_search_whole_word: false,
            global_search_regex: false,
            global_search_preserve_case: false,
            global_search_show_replace: true,
            global_search_busy: false,
            global_search_gen: 0,
            global_search_debounce_gen: 0,
            global_search_collapsed: HashSet::new(),
            global_search_hits: Vec::new(),
            _global_search_sub: global_search_sub,
            gh_workflows: Vec::new(),
            gh_runs: Vec::new(),
            gh_available: false,
            gh_loading: false,
            gh_busy: false,
            gh_error: None,
            gh_sec_current_branch_open: true,
            gh_sec_workflows_open: true,
            gh_sec_settings_open: true,
            gh_expanded_runs: HashSet::new(),
            gh_expanded_jobs: HashSet::new(),
            gh_expanded_workflows: HashSet::new(),
            gh_run_jobs: HashMap::new(),
            gh_run_jobs_loading: HashSet::new(),
            gh_run_jobs_errors: HashMap::new(),
            gh_set_envs_open: false,
            gh_set_secrets_open: false,
            gh_set_vars_open: false,
            gh_environments: Vec::new(),
            gh_secrets: Vec::new(),
            gh_variables: Vec::new(),
            gh_envs_loaded: false,
            gh_secrets_loaded: false,
            gh_vars_loaded: false,
            gh_envs_loading: false,
            gh_secrets_loading: false,
            gh_vars_loading: false,
            gh_envs_error: None,
            gh_secrets_error: None,
            gh_vars_error: None,
            gh_dispatch_branch_input,
            gh_dispatch_inputs: Vec::new(),
            gh_setting_name_input,
            gh_setting_value_input,
            gh_log_raw: String::new(),
            gh_log_lines: Vec::new(),
            gh_log_errors_only: false,
            gh_log_filter_job: None,
            gh_log_filter_step: None,
            format_on_save,
            auto_save,
            auto_save_gen: 0,
            status_msg: None,
            _modal_input_sub: modal_input_sub,
            terminal_open,
            terminal_shells,
            terminal_selected_shell,
            terminal_cwd: None,
            terminal_input,
            terminal_output: crate::editor_terminal::TerminalBuffer::new(),
            terminal_output_state,
            terminal_history: Vec::new(),
            terminal_history_idx: None,
            terminal_history_draft: String::new(),
            terminal_error_links: Vec::new(),
            terminal_running: false,
            terminal_cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            terminal_last_result: None,
            _terminal_input_sub: terminal_input_sub,
            launch_configs: Vec::new(),
            selected_launch_idx: 0,
            selected_launch_action: launch_action,
            icon_theme: None,
            icon_theme_installing: false,
            icon_theme_gen: 0,
            pane_bounds: std::rc::Rc::new(EditorPaneBounds::default()),
            ctrl_scroll_accum: 0.0,
            autoscroll: None,
            autoscroll_gen: 0,
            diff_scroll_handle: ScrollHandle::new(),
            focus_handle,
            user_settings,
            keybindings,
            fm_keybindings,
            pref_tab: crate::editor_settings_ui::PreferencesTab::Settings,
            pref_search_input,
            pref_settings_json,
            pref_keybinds_json,
            pref_error: None,
            recording_keybind_cmd: None,
            _pref_search_sub: pref_search_sub,
        };

        if let Some(dir) = initial_dir.as_ref() {
            view.set_root_dir(dir.clone(), false, window, cx);
        }
        let dir_matches = |file: &std::path::Path| match initial_dir.as_ref() {
            Some(dir) => {
                if cfg!(target_os = "windows") {
                    let f = file.to_string_lossy().to_ascii_lowercase();
                    let d = dir.to_string_lossy().to_ascii_lowercase();
                    f.starts_with(&d)
                } else {
                    file.starts_with(dir)
                }
            }
            None => true,
        };
        let same_as_last_dir = match (initial_dir.as_ref(), cfg.last_editor_dir.as_ref()) {
            (Some(d), Some(last)) => {
                if cfg!(target_os = "windows") {
                    d.to_string_lossy()
                        .eq_ignore_ascii_case(last.trim_end_matches(['\\', '/']))
                        || d.to_string_lossy()
                            .trim_end_matches(['\\', '/'])
                            .eq_ignore_ascii_case(last.trim_end_matches(['\\', '/']))
                } else {
                    d == std::path::Path::new(last)
                }
            }
            (None, _) => true,
            (Some(_), None) => false,
        };
        if same_as_last_dir {
            for file in initial_files {
                if file.is_file() && dir_matches(&file) {
                    view.open_file_in_tab_internal(file, false, window, cx);
                }
            }
            if let Some(active_path) = initial_active_file {
                if dir_matches(&active_path) {
                    if let Some(idx) = view.tabs.iter().position(|t| t.path == active_path) {
                        view.active_tab = Some(idx);
                    }
                }
            }
        }

        // VS Code ikon temasını UI thread'ini bloklamadan arka planda keşfet.
        view.icon_theme_gen = view.icon_theme_gen.wrapping_add(1);
        let icon_gen = view.icon_theme_gen;
        let icon_task = cx
            .background_executor()
            .spawn(async move { zez::discover_vscode_icon_theme() });
        cx.spawn(async move |this, cx| {
            let found = icon_task.await;
            let _ = this.update(cx, |view, cx| {
                if view.icon_theme_gen == icon_gen && view.icon_theme.is_none() {
                    if let Some(theme) = found {
                        view.icon_theme = Some(theme);
                        view.invalidate_tree_rows();
                        cx.notify();
                    }
                }
            });
        })
        .detach();

        // Açık sekmelerde diskten dış değişiklik kontrolü (pencere etkinse 3s, değilse 10s).
        cx.spawn_in(window, async move |this, cx| {
            let mut active = true;
            loop {
                let delay = if active {
                    std::time::Duration::from_millis(3000)
                } else {
                    std::time::Duration::from_millis(10000)
                };
                cx.background_executor().timer(delay).await;
                let alive = this.update_in(cx, |view, window, cx| {
                    active = window.is_window_active();
                    view.check_external_file_changes(active, window, cx);
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        view
    }

    pub(crate) fn reload_icon_theme(&mut self, cx: &mut Context<Self>) {
        self.icon_theme_gen = self.icon_theme_gen.wrapping_add(1);
        let gen = self.icon_theme_gen;
        let task = cx
            .background_executor()
            .spawn(async move { zez::discover_vscode_icon_theme() });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |view, cx| {
                if view.icon_theme_gen != gen {
                    return;
                }
                view.icon_theme = found;
                view.invalidate_tree_rows();
                let msg = if let Some(theme) = &view.icon_theme {
                    format!(
                        "{}: {}",
                        crate::locales::tr("icon_theme_loaded"),
                        theme.theme_name
                    )
                } else {
                    crate::locales::tr("no_installed_vs_code_icon_theme_found_you_can").to_string()
                };
                view.status_msg = Some((view.icon_theme.is_none(), msg.into()));
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn install_icon_theme(&mut self, cx: &mut Context<Self>) {
        if self.icon_theme_installing {
            return;
        }
        self.icon_theme_installing = true;
        self.status_msg = Some((
            false,
            crate::locales::tr("downloading_and_installing_material_icon_theme").into(),
        ));
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { zez::install_material_icon_theme() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.icon_theme_installing = false;
                match result {
                    Ok(theme) => {
                        let name = theme.theme_name.clone();
                        this.icon_theme_gen = this.icon_theme_gen.wrapping_add(1);
                        this.icon_theme = Some(theme);
                        this.invalidate_tree_rows();
                        this.status_msg = Some((
                            false,
                            format!("{}: {}", crate::locales::tr("icon_theme_installed"), name)
                                .into(),
                        ));
                    }
                    Err(err) => {
                        this.status_msg = Some((
                            true,
                            format!(
                                "{}: {}",
                                crate::locales::tr("icon_theme_install_failed"),
                                err
                            )
                            .into(),
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn save_current_workspace(&mut self) {
        let Some(root) = self.root_dir.as_ref() else {
            return;
        };
        let key = root.display().to_string();
        let mut expanded_dirs: Vec<String> = self
            .expanded_dirs
            .iter()
            .filter(|p| p.is_dir())
            .map(|p| p.display().to_string())
            .collect();
        expanded_dirs.sort();
        let open_files: Vec<String> = self
            .tabs
            .iter()
            .map(|t| t.path.display().to_string())
            .collect();
        let active_file = self
            .active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.path.display().to_string());
        self.workspaces.insert(
            key,
            SavedEditorWorkspace {
                expanded_dirs,
                open_files,
                active_file,
            },
        );
    }

    pub(crate) fn config_snapshot(&self) -> EditorConfigSnapshot {
        let mut workspaces = self.workspaces.clone();
        if let Some(root) = self.root_dir.as_ref() {
            let mut expanded_dirs: Vec<String> = self
                .expanded_dirs
                .iter()
                .filter(|p| p.is_dir())
                .map(|p| p.display().to_string())
                .collect();
            expanded_dirs.sort();
            let open_files: Vec<String> = self
                .tabs
                .iter()
                .map(|t| t.path.display().to_string())
                .collect();
            let active_file = self
                .active_tab
                .and_then(|i| self.tabs.get(i))
                .map(|t| t.path.display().to_string());
            workspaces.insert(
                root.display().to_string(),
                SavedEditorWorkspace {
                    expanded_dirs,
                    open_files,
                    active_file,
                },
            );
        }
        EditorConfigSnapshot {
            dark_mode: self.dark_mode,
            lang: self.lang,
            recent_editor_dirs: self.recent_dirs.clone(),
            last_editor_dir: self.root_dir.as_ref().map(|p| p.display().to_string()),
            last_editor_files: self
                .tabs
                .iter()
                .map(|t| t.path.display().to_string())
                .collect(),
            last_editor_active_file: self
                .active_tab
                .and_then(|i| self.tabs.get(i))
                .map(|t| t.path.display().to_string()),
            editor_font_size: self.font_size,
            word_wrap: self.word_wrap,
            show_line_numbers: self.show_line_numbers,
            show_hidden: self.show_hidden,
            ignore_noisy_dirs: self.ignore_noisy_dirs,
            tree_width: self.tree_width,
            terminal_open: self.terminal_open,
            terminal_height: self.terminal_height,
            terminal_shell: self
                .terminal_shells
                .get(self.terminal_selected_shell)
                .map(|s| s.label.clone()),
            launch_action: launch_action_to_str(self.selected_launch_action).to_string(),
            format_on_save: self.format_on_save,
            auto_save: self.auto_save,
            workspaces,
        }
    }

    pub(crate) fn emit_config_changed(&self, cx: &mut Context<Self>) {
        cx.emit(EditorShellEvent::ConfigChanged(Box::new(
            self.config_snapshot(),
        )));
    }

    pub(crate) fn sync_prefs(
        &mut self,
        dark_mode: bool,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dark_mode != dark_mode {
            self.dark_mode = dark_mode;
            self.invalidate_tree_rows();
        }
        self.lang = lang;
        let placeholder = crate::locales::tr("search_files");
        self.tree_filter.update(cx, |s, cx| {
            s.set_placeholder(placeholder, window, cx);
        });
        cx.notify();
    }

    fn render_top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let root_label = self
            .root_dir
            .as_ref()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| crate::locales::tr("no_folder_opened").to_string());
        let dirty_count = self.tabs.iter().filter(|t| t.dirty).count();

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(border)
            .bg(cx.theme().title_bar)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted)
                            .child(root_label),
                    )
                    .when(self.root_dir.is_some(), |el| {
                        el.child(
                            Button::new("ed-refresh-tree")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .accessibility_label(crate::locales::tr("ed_tip_refresh_tree"))
                                .tooltip(crate::locales::tr("ed_tip_refresh_tree"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_tree(cx);
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .when(self.active_tab.is_some() && dirty_count > 0, |el| {
                        el.child(
                            Button::new("ed-save-btn")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .icon(IconName::Save)
                                .label(crate::locales::tr("save"))
                                .tooltip(crate::locales::tr("ed_tip_save"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_active_tab(window, cx);
                                })),
                        )
                        .when(dirty_count >= 2, |row| {
                            row.child(
                                Button::new("ed-save-all-btn")
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label(format!(
                                        "{} ({})",
                                        crate::locales::tr("all"),
                                        dirty_count
                                    ))
                                    .tooltip(crate::locales::tr("ed_tip_save_all"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.save_all_tabs(window, cx);
                                    })),
                            )
                        })
                    })
                    .when(self.root_dir.is_some(), |el| {
                        let search_shortcut = self.shortcut_display("editor.globalSearch");
                        let quick_open_shortcut = self.shortcut_display("editor.quickOpen");
                        el.child(
                            Button::new("ed-global-search-btn")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(search_shortcut)
                                .tooltip(crate::locales::tr("ed_tip_global_search"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_global_search_panel(window, cx);
                                })),
                        )
                        .child(
                            Button::new("ed-quick-open-btn")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .icon(IconName::Search)
                                .label(quick_open_shortcut)
                                .tooltip(crate::locales::tr("ed_tip_quick_open"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_quick_open_modal(window, cx);
                                })),
                        )
                    })
                    .when(self.root_dir.is_some(), |el| {
                        let active_cfg_name = self
                            .launch_configs
                            .get(self.selected_launch_idx)
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| crate::locales::tr("config").to_string());
                        let action_tag = match self.selected_launch_action {
                            zez::LaunchAction::Run => "Run",
                            zez::LaunchAction::Build => "Build",
                            zez::LaunchAction::Test => "Test",
                        };
                        let short_cfg: String = if active_cfg_name.chars().count() > 18 {
                            format!(
                                "{}… ({}) ▾",
                                active_cfg_name.chars().take(17).collect::<String>(),
                                action_tag
                            )
                        } else {
                            format!("{} ({}) ▾", active_cfg_name, action_tag)
                        };
                        let run_label = match self.selected_launch_action {
                            zez::LaunchAction::Run => crate::locales::tr("run_3"),
                            zez::LaunchAction::Build => crate::locales::tr("build"),
                            zez::LaunchAction::Test => crate::locales::tr("test_2"),
                        };
                        el.child(
                            Button::new("ed-launch-picker")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(short_cfg)
                                .tooltip(crate::locales::tr("ed_tip_launch_picker"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_launch_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("ed-launch-run")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(run_label)
                                .tooltip(crate::locales::tr("ed_tip_launch_run"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let action = this.selected_launch_action;
                                    this.run_launch_config(None, action, window, cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("ed-toggle-terminal")
                            .cursor_pointer()
                            .when(self.terminal_open, |b| b.primary())
                            .when(!self.terminal_open, |b| b.outline())
                            .small()
                            .icon(IconName::SquareTerminal)
                            .label(crate::locales::tr("terminal_2"))
                            .tooltip(crate::locales::tr("ed_tip_toggle_terminal"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_terminal(window, cx);
                            })),
                    ),
            )
    }

    pub(crate) fn render_tabs_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};

        let border = cx.theme().border;
        let active_bg = cx.theme().background;
        let primary = cx.theme().primary;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let ed_entity = cx.entity().clone();
        let root_dir = self.root_dir.clone();
        let tab_count = self.tabs.len();
        let diff_tab_el = self.active_diff.as_ref().map(|d| {
            let label = format!("⇄ {}", d.name);
            div()
                .id("ed-tab-active-diff")
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap_1()
                .h(px(37.))
                .px_2p5()
                .border_r_1()
                .border_color(border)
                .bg(active_bg)
                .text_color(fg)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
                .child(
                    Button::new("ed-tab-diff-close")
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .label("×")
                        .accessibility_label(crate::locales::tr("diff_tip_close"))
                        .tooltip(crate::locales::tr("diff_tip_close"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.active_diff = None;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(2.))
                        .bg(primary),
                )
        });

        div()
            .flex_none()
            .w_full()
            .h(px(38.))
            .border_b_1()
            .border_color(border)
            .bg(cx.theme().tab_bar)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .w_full()
                    .overflow_x_scrollbar()
                    .id("ed-tabs-scroll")
                    .children(self.tabs.iter().enumerate().map(|(idx, tab)| {
                        let is_active = self.active_diff.is_none() && self.active_tab == Some(idx);
                        let is_preview = tab.is_preview;
                        let title = if tab.dirty {
                            format!("● {}", tab.name)
                        } else {
                            tab.name.clone()
                        };
                        let tab_path = tab.path.clone();
                        let rel_path = root_dir
                            .as_ref()
                            .and_then(|r| tab_path.strip_prefix(r).ok())
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                            .unwrap_or_else(|| tab_path.display().to_string());
                        let ed_ctx = ed_entity.clone();
                        let has_others = tab_count > 1;
                        let has_right = idx + 1 < tab_count;

                        div()
                            .id(SharedString::from(format!("ed-tab-wrap-{}", idx)))
                            .relative()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap_1()
                            .h(px(37.))
                            .px_2p5()
                            .border_r_1()
                            .border_color(border)
                            .when(is_active, |el| el.bg(active_bg))
                            .on_mouse_down(
                                MouseButton::Middle,
                                cx.listener(move |this, _, _, cx| {
                                    this.request_close_tab(idx, cx);
                                }),
                            )
                            .context_menu(move |menu, _, _| {
                                let ed_s = ed_ctx.clone();
                                let ed_c = ed_ctx.clone();
                                let ed_o = ed_ctx.clone();
                                let ed_r = ed_ctx.clone();
                                let ed_a = ed_ctx.clone();
                                let p_abs = tab_path.clone();
                                let p_rel = rel_path.clone();
                                let p_rev = tab_path.clone();
                                menu.item(
                                    PopupMenuItem::new(crate::locales::tr("split_right")).on_click(
                                        move |_, _, cx| {
                                            ed_s.update(cx, |e, cx| {
                                                if let Some(t) = e.tabs.get_mut(idx) {
                                                    t.is_preview = false;
                                                }
                                                e.split_tab = Some(idx);
                                                cx.notify();
                                            });
                                        },
                                    ),
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new(crate::locales::tr("close_tab")).on_click(
                                        move |_, _, cx| {
                                            ed_c.update(cx, |e, cx| e.request_close_tab(idx, cx));
                                        },
                                    ),
                                )
                                .item(
                                    PopupMenuItem::new(crate::locales::tr("close_other_tabs"))
                                        .disabled(!has_others)
                                        .on_click(move |_, _, cx| {
                                            ed_o.update(cx, |e, cx| e.close_other_tabs(idx, cx));
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(crate::locales::tr("close_tabs_to_right"))
                                        .disabled(!has_right)
                                        .on_click(move |_, _, cx| {
                                            ed_r.update(cx, |e, cx| e.close_tabs_to_right(idx, cx));
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(crate::locales::tr("close_all_tabs"))
                                        .on_click(move |_, _, cx| {
                                            ed_a.update(cx, |e, cx| e.close_all_tabs(cx));
                                        }),
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new(crate::locales::tr("copy_path"))
                                        .icon(IconName::Copy)
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                p_abs.display().to_string(),
                                            ));
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(crate::locales::tr("copy_relative_path"))
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                p_rel.clone(),
                                            ));
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(crate::locales::tr("reveal_in_explorer"))
                                        .icon(IconName::FolderOpen)
                                        .on_click(move |_, _, cx| {
                                            cx.reveal_path(&p_rev);
                                        }),
                                )
                            })
                            .child(
                                Button::new(SharedString::from(format!("ed-tab-{}", idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .child(div().when(is_preview, |el| el.italic()).child(title))
                                    .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                                        let mut pinned = false;
                                        if ev.click_count() >= 2 {
                                            if let Some(tab) = this.tabs.get_mut(idx) {
                                                if tab.is_preview {
                                                    tab.is_preview = false;
                                                    pinned = true;
                                                }
                                            }
                                        }
                                        let was_active = this.active_diff.is_none()
                                            && this.active_tab == Some(idx);
                                        this.active_diff = None;
                                        this.active_tab = Some(idx);
                                        if pinned || !was_active {
                                            this.save_current_workspace();
                                            this.emit_config_changed(cx);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("ed-tab-close-{}", idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("×")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_close_tab(idx, cx);
                                    })),
                            )
                            .when(is_active, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .right_0()
                                        .bottom_0()
                                        .h(px(2.))
                                        .bg(primary),
                                )
                            })
                            .text_color(if is_active { fg } else { muted })
                    }))
                    .children(diff_tab_el),
            )
    }

    fn render_breadcrumb_bar(&self, idx: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(tab) = self.tabs.get(idx) else {
            return div().into_any_element();
        };
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let rel = self
            .root_dir
            .as_ref()
            .and_then(|r| tab.path.strip_prefix(r).ok())
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| tab.path.display().to_string());
        let parts: Vec<String> = rel
            .split('/')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        let last_idx = parts.len().saturating_sub(1);

        let icon_el: AnyElement = if let Some(svg_path) = self
            .icon_theme
            .as_ref()
            .and_then(|t| t.resolve_icon(&tab.name, false, false, self.dark_mode))
        {
            img(svg_path.to_path_buf())
                .size(px(14.))
                .flex_none()
                .into_any_element()
        } else {
            Icon::new(IconName::File)
                .size(px(13.))
                .flex_none()
                .text_color(muted)
                .into_any_element()
        };

        let preview_controls = self.render_preview_toolbar_controls(idx, tab, cx);

        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .h(px(30.))
            .px_3()
            .border_b_1()
            .border_color(border)
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(icon_el)
                    .children(parts.into_iter().enumerate().flat_map(|(i, part)| {
                        let is_last = i == last_idx;
                        let mut els: Vec<AnyElement> = Vec::new();
                        if i > 0 {
                            els.push(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child("›")
                                    .into_any_element(),
                            );
                        }
                        els.push(
                            div()
                                .text_xs()
                                .when(is_last, |d| {
                                    d.font_weight(FontWeight::MEDIUM).text_color(fg)
                                })
                                .when(!is_last, |d| d.text_color(muted))
                                .truncate()
                                .child(part)
                                .into_any_element(),
                        );
                        els
                    })),
            )
            .children(preview_controls)
            .into_any_element()
    }

    /// Orta alanda `Ctrl+MouseScroll` olayını yakalayıp aktif görünümü (kod, diff veya önizleme) yakınlaştırır.
    pub(crate) fn handle_center_ctrl_scroll(
        &mut self,
        event: &ScrollEvent,
        cx: &mut Context<Self>,
    ) {
        let raw_y = match event.delta {
            ScrollDelta::Lines(p) => {
                if p.y.abs() < f32::EPSILON {
                    return;
                }
                self.ctrl_scroll_accum = 0.0;
                p.y.signum()
            }
            ScrollDelta::Pixels(p) => {
                let dy = p.y.as_f32();
                if dy.abs() < f32::EPSILON {
                    return;
                }
                if (self.ctrl_scroll_accum > 0.0 && dy < 0.0)
                    || (self.ctrl_scroll_accum < 0.0 && dy > 0.0)
                {
                    self.ctrl_scroll_accum = 0.0;
                }
                self.ctrl_scroll_accum += dy;
                let threshold = 24.0;
                if self.ctrl_scroll_accum.abs() < threshold {
                    return;
                }
                let steps = (self.ctrl_scroll_accum / threshold).trunc();
                self.ctrl_scroll_accum -= steps * threshold;
                steps
            }
        };
        if raw_y == 0.0 {
            return;
        }
        let steps = raw_y.clamp(-4.0, 4.0);

        if self.active_diff.is_some() {
            self.adjust_font_size(steps, cx);
            return;
        }
        let Some(idx) = self.active_tab else {
            return;
        };
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        let on_right = self
            .pane_bounds
            .right
            .get()
            .is_some_and(|b| b.contains(&event.position));
        let kind = tab.preview_kind;
        let mode = tab.preview_mode;

        match kind {
            Some(zez::EditorPreviewKind::Image) => {
                self.step_image_zoom_wheel(idx, steps, cx);
            }
            Some(zez::EditorPreviewKind::Pdf) => {
                self.step_pdf_zoom_wheel(idx, steps, cx);
            }
            Some(zez::EditorPreviewKind::Svg)
                if mode == crate::editor_preview_ui::EditorPreviewMode::Preview
                    || (mode == crate::editor_preview_ui::EditorPreviewMode::Split && on_right) =>
            {
                self.step_image_zoom_wheel(idx, steps, cx);
            }
            Some(zez::EditorPreviewKind::Markdown | zez::EditorPreviewKind::Html)
                if mode == crate::editor_preview_ui::EditorPreviewMode::Preview
                    || (mode == crate::editor_preview_ui::EditorPreviewMode::Split && on_right) =>
            {
                self.step_preview_zoom_wheel(idx, steps, cx);
            }
            _ => {
                self.adjust_font_size(steps, cx);
            }
        }
    }

    fn resolve_autoscroll_target(&self, pos: Point<Pixels>) -> Option<AutoScrollTarget> {
        if self.active_diff.is_some() {
            return Some(AutoScrollTarget::Scroll(self.diff_scroll_handle.clone()));
        }
        let idx = self.active_tab?;
        let tab = self.tabs.get(idx)?;
        let on_right = self
            .pane_bounds
            .right
            .get()
            .is_some_and(|b| b.contains(&pos));

        if tab.is_binary_preview() {
            return Some(AutoScrollTarget::Scroll(tab.preview_scroll_handle.clone()));
        }
        if tab.preview_kind.is_some_and(|k| k.supports_source_toggle()) {
            let mode = tab.preview_mode;
            if mode == crate::editor_preview_ui::EditorPreviewMode::Preview
                || (mode == crate::editor_preview_ui::EditorPreviewMode::Split && on_right)
            {
                return Some(AutoScrollTarget::Scroll(tab.preview_scroll_handle.clone()));
            }
        }
        if on_right {
            if let Some(split_tab) = self.split_tab.and_then(|si| self.tabs.get(si)) {
                return Some(AutoScrollTarget::Code(split_tab.state.clone()));
            }
        }
        Some(AutoScrollTarget::Code(tab.state.clone()))
    }

    pub(crate) fn start_autoscroll(
        &mut self,
        pos: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.resolve_autoscroll_target(pos) else {
            return;
        };
        if let AutoScrollTarget::Scroll(ref handle) = target {
            let max = handle.max_offset();
            if max.y <= px(1.0) && max.x <= px(1.0) {
                return;
            }
        }

        self.autoscroll_gen = self.autoscroll_gen.wrapping_add(1);
        let gen = self.autoscroll_gen;
        self.autoscroll = Some(AutoScrollState {
            anchor_pos: pos,
            current_pos: pos,
            started_at: std::time::Instant::now(),
            is_dragging: false,
            middle_down: true,
            target,
        });
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let mut last_tick = std::time::Instant::now();
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(16))
                    .await;
                let now = std::time::Instant::now();
                let dt = (now - last_tick).as_secs_f32().clamp(0.001, 0.05);
                last_tick = now;

                let alive = this.update_in(cx, |view, _, cx| {
                    if view.autoscroll_gen != gen {
                        return false;
                    }
                    if view.modal.is_some() {
                        view.stop_autoscroll(cx);
                        return false;
                    }
                    let Some(state) = view.autoscroll.as_ref() else {
                        return false;
                    };
                    let dy_px = (state.current_pos.y - state.anchor_pos.y).as_f32();
                    let dx_px = (state.current_pos.x - state.anchor_pos.x).as_f32();
                    let deadzone = 12.0;

                    let speed_from_delta = |raw: f32| -> f32 {
                        let abs = raw.abs();
                        if abs <= deadzone {
                            0.0
                        } else {
                            let dist = abs - deadzone;
                            let mag = (dist * 4.5 + dist * dist * 0.08).clamp(0.0, 9000.0);
                            mag.copysign(raw)
                        }
                    };

                    let step_y = speed_from_delta(dy_px) * dt;
                    let step_x = speed_from_delta(dx_px) * dt;
                    if step_y.abs() < 0.01 && step_x.abs() < 0.01 {
                        return true;
                    }

                    match state.target.clone() {
                        AutoScrollTarget::Code(editor) => {
                            editor.update(cx, |ed, cx| {
                                if step_x.abs() >= 0.01 {
                                    let cur = ed.scroll_offset();
                                    let next_x = (cur.x - px(step_x)).min(px(0.0));
                                    let next_y = cur.y - px(step_y);
                                    ed.set_scroll_offset(point(next_x, next_y), cx);
                                } else {
                                    ed.scroll_by_y_f64(-f64::from(step_y), cx);
                                }
                            });
                        }
                        AutoScrollTarget::Scroll(handle) => {
                            let cur = handle.offset();
                            let max = handle.max_offset();
                            let max_x = max.x.max(px(0.0));
                            let max_y = max.y.max(px(0.0));
                            let next_x = (cur.x - px(step_x)).clamp(-max_x, px(0.0));
                            let next_y = (cur.y - px(step_y)).clamp(-max_y, px(0.0));
                            if (next_x - cur.x).abs() > px(0.01)
                                || (next_y - cur.y).abs() > px(0.01)
                            {
                                handle.set_offset(point(next_x, next_y));
                                cx.notify();
                            }
                        }
                    }
                    true
                });

                match alive {
                    Ok(true) => {}
                    _ => break,
                }
            }
        })
        .detach();
    }

    pub(crate) fn stop_autoscroll(&mut self, cx: &mut Context<Self>) {
        if self.autoscroll.take().is_some() {
            self.autoscroll_gen = self.autoscroll_gen.wrapping_add(1);
            cx.notify();
        }
    }

    fn render_pane_bounds_tracker(&self, is_left: bool) -> AnyElement {
        let cell = if is_left {
            self.pane_bounds.left.clone()
        } else {
            self.pane_bounds.right.clone()
        };
        div()
            .absolute()
            .inset_0()
            .child(canvas(
                |_, _, _| (),
                move |bounds, _, _, _| {
                    cell.set(Some(bounds));
                },
            ))
            .into_any_element()
    }

    /// Orta kod/önizleme alanında `Ctrl+MouseScroll` zoom ve orta fare tuşu otomatik kaydırma
    /// olaylarını `DispatchPhase::Capture` aşamasında yakalayan görünmez katman + çapa göstergesi.
    pub(crate) fn render_editor_pointer_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        let pane_bounds = self.pane_bounds.clone();
        let ed_scroll = cx.entity().clone();
        let ed_down = cx.entity().clone();
        let ed_move = cx.entity().clone();
        let ed_up = cx.entity().clone();
        let ed_key = cx.entity().clone();

        let anchor_ui: Option<AnyElement> = self.autoscroll.as_ref().map(|state| {
            let origin = pane_bounds
                .area
                .get()
                .map(|b| b.origin)
                .unwrap_or(point(px(0.0), px(0.0)));
            let local_x = (state.anchor_pos.x - origin.x).as_f32() - 15.0;
            let local_y = (state.anchor_pos.y - origin.y).as_f32() - 15.0;
            let dy = (state.current_pos.y - state.anchor_pos.y).as_f32();
            let up_active = dy < -12.0;
            let down_active = dy > 12.0;
            let active_color = cx.theme().primary;
            let muted_color = cx.theme().muted_foreground;
            let badge_bg = cx.theme().popover.opacity(0.95);
            let badge_border = cx.theme().primary.opacity(0.85);

            div()
                .absolute()
                .inset_0()
                .cursor(CursorStyle::ResizeUpDown)
                .child(
                    div()
                        .absolute()
                        .left(px(local_x.max(4.0)))
                        .top(px(local_y.max(4.0)))
                        .w(px(30.0))
                        .h(px(30.0))
                        .rounded_full()
                        .bg(badge_bg)
                        .border_1()
                        .border_color(badge_border)
                        .shadow_md()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_size(px(7.0))
                                .line_height(px(8.0))
                                .text_color(if up_active { active_color } else { muted_color })
                                .child("▲"),
                        )
                        .child(div().w(px(4.0)).h(px(4.0)).rounded_full().bg(active_color))
                        .child(
                            div()
                                .text_size(px(7.0))
                                .line_height(px(8.0))
                                .text_color(if down_active {
                                    active_color
                                } else {
                                    muted_color
                                })
                                .child("▼"),
                        ),
                )
                .into_any_element()
        });

        div()
            .absolute()
            .inset_0()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        pane_bounds.area.set(Some(bounds));

                        let area_scroll = bounds;
                        let e_scroll = ed_scroll.clone();
                        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                            if phase == DispatchPhase::Capture
                                && event.modifiers.control
                                && area_scroll.contains(&event.position)
                            {
                                let handled = e_scroll.update(cx, |view, cx| {
                                    if view.modal.is_some() {
                                        return false;
                                    }
                                    view.handle_center_ctrl_scroll(event, cx);
                                    true
                                });
                                if handled {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                }
                            }
                        });

                        let area_down = bounds;
                        let e_down = ed_down.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase != DispatchPhase::Capture {
                                return;
                            }
                            let should_stop = e_down.update(cx, |view, cx| {
                                if view.autoscroll.is_some() {
                                    view.stop_autoscroll(cx);
                                    return true;
                                }
                                if event.button == MouseButton::Middle
                                    && view.modal.is_none()
                                    && area_down.contains(&event.position)
                                {
                                    view.start_autoscroll(event.position, window, cx);
                                    return view.autoscroll.is_some();
                                }
                                false
                            });
                            if should_stop {
                                window.prevent_default();
                                cx.stop_propagation();
                            }
                        });

                        let e_move = ed_move.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase != DispatchPhase::Capture {
                                return;
                            }
                            e_move.update(cx, |view, cx| {
                                if let Some(state) = view.autoscroll.as_mut() {
                                    let prev_dy = (state.current_pos.y - state.anchor_pos.y).abs();
                                    state.current_pos = event.position;
                                    let next_dy = (state.current_pos.y - state.anchor_pos.y).abs();
                                    let dist_sq = {
                                        let dx =
                                            (state.current_pos.x - state.anchor_pos.x).as_f32();
                                        let dy =
                                            (state.current_pos.y - state.anchor_pos.y).as_f32();
                                        dx * dx + dy * dy
                                    };
                                    if state.middle_down && dist_sq > 36.0 {
                                        state.is_dragging = true;
                                    }
                                    if (prev_dy > px(12.0)) != (next_dy > px(12.0)) {
                                        cx.notify();
                                    }
                                }
                            });
                        });

                        let e_up = ed_up.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase != DispatchPhase::Capture
                                || event.button != MouseButton::Middle
                            {
                                return;
                            }
                            e_up.update(cx, |view, cx| {
                                let should_stop = view.autoscroll.as_ref().is_some_and(|s| {
                                    s.is_dragging
                                        || s.started_at.elapsed()
                                            > std::time::Duration::from_millis(250)
                                });
                                if should_stop {
                                    view.stop_autoscroll(cx);
                                } else if let Some(s) = view.autoscroll.as_mut() {
                                    s.middle_down = false;
                                }
                            });
                        });

                        let e_key = ed_key.clone();
                        window.on_key_event(move |event: &KeyDownEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && event.keystroke.key == "escape" {
                                let stopped = e_key.update(cx, |view, cx| {
                                    if view.autoscroll.is_some() {
                                        view.stop_autoscroll(cx);
                                        true
                                    } else {
                                        false
                                    }
                                });
                                if stopped {
                                    cx.stop_propagation();
                                }
                            }
                        });
                    },
                )
                .size_full(),
            )
            .children(anchor_ui)
            .into_any_element()
    }

    fn render_editor_body(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(diff) = &self.active_diff {
            return self.render_in_editor_diff_view(diff, cx);
        }
        let Some(idx) = self.active_tab else {
            return self.render_empty_editor(cx).into_any_element();
        };
        let Some(tab) = self.tabs.get(idx) else {
            return self.render_empty_editor(cx).into_any_element();
        };

        let disk_banner = if tab.disk_changed {
            let warn_bg = cx.theme().warning.opacity(0.16);
            let warn_border = cx.theme().warning;
            Some(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .bg(warn_bg)
                    .border_b_1()
                    .border_color(warn_border)
                    .child(
                        div()
                            .text_xs()
                            .child(crate::locales::tr("file_changed_on_disk")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("ed-disk-reload")
                                    .cursor_pointer()
                                    .primary()
                                    .xsmall()
                                    .label(crate::locales::tr("reload_from_disk"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.reload_tab_from_disk(idx, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-disk-keep")
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .label(crate::locales::tr("keep_local"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(t) = this.tabs.get_mut(idx) {
                                            t.disk_changed = false;
                                            t.last_disk_mtime = fs::metadata(&t.path)
                                                .and_then(|m| m.modified())
                                                .ok();
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
        } else {
            None
        };

        let primary_editor = div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .child({
                let state_for_menu = tab.state.clone();
                let is_dirty = tab.dirty;
                Editor::new(&tab.state)
                    .bordered(false)
                    .text_size(px(self.font_size))
                    .h(relative(1.0))
                    .context_menu(move |menu, _, cx| {
                        use gpui_kit::component::input::{
                            Copy as EdCopy, Cut as EdCut, Paste as EdPaste, Redo as EdRedo,
                            Search as EdSearch, SelectAll as EdSelectAll, Undo as EdUndo,
                        };
                        let caps = state_for_menu.read(cx).context_menu_capabilities();
                        let enabled = !caps.is_disabled();
                        let editable = enabled && !caps.is_readonly();
                        let copyable = caps.is_copyable();
                        menu.menu_with_disabled(
                            crate::locales::tr("undo_ctrlplus_z"),
                            !editable,
                            Box::new(EdUndo),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("redo_ctrlplus_y"),
                            !editable,
                            Box::new(EdRedo),
                        )
                        .separator()
                        .menu_with_disabled(
                            crate::locales::tr("cut_ctrlplus_x"),
                            !(editable && copyable),
                            Box::new(EdCut),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("copy_ctrlplus_c"),
                            !copyable,
                            Box::new(EdCopy),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("paste_ctrlplus_v"),
                            !editable,
                            Box::new(EdPaste),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("select_all_ctrlplus_a"),
                            !enabled,
                            Box::new(EdSelectAll),
                        )
                        .separator()
                        .menu_with_disabled(
                            crate::locales::tr("find_ctrlplus_f"),
                            !enabled,
                            Box::new(EdSearch),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("go_to_line_ctrlplus_g"),
                            !enabled,
                            Box::new(GoToEditorLine),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("format_altplus_shiftplus_f"),
                            !editable,
                            Box::new(FormatEditorFile),
                        )
                        .separator()
                        .menu_with_disabled(
                            crate::locales::tr("git_diff"),
                            !enabled,
                            Box::new(ShowGitDiff),
                        )
                        .separator()
                        .menu_with_disabled(
                            crate::locales::tr("zez_json_pretty"),
                            !copyable,
                            Box::new(ToolJsonPretty),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("zez_b64_decode"),
                            !copyable,
                            Box::new(ToolB64Decode),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("zez_b64_encode"),
                            !copyable,
                            Box::new(ToolB64Encode),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("zez_jwt_decode"),
                            !copyable,
                            Box::new(ToolJwtDecode),
                        )
                        .menu_with_disabled(
                            crate::locales::tr("zez_sha256"),
                            !copyable,
                            Box::new(ToolSha256),
                        )
                        .separator()
                        .menu_with_disabled(
                            crate::locales::tr("save_ctrlplus_s"),
                            !(editable && is_dirty),
                            Box::new(SaveEditorFile),
                        )
                    })
            });

        let preview_mode = tab.preview_mode;
        let is_binary_preview = tab.is_binary_preview();
        let supports_source_toggle = tab.preview_kind.is_some_and(|k| k.supports_source_toggle());

        let is_split_preview = supports_source_toggle
            && preview_mode == crate::editor_preview_ui::EditorPreviewMode::Split;
        let is_split_code = !is_binary_preview
            && !(supports_source_toggle
                && preview_mode == crate::editor_preview_ui::EditorPreviewMode::Preview)
            && !is_split_preview
            && self.split_tab.is_some();
        if !is_split_preview && !is_split_code {
            self.pane_bounds.left.set(None);
            self.pane_bounds.right.set(None);
        }

        let editor_area: AnyElement = if is_binary_preview
            || (supports_source_toggle
                && preview_mode == crate::editor_preview_ui::EditorPreviewMode::Preview)
        {
            self.render_preview_pane(idx, tab, cx)
        } else if is_split_preview {
            let border = cx.theme().border;
            let preview_pane = self.render_preview_pane(idx, tab, cx);
            let left_pane = div()
                .relative()
                .size_full()
                .min_h_0()
                .min_w_0()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(primary_editor)
                .child(self.render_pane_bounds_tracker(true));
            let right_pane = div()
                .relative()
                .flex()
                .flex_col()
                .size_full()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .border_l_1()
                .border_color(border)
                .child(preview_pane)
                .child(self.render_pane_bounds_tracker(false));

            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .child(
                    h_resizable("editor-preview-split")
                        .with_state(&self.code_split_state)
                        .child(
                            resizable_panel()
                                .size_range(px(220.)..px(2400.))
                                .child(left_pane),
                        )
                        .child(
                            resizable_panel()
                                .size_range(px(220.)..px(2400.))
                                .child(right_pane),
                        ),
                )
                .into_any_element()
        } else if let Some(split_tab) = self.split_tab.and_then(|si| self.tabs.get(si)) {
            let border = cx.theme().border;
            let muted = cx.theme().muted_foreground;
            let split_header = div()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .h(px(28.))
                .px_2p5()
                .border_b_1()
                .border_color(border)
                .bg(cx.theme().tab_bar)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(muted)
                        .truncate()
                        .child(split_tab.name.clone()),
                )
                .child(
                    Button::new("ed-split-close")
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .label("×")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.split_tab = None;
                            cx.notify();
                        })),
                );
            let left_pane = div()
                .relative()
                .size_full()
                .min_h_0()
                .min_w_0()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(primary_editor)
                .child(self.render_pane_bounds_tracker(true));
            let right_pane = div()
                .relative()
                .flex()
                .flex_col()
                .size_full()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .border_l_1()
                .border_color(border)
                .child(split_header)
                .child(
                    div().flex_1().min_h_0().min_w_0().overflow_hidden().child(
                        Editor::new(&split_tab.state)
                            .bordered(false)
                            .text_size(px(self.font_size))
                            .h(relative(1.0)),
                    ),
                )
                .child(self.render_pane_bounds_tracker(false));

            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .child(
                    h_resizable("editor-code-split")
                        .with_state(&self.code_split_state)
                        .child(
                            resizable_panel()
                                .size_range(px(220.)..px(2400.))
                                .child(left_pane),
                        )
                        .child(
                            resizable_panel()
                                .size_range(px(220.)..px(2400.))
                                .child(right_pane),
                        ),
                )
                .into_any_element()
        } else {
            primary_editor.into_any_element()
        };

        let tabs_bar = self.render_tabs_bar(cx);
        let breadcrumb_bar = self.render_breadcrumb_bar(idx, cx);

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(tabs_bar)
            .child(breadcrumb_bar)
            .children(disk_banner)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .child(editor_area)
                    .child(self.render_editor_pointer_overlay(cx)),
            )
            .into_any_element()
    }

    fn render_empty_editor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .bg(cx.theme().background)
            .child(app_icon(48.))
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(crate::locales::tr("no_open_file")),
            )
            .child(div().text_xs().text_color(muted).child(crate::locales::tr(
                "ctrlplus_s_save_ctrlplus_shiftplus_s_save_all",
            )))
            .child(
                Button::new("ed-empty-open-folder")
                    .cursor_pointer()
                    .primary()
                    .small()
                    .icon(IconName::FolderOpen)
                    .label(crate::locales::tr("open_folder"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.prompt_open_folder(window, cx);
                    })),
            )
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;

        let left_info = if let Some((is_err, msg)) = &self.status_msg {
            div()
                .text_xs()
                .text_color(if *is_err {
                    danger
                } else {
                    cx.theme().foreground
                })
                .truncate()
                .child(msg.clone())
        } else if let Some(tab) = self.active_tab.and_then(|i| self.tabs.get(i)) {
            div()
                .text_xs()
                .text_color(muted)
                .truncate()
                .child(tab.path.display().to_string())
        } else {
            div()
                .text_xs()
                .text_color(muted)
                .child(crate::locales::tr("ready"))
        };

        let right_controls: AnyElement =
            if let Some(tab) = self.active_tab.and_then(|i| self.tabs.get(i)) {
                if tab.is_binary_preview() {
                    let size_label = format_bytes(tab.size);
                    let detail = match tab.preview_kind {
                        Some(zez::EditorPreviewKind::Image) => tab
                            .image_meta
                            .as_ref()
                            .map(|m| {
                                format!("{}×{} • {} • {}", m.width, m.height, m.format, size_label)
                            })
                            .unwrap_or_else(|| {
                                format!("{} • {}", crate::locales::tr("preview_image"), size_label)
                            }),
                        Some(zez::EditorPreviewKind::Pdf) => tab
                            .pdf_state
                            .as_ref()
                            .map(|p| {
                                if p.page_count > 0 {
                                    format!(
                                        "{} {} / {} • {} • {}",
                                        crate::locales::tr("preview_page"),
                                        p.current_page + 1,
                                        p.page_count,
                                        p.version,
                                        size_label
                                    )
                                } else {
                                    format!("PDF • {}", size_label)
                                }
                            })
                            .unwrap_or_else(|| format!("PDF • {}", size_label)),
                        _ => size_label,
                    };
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            Button::new("ed-sb-term")
                                .cursor_pointer()
                                .when(self.terminal_open, |b| b.primary())
                                .when(!self.terminal_open, |b| b.ghost())
                                .xsmall()
                                .label(crate::locales::tr("terminal_2"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_terminal(window, cx);
                                })),
                        )
                        .child(div().px_1p5().text_xs().text_color(muted).child(detail))
                        .into_any_element()
                } else {
                    let pos = tab.state.read(cx).cursor_position();
                    let line = pos.line + 1;
                    let col = pos.character + 1;
                    let lang_label = detect_editor_language_label(tab.language);
                    let size_label = format_bytes(tab.size);
                    let eol_label = tab.line_ending.label();
                    let enc_label = tab.encoding.label();

                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("ed-sb-goto")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label(format!(
                                    "{}: {}, {}: {}",
                                    crate::locales::tr("ln"),
                                    line,
                                    crate::locales::tr("col"),
                                    col
                                ))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_go_to_line_modal(window, cx);
                                })),
                        )
                        .child(
                            Button::new("ed-sb-wrap")
                                .cursor_pointer()
                                .when(self.word_wrap, |b| b.primary())
                                .when(!self.word_wrap, |b| b.ghost())
                                .xsmall()
                                .label(crate::locales::tr("wrap"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_word_wrap(window, cx);
                                })),
                        )
                        .child(
                            Button::new("ed-sb-ln")
                                .cursor_pointer()
                                .when(self.show_line_numbers, |b| b.outline())
                                .when(!self.show_line_numbers, |b| b.ghost())
                                .xsmall()
                                .label("#")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_line_numbers(window, cx);
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_0p5()
                                .child(
                                    Button::new("ed-sb-zoom-out")
                                        .cursor_pointer()
                                        .ghost()
                                        .xsmall()
                                        .label("A-")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.adjust_font_size(-1.0, cx);
                                        })),
                                )
                                .child(
                                    Button::new("ed-sb-zoom-reset")
                                        .cursor_pointer()
                                        .ghost()
                                        .xsmall()
                                        .label(format!("{:.0}px", self.font_size))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.reset_font_size(cx);
                                        })),
                                )
                                .child(
                                    Button::new("ed-sb-zoom-in")
                                        .cursor_pointer()
                                        .ghost()
                                        .xsmall()
                                        .label("A+")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.adjust_font_size(1.0, cx);
                                        })),
                                ),
                        )
                        .child(
                            Button::new("ed-sb-eol")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label(eol_label)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_active_line_ending(window, cx);
                                })),
                        )
                        .child(
                            Button::new("ed-sb-enc")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label(enc_label)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_encoding_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("ed-sb-term")
                                .cursor_pointer()
                                .when(self.terminal_open, |b| b.primary())
                                .when(!self.terminal_open, |b| b.ghost())
                                .xsmall()
                                .label(crate::locales::tr("terminal_2"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_terminal(window, cx);
                                })),
                        )
                        .child(
                            div()
                                .px_1p5()
                                .text_xs()
                                .text_color(muted)
                                .child(format!("{} • {}", size_label, lang_label)),
                        )
                        .into_any_element()
                }
            } else {
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(crate::locales::tr("utf_8_tree_sitter_ready"))
                    .into_any_element()
            };

        let git_status_group = self.git_status.as_ref().map(|st| {
            let dirty_count = st.files.len();
            let is_dirty = dirty_count > 0 || !st.staged.is_empty() || !st.unstaged.is_empty();
            let branch_label = if is_dirty {
                format!("{}*", st.branch)
            } else {
                st.branch.clone()
            };
            let sync_counts = match (st.behind, st.ahead) {
                (0, 0) => String::new(),
                (b, 0) => format!("{}↓", b),
                (0, a) => format!("{}↑", a),
                (b, a) => format!("{}↓ {}↑", b, a),
            };
            let sync_tooltip = if self.git_busy {
                "Git işlemi devam ediyor...".to_string()
            } else if st.behind > 0 || st.ahead > 0 {
                format!("Değişiklikleri senkronize et ({})", sync_counts)
            } else {
                "Değişiklikleri senkronize et".to_string()
            };
            let branch_tooltip = if is_dirty {
                format!(
                    "Dal: {} ({} commitlenmemiş değişiklik) — dal/etiket seçmek için tıklayın",
                    st.branch, dirty_count
                )
            } else {
                format!("Dal: {} — dal/etiket seçmek için tıklayın", st.branch)
            };
            let fg = cx.theme().foreground;
            let badge_bg = cx.theme().muted;
            let primary = cx.theme().primary;
            let is_main_branch = matches!(st.branch.as_str(), "main" | "master");

            let branch_icon = Icon::new(IconName::GitBranch)
                .size(px(13.))
                .text_color(if is_main_branch { primary } else { muted });

            let sync_icon: AnyElement = if self.git_busy {
                gpui_kit::component::spinner::Spinner::new()
                    .xsmall()
                    .into_any_element()
            } else {
                Icon::new(IconName::RefreshCw)
                    .size(px(12.))
                    .text_color(muted)
                    .into_any_element()
            };

            div()
                .flex()
                .items_center()
                .gap_0p5()
                .child(
                    Button::new("ed-sb-git-branch")
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .tooltip(branch_tooltip)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .text_color(fg)
                                .font_weight(FontWeight::MEDIUM)
                                .child(branch_icon)
                                .child(branch_label)
                                .when(dirty_count > 0, |d| {
                                    d.child(
                                        div()
                                            .px_1()
                                            .rounded_sm()
                                            .bg(badge_bg)
                                            .text_size(px(10.))
                                            .text_color(fg)
                                            .child(dirty_count.to_string()),
                                    )
                                }),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_git_branch_picker_modal(false, window, cx);
                        })),
                )
                .child(
                    Button::new("ed-sb-git-sync")
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .disabled(self.git_busy)
                        .tooltip(sync_tooltip)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(sync_icon)
                                .when(!sync_counts.is_empty(), |d| {
                                    d.child(div().text_xs().text_color(fg).child(sync_counts))
                                }),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.run_git_remote_op("sync", window, cx);
                        })),
                )
        });

        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_1()
            .border_t_1()
            .border_color(border)
            .bg(cx.theme().status_bar)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .children(git_status_group)
                    .child(div().flex_1().min_w_0().child(left_info)),
            )
            .child(div().flex_none().child(right_controls))
    }

    fn render_modal_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let modal = self.modal.as_ref()?;
        let card_bg = cx.theme().popover;
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;

        let body: AnyElement = match modal {
            EditorModal::NewFile { parent_dir } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(crate::locales::tr("create_new_file")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .truncate()
                        .child(parent_dir.display().to_string()),
                )
                .child(Input::new(&self.modal_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-ok")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(crate::locales::tr("create"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::NewDir { parent_dir } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(crate::locales::tr("create_new_folder")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .truncate()
                        .child(parent_dir.display().to_string()),
                )
                .child(Input::new(&self.modal_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-ok")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(crate::locales::tr("create"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::Rename { current_name, .. } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(crate::locales::tr("rename")),
                )
                .child(div().text_xs().text_color(muted).child(format!(
                    "{}: {}",
                    crate::locales::tr("current"),
                    current_name
                )))
                .child(Input::new(&self.modal_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-ok")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(crate::locales::tr("save"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::GoToLine { max_lines } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(crate::locales::tr("go_to_line_ctrlplus_g_2")),
                )
                .child(div().text_xs().text_color(muted).child(format!(
                    "1 – {} {}",
                    max_lines,
                    crate::locales::tr("enter_a_line_number")
                )))
                .child(Input::new(&self.modal_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-ok")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(crate::locales::tr("go"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::QuickOpen => {
                let root_ref = self.root_dir.as_ref();
                let list_items: Vec<AnyElement> = if self.quick_open_results.is_empty() {
                    vec![div()
                        .p_3()
                        .text_xs()
                        .text_color(muted)
                        .child(crate::locales::tr("no_matching_files_found"))
                        .into_any_element()]
                } else {
                    self.quick_open_results
                        .iter()
                        .enumerate()
                        .map(|(i, entry)| {
                            let is_sel = i == self.quick_open_selected;
                            let path = entry.path.clone();
                            let name = entry.name.clone();
                            let rel = root_ref
                                .and_then(|r| entry.path.strip_prefix(r).ok())
                                .map(|p| p.to_string_lossy().replace('\\', "/"))
                                .unwrap_or_else(|| entry.path.display().to_string());
                            let icon_el: AnyElement =
                                if let Some(svg_path) = self.icon_theme.as_ref().and_then(|t| {
                                    t.resolve_icon(&name, false, false, self.dark_mode)
                                }) {
                                    img(svg_path.to_path_buf())
                                        .size(px(15.))
                                        .flex_none()
                                        .into_any_element()
                                } else {
                                    Icon::new(IconName::File)
                                        .size(px(14.))
                                        .flex_none()
                                        .text_color(muted)
                                        .into_any_element()
                                };
                            Button::new(SharedString::from(format!("ed-qo-item-{}", i)))
                                .cursor_pointer()
                                .ghost()
                                .w_full()
                                .h_auto()
                                .justify_start()
                                .accessibility_label(rel.clone())
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .w_full()
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .when(is_sel, |d| d.bg(cx.theme().list_active))
                                        .child(icon_el)
                                        .child(
                                            div()
                                                .flex()
                                                .items_baseline()
                                                .gap_2()
                                                .min_w_0()
                                                .flex_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .child(name),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .truncate()
                                                        .child(rel),
                                                ),
                                        ),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.modal = None;
                                    this.open_file_in_tab(path.clone(), window, cx);
                                }))
                                .into_any_element()
                        })
                        .collect()
                };

                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                        match ev.keystroke.key.as_str() {
                            "down" => {
                                if !this.quick_open_results.is_empty() {
                                    this.quick_open_selected = (this.quick_open_selected + 1)
                                        % this.quick_open_results.len();
                                    cx.notify();
                                }
                            }
                            "up" => {
                                if !this.quick_open_results.is_empty() {
                                    this.quick_open_selected = this
                                        .quick_open_selected
                                        .checked_sub(1)
                                        .unwrap_or(this.quick_open_results.len() - 1);
                                    cx.notify();
                                }
                            }
                            _ => {}
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .child(crate::locales::tr("quick_open_ctrlplus_p")),
                            )
                            .child(
                                Button::new("ed-qo-close")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(Input::new(&self.modal_input).small())
                    .child(
                        div()
                            .max_h(px(320.))
                            .overflow_y_scrollbar()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .children(list_items),
                    )
                    .into_any_element()
            }
            EditorModal::TriggerWorkflow { workflow } => {
                let wf_run = workflow.clone();
                let input_rows: Vec<AnyElement> = self
                    .gh_dispatch_inputs
                    .iter()
                    .map(|(meta, state)| {
                        let label_text = if meta.required {
                            format!("{} *", meta.name)
                        } else {
                            meta.name.clone()
                        };
                        let hint = if !meta.options.is_empty() {
                            format!("{} ({})", meta.description, meta.options.join(" | "))
                        } else {
                            meta.description.clone()
                        };
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(label_text),
                            )
                            .when(!hint.trim().is_empty(), |d| {
                                d.child(div().text_size(px(11.)).text_color(muted).child(hint))
                            })
                            .child(Input::new(state).small())
                            .into_any_element()
                    })
                    .collect();

                div()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .child(
                                        Icon::new(IconName::Workflow)
                                            .size(px(16.))
                                            .text_color(cx.theme().primary),
                                    )
                                    .child(format!(
                                        "{}: {}",
                                        crate::locales::tr("gh_trigger_title"),
                                        workflow.name
                                    )),
                            )
                            .child(
                                Button::new("ed-gh-disp-close")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("×")
                                    .accessibility_label(crate::locales::tr("close"))
                                    .tooltip(crate::locales::tr("close"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(workflow.file_name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(crate::locales::tr("gh_branch_label")),
                            )
                            .child(Input::new(&self.gh_dispatch_branch_input).small()),
                    )
                    .when(!input_rows.is_empty(), |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .pt_1()
                                .border_t_1()
                                .border_color(border)
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(muted)
                                        .child(crate::locales::tr("gh_inputs_label")),
                                )
                                .children(input_rows),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                Button::new("ed-gh-disp-cancel")
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label(crate::locales::tr("cancel"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ed-gh-disp-run")
                                    .cursor_pointer()
                                    .primary()
                                    .small()
                                    .disabled(self.gh_busy)
                                    .icon(IconName::Play)
                                    .label(crate::locales::tr("run"))
                                    .tooltip(crate::locales::tr("gh_tip_run_workflow"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = None;
                                        this.run_workflow_dispatch(wf_run.clone(), cx);
                                    })),
                            ),
                    )
                    .into_any_element()
            }
            EditorModal::ConfirmGitDiscard {
                path,
                rel_path,
                is_untracked,
            } => {
                let p_confirm = path.clone();
                let untracked = *is_untracked;
                let detail = if untracked {
                    crate::locales::tr("discard_confirm_untracked")
                } else {
                    crate::locales::tr("discard_confirm_tracked")
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child(crate::locales::tr("discard_changes")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("'{}' {}", rel_path, detail)),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("ed-modal-cancel")
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label(crate::locales::tr("cancel"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ed-modal-git-discard")
                                    .cursor_pointer()
                                    .danger()
                                    .small()
                                    .label(crate::locales::tr("git_discard"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.modal = None;
                                        this.confirm_git_discard(
                                            p_confirm.clone(),
                                            untracked,
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    )
                    .into_any_element()
            }
            EditorModal::ActionsLog { run_id, title, url } => {
                self.render_actions_log_modal(*run_id, title, url, cx)
            }
            EditorModal::ActionsSettingEdit {
                kind,
                editing_existing,
            } => self.render_actions_setting_edit_modal(*kind, *editing_existing, cx),
            EditorModal::ConfirmActionsSettingDelete { kind, name } => {
                self.render_actions_setting_delete_modal(*kind, name, cx)
            }
            EditorModal::ToolResult { title } => div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .w_full()
                        .min_w_0()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .truncate()
                                .child(title.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("ed-tool-copy")
                                        .cursor_pointer()
                                        .outline()
                                        .xsmall()
                                        .label(crate::locales::tr("copy"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let t =
                                                this.tool_result_state.read(cx).value().to_string();
                                            cx.write_to_clipboard(ClipboardItem::new_string(t));
                                            this.status_msg = Some((
                                                false,
                                                crate::locales::tr("copied_to_clipboard").into(),
                                            ));
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("ed-tool-close")
                                        .cursor_pointer()
                                        .ghost()
                                        .xsmall()
                                        .label("×")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.modal = None;
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .child(
                    div().h(px(320.)).w_full().overflow_hidden().child(
                        Textarea::new(&self.tool_result_state)
                            .readonly(true)
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_xs()
                            .h(relative(1.0)),
                    ),
                )
                .into_any_element(),
            EditorModal::AskProject => {
                let root_dir = self.root_dir.clone();
                let hit_els: Vec<AnyElement> = if self.rag_busy {
                    vec![div()
                        .p_3()
                        .text_xs()
                        .text_color(muted)
                        .child(crate::locales::tr("running"))
                        .into_any_element()]
                } else if self.rag_hits.is_empty() {
                    vec![div()
                        .p_3()
                        .text_xs()
                        .text_color(muted)
                        .child(crate::locales::tr("no_rag_matches"))
                        .into_any_element()]
                } else {
                    self.rag_hits
                        .iter()
                        .enumerate()
                        .map(|(i, hit)| {
                            let src = hit.source.clone();
                            let score = hit.score;
                            let preview: String = {
                                let t = hit.text.replace('\n', " ");
                                if t.chars().count() > 160 {
                                    format!("{}…", t.chars().take(159).collect::<String>())
                                } else {
                                    t
                                }
                            };
                            let target_opt = root_dir.as_ref().map(|r| r.join(&src));
                            Button::new(SharedString::from(format!("ed-rag-hit-{}", i)))
                                .cursor_pointer()
                                .ghost()
                                .w_full()
                                .h_auto()
                                .justify_start()
                                .accessibility_label(src.clone())
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .w_full()
                                        .px_2()
                                        .py_1()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(cx.theme().primary)
                                                        .truncate()
                                                        .child(src),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(format!("{:.2}", score)),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(muted)
                                                .truncate()
                                                .child(preview),
                                        ),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(p) = target_opt.clone() {
                                        if p.is_file() {
                                            this.modal = None;
                                            this.open_file_in_tab(p, window, cx);
                                        }
                                    }
                                }))
                                .into_any_element()
                        })
                        .collect()
                };

                div()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(Icon::new(IconName::Bot).size(px(16.)))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .child(crate::locales::tr("ask_project")),
                                    ),
                            )
                            .child(
                                Button::new("ed-rag-close")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.rag_query_input).small()),
                            )
                            .child(
                                Button::new("ed-rag-search")
                                    .cursor_pointer()
                                    .primary()
                                    .small()
                                    .label(crate::locales::tr("search_action"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_project_rag(false, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-rag-reindex")
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label(crate::locales::tr("reindex_project"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_project_rag(true, window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .max_h(px(340.))
                            .overflow_y_scrollbar()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .border_t_1()
                            .border_color(border)
                            .pt_1p5()
                            .children(hit_els),
                    )
                    .into_any_element()
            }
            EditorModal::EncodingAndEol => {
                let (cur_enc, cur_eol) = self
                    .active_tab
                    .and_then(|i| self.tabs.get(i))
                    .map(|t| (t.encoding, t.line_ending))
                    .unwrap_or((EditorEncoding::Utf8, LineEnding::Lf));

                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child(crate::locales::tr("encoding_and_line_endings")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child(crate::locales::tr("character_encoding")),
                            )
                            .child(div().flex().flex_wrap().gap_1p5().children(
                                EditorEncoding::ALL.iter().enumerate().map(|(i, &enc)| {
                                    let active = enc == cur_enc;
                                    Button::new(SharedString::from(format!("ed-enc-opt-{}", i)))
                                        .cursor_pointer()
                                        .when(active, |b| b.primary())
                                        .when(!active, |b| b.outline())
                                        .small()
                                        .label(enc.label())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_active_encoding(enc, cx);
                                        }))
                                }),
                            )),
                    )
                    .child(Separator::horizontal())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child(crate::locales::tr("line_ending_eol")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_1p5()
                                    .child(
                                        Button::new("ed-eol-lf")
                                            .cursor_pointer()
                                            .when(cur_eol == LineEnding::Lf, |b| b.primary())
                                            .when(cur_eol != LineEnding::Lf, |b| b.outline())
                                            .small()
                                            .label("LF (Unix / macOS)")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.set_active_line_ending(
                                                    LineEnding::Lf,
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("ed-eol-crlf")
                                            .cursor_pointer()
                                            .when(cur_eol == LineEnding::Crlf, |b| b.primary())
                                            .when(cur_eol != LineEnding::Crlf, |b| b.outline())
                                            .small()
                                            .label("CRLF (Windows)")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.set_active_line_ending(
                                                    LineEnding::Crlf,
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    )
                    .child(div().text_xs().text_color(muted).child(crate::locales::tr(
                        "changes_are_written_to_disk_when_you_save",
                    )))
                    .child(
                        div().flex().justify_end().child(
                            Button::new("ed-modal-close")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("close"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        ),
                    )
                    .into_any_element()
            }
            EditorModal::LaunchConfigs => self.render_launch_modal_body(cx),
            EditorModal::Preferences => self.render_preferences_modal(cx),
            EditorModal::GitBranchPicker => self.render_git_branch_picker_modal(cx),
            EditorModal::GitCreateBranch { start_point } => {
                self.render_git_create_branch_modal(start_point.clone(), cx)
            }
            EditorModal::GitCheckoutDetached => self.render_git_checkout_detached_modal(cx),
            EditorModal::ConfirmDelete { name, is_dir, .. } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(if *is_dir {
                            crate::locales::tr("delete_folder")
                        } else {
                            crate::locales::tr("delete_file")
                        }),
                )
                .child(div().text_xs().text_color(muted).child(format!(
                    "'{}' {}",
                    name,
                    crate::locales::tr("will_be_permanently_deleted_this_action_cannot")
                )))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-delete")
                                .cursor_pointer()
                                .danger()
                                .small()
                                .label(crate::locales::tr("delete"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::ConfirmCloseDirty { tab_index, name } => {
                let tab_idx = *tab_index;
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child(crate::locales::tr("unsaved_changes")),
                    )
                    .child(div().text_xs().text_color(muted).child(format!(
                        "'{}' {}",
                        name,
                        crate::locales::tr("has_unsaved_changes")
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("ed-modal-cancel")
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label(crate::locales::tr("cancel"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ed-modal-discard")
                                    .cursor_pointer()
                                    .danger()
                                    .small()
                                    .label(crate::locales::tr("discard"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = None;
                                        this.force_close_tab(tab_idx, cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-modal-save-close")
                                    .cursor_pointer()
                                    .primary()
                                    .small()
                                    .label(crate::locales::tr("save_and_close"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.modal = None;
                                        this.save_tab_and_close(tab_idx, window, cx);
                                    })),
                            ),
                    )
                    .into_any_element()
            }
        };

        let is_actions_log = matches!(modal, EditorModal::ActionsLog { .. });
        let is_preferences = matches!(modal, EditorModal::Preferences);
        let modal_width = match modal {
            EditorModal::ActionsLog { .. } => px(1080.),
            EditorModal::Preferences => px(860.),
            EditorModal::TriggerWorkflow { .. } => px(520.),
            EditorModal::ActionsSettingEdit { .. } => px(460.),
            EditorModal::ConfirmActionsSettingDelete { .. } => px(420.),
            EditorModal::AskProject => px(680.),
            EditorModal::ToolResult { .. } => px(680.),
            EditorModal::QuickOpen => px(540.),
            EditorModal::GitBranchPicker => px(560.),
            EditorModal::GitCreateBranch { .. } | EditorModal::GitCheckoutDetached => px(420.),
            _ => px(400.),
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(hsla(0.0, 0.0, 0.0, 0.50))
                .child(
                    div()
                        .w(modal_width)
                        .max_w(relative(0.94))
                        .when(is_actions_log, |d| d.h(px(640.)).max_h(relative(0.86)))
                        .when(is_preferences, |d| d.h(px(620.)).max_h(relative(0.88)))
                        .overflow_hidden()
                        .p_4()
                        .rounded_lg()
                        .border_1()
                        .border_color(border)
                        .bg(card_bg)
                        .child(body),
                )
                .into_any_element(),
        )
    }
}

impl Render for CodeEditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        let modal_overlay = self.render_modal_overlay(cx);

        let sidebar_content: AnyElement = match self.sidebar_mode {
            crate::editor_git_ui::EditorSidebarMode::Explorer => {
                self.render_tree_sidebar(cx).into_any_element()
            }
            crate::editor_git_ui::EditorSidebarMode::Search => {
                self.render_search_sidebar(cx).into_any_element()
            }
            crate::editor_git_ui::EditorSidebarMode::SourceControl => {
                self.render_source_control_sidebar(cx).into_any_element()
            }
            crate::editor_git_ui::EditorSidebarMode::GitHubActions => {
                self.render_github_actions_sidebar(cx).into_any_element()
            }
        };
        let tree_panel = resizable_panel()
            .size(px(self.tree_width))
            .size_range(px(190.)..px(520.))
            .fixed()
            .child(sidebar_content);

        let editor_body = self.render_editor_body(cx);
        let ed_term_resize = cx.entity().clone();
        let editor_panel = resizable_panel()
            .size(px(900.))
            .size_range(px(320.)..px(3000.))
            .child(if self.terminal_open {
                let code_pane = resizable_panel()
                    .size(px(520.))
                    .size_range(px(140.)..px(2400.))
                    .child(editor_body);
                let term_pane = resizable_panel()
                    .size(px(self.terminal_height))
                    .size_range(px(120.)..px(1200.))
                    .fixed()
                    .child(self.render_terminal_panel(cx));
                div()
                    .size_full()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        v_resizable("editor-term-split")
                            .with_state(&self.term_split_state)
                            .on_resize(move |state, _, cx| {
                                if let Some(h) = state.read(cx).sizes().get(1).map(|p| p.as_f32()) {
                                    let clamped = h.clamp(120.0, 1200.0);
                                    ed_term_resize.update(cx, |ed, cx| {
                                        if (ed.terminal_height - clamped).abs() > 0.5 {
                                            ed.terminal_height = clamped;
                                            ed.emit_config_changed(cx);
                                        }
                                    });
                                }
                            })
                            .child(code_pane)
                            .child(term_pane),
                    )
                    .into_any_element()
            } else {
                editor_body
            });
        let ed_tree_resize = cx.entity().clone();
        let ed_key_capture = cx.entity().clone();
        let key_capture_layer = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let ed = ed_key_capture.clone();
                window.on_key_event(move |event: &KeyDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let handled = ed.update(cx, |view, cx| {
                        view.try_handle_global_keystroke(event, window, cx)
                    });
                    if handled {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                });
            },
        )
        .absolute()
        .inset_0();

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &SaveEditorFile, window, cx| {
                this.save_active_tab(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveAllEditorFiles, window, cx| {
                this.save_all_tabs(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseEditorTab, _, cx| {
                if let Some(idx) = this.active_tab {
                    this.request_close_tab(idx, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &NextEditorTab, _, cx| {
                this.cycle_active_tab(1, cx);
            }))
            .on_action(cx.listener(|this, _: &PrevEditorTab, _, cx| {
                this.cycle_active_tab(-1, cx);
            }))
            .on_action(cx.listener(|this, _: &QuickOpenEditor, window, cx| {
                this.open_quick_open_modal(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GlobalSearchEditor, window, cx| {
                this.open_global_search_panel(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GotoDefinition, window, cx| {
                this.run_lsp_for_active(zez::LspQueryKind::Definition, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowGitDiff, window, cx| {
                if let Some(p) = this
                    .active_tab
                    .and_then(|i| this.tabs.get(i))
                    .map(|t| t.path.clone())
                {
                    this.open_git_diff_modal(p, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToolJsonPretty, window, cx| {
                let sel = this
                    .active_tab
                    .and_then(|i| this.tabs.get(i))
                    .map(|t| t.state.read(cx).selected_value().to_string())
                    .unwrap_or_default();
                this.run_selection_tool("json", &sel, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToolB64Decode, window, cx| {
                let sel = this
                    .active_tab
                    .and_then(|i| this.tabs.get(i))
                    .map(|t| t.state.read(cx).selected_value().to_string())
                    .unwrap_or_default();
                this.run_selection_tool("b64_dec", &sel, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToolB64Encode, window, cx| {
                let sel = this
                    .active_tab
                    .and_then(|i| this.tabs.get(i))
                    .map(|t| t.state.read(cx).selected_value().to_string())
                    .unwrap_or_default();
                this.run_selection_tool("b64_enc", &sel, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToolJwtDecode, window, cx| {
                let sel = this
                    .active_tab
                    .and_then(|i| this.tabs.get(i))
                    .map(|t| t.state.read(cx).selected_value().to_string())
                    .unwrap_or_default();
                this.run_selection_tool("jwt", &sel, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToolSha256, window, cx| {
                let sel = this
                    .active_tab
                    .and_then(|i| this.tabs.get(i))
                    .map(|t| t.state.read(cx).selected_value().to_string())
                    .unwrap_or_default();
                this.run_selection_tool("sha256", &sel, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FormatEditorFile, window, cx| {
                this.format_active_tab(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoToEditorLine, window, cx| {
                this.open_go_to_line_modal(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomInEditor, _, cx| {
                this.adjust_font_size(1.0, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomOutEditor, _, cx| {
                this.adjust_font_size(-1.0, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomResetEditor, _, cx| {
                this.reset_font_size(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleEditorTerminal, window, cx| {
                this.toggle_terminal(window, cx);
            }))
            .on_action(cx.listener(|this, _: &RunLaunchConfig, window, cx| {
                let action = this.selected_launch_action;
                this.run_launch_config(None, action, window, cx);
            }))
            .on_action(cx.listener(|this, _: &BuildLaunchConfig, window, cx| {
                this.run_launch_config(None, zez::LaunchAction::Build, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ClosePalette, _, cx| {
                if this.autoscroll.is_some() {
                    this.stop_autoscroll(cx);
                } else if this.modal.is_some() {
                    this.modal = None;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let Some(first) = paths.paths().first() {
                    if first.is_dir() {
                        this.set_root_dir(first.clone(), true, window, cx);
                        cx.notify();
                    } else if first.is_file() {
                        this.open_file_in_tab(first.clone(), window, cx);
                    }
                }
            }))
            .child(self.render_top_bar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(self.render_activity_bar(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .overflow_hidden()
                            .child(
                                h_resizable("editor-split")
                                    .with_state(&self.tree_split_state)
                                    .on_resize(move |state, _, cx| {
                                        if let Some(w) =
                                            state.read(cx).sizes().first().map(|p| p.as_f32())
                                        {
                                            let clamped = w.clamp(190.0, 520.0);
                                            ed_tree_resize.update(cx, |ed, cx| {
                                                if (ed.tree_width - clamped).abs() > 0.5 {
                                                    ed.tree_width = clamped;
                                                    ed.emit_config_changed(cx);
                                                }
                                            });
                                        }
                                    })
                                    .child(tree_panel)
                                    .child(editor_panel),
                            ),
                    ),
            )
            .child(self.render_status_bar(cx))
            .child(key_capture_layer)
            .children(modal_overlay)
    }
}
