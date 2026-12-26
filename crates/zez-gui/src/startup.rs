//! İlk açılış yükleme ekranı (startup loader), seçim splash ekranı (launcher)
//! ve iki bağımsız mod (`Araç Kutusu` / `Kod Editörü`) arasındaki kök kabuk (`AppShell`).

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::{progress::Progress, spinner::Spinner};
use zez::{discover_plugins, load_gui_config, GuiConfig, LoadedPlugin};

use crate::app::{ToolkitConfigSnapshot, ToolkitShellEvent};
use crate::editor_view::{CodeEditorView, EditorConfigSnapshot, EditorShellEvent};
use crate::prelude::*;

/// Kayıtlı pencere sınırlarını GPUI `WindowBounds` tipine dönüştürür.
pub(crate) fn gpui_bounds_from_saved(sb: &SavedWindowBounds) -> Option<WindowBounds> {
    if !sb.width.is_finite()
        || !sb.height.is_finite()
        || !sb.x.is_finite()
        || !sb.y.is_finite()
        || sb.width < 480.0
        || sb.height < 520.0
    {
        return None;
    }
    let bounds = Bounds {
        origin: point(px(sb.x), px(sb.y)),
        size: size(px(sb.width), px(sb.height)),
    };
    Some(match sb.mode.as_str() {
        "maximized" => WindowBounds::Maximized(bounds),
        "fullscreen" => WindowBounds::Fullscreen(bounds),
        _ => WindowBounds::Windowed(bounds),
    })
}

fn saved_bounds_from_gpui(wb: WindowBounds) -> Option<SavedWindowBounds> {
    let (mode, bounds) = match wb {
        WindowBounds::Windowed(b) => ("windowed", b),
        WindowBounds::Maximized(b) => ("maximized", b),
        WindowBounds::Fullscreen(b) => ("fullscreen", b),
    };
    let x = bounds.origin.x.as_f32();
    let y = bounds.origin.y.as_f32();
    let width = bounds.size.width.as_f32();
    let height = bounds.size.height.as_f32();
    if !x.is_finite() || !y.is_finite() || !width.is_finite() || !height.is_finite() {
        return None;
    }
    if width < 480.0 || height < 520.0 {
        return None;
    }
    Some(SavedWindowBounds {
        mode: mode.to_string(),
        x,
        y,
        width,
        height,
    })
}

/// Arka planda toplanıp modlara aktarılan başlangıç verileri.
pub(crate) struct StartupData {
    pub(crate) runtime: Arc<tokio::runtime::Runtime>,
    pub(crate) saved: GuiConfig,
    pub(crate) plugins: Vec<LoadedPlugin>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellMode {
    Loading,
    Launcher,
    Toolkit,
    Editor,
}

/// Uygulama kök görünümü: `Loading → Launcher → (Toolkit | Editor)`.
pub(crate) struct AppShell {
    mode: ShellMode,
    startup_data: Option<StartupData>,
    runtime: Option<Arc<tokio::runtime::Runtime>>,
    /// Tek doğruluk kaynağı: hem Araç Kutusu hem Kod Editörü hem pencere ayarları burada birleşir.
    saved_config: GuiConfig,
    dark_mode: bool,
    lang: Lang,
    toolkit: Option<Entity<MedCliApp>>,
    editor: Option<Entity<CodeEditorView>>,
    bounds_save_gen: u64,
    config_save_gen: u64,
    config_save_tx: Option<std::sync::mpsc::Sender<GuiConfig>>,
    _bounds_sub: Option<Subscription>,
    stage_label: SharedString,
    progress: f32,
    initial_editor_dir: Option<PathBuf>,
    initial_toolkit_path: Option<PathBuf>,
}

impl Drop for AppShell {
    fn drop(&mut self) {
        if let Some(tx) = &self.config_save_tx {
            let _ = tx.send(self.saved_config.clone());
        }
        zez::shutdown_all_lsp_sessions();
    }
}

impl AppShell {
    pub(crate) fn new_with_launch(
        initial_editor_dir: Option<PathBuf>,
        initial_toolkit_path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut shell = Self {
            mode: ShellMode::Loading,
            startup_data: None,
            runtime: None,
            saved_config: GuiConfig::default(),
            dark_mode: true,
            lang: Lang::Tr,
            toolkit: None,
            editor: None,
            bounds_save_gen: 0,
            config_save_gen: 0,
            config_save_tx: None,
            _bounds_sub: None,
            stage_label: "Sistem hazırlanıyor...".into(),
            progress: 15.,
            initial_editor_dir,
            initial_toolkit_path,
        };
        let handle = window.window_handle();

        let bounds_sub = cx.observe_window_bounds(window, |this, window, cx| {
            if this.mode == ShellMode::Loading {
                return;
            }
            let Some(next) = saved_bounds_from_gpui(window.window_bounds()) else {
                return;
            };
            if this.saved_config.window_bounds.as_ref() == Some(&next) {
                return;
            }
            this.saved_config.window_bounds = Some(next);
            this.bounds_save_gen = this.bounds_save_gen.wrapping_add(1);
            let gen = this.bounds_save_gen;
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.bounds_save_gen == gen {
                        this.schedule_persist_shell_config(cx);
                    }
                });
            })
            .detach();
        });
        shell._bounds_sub = Some(bounds_sub);

        cx.spawn_in(window, async move |this, cx| {
            let _ = this.update_in(cx, |this, _, cx| {
                this.stage_label = "Yapılandırma ve eklentiler yükleniyor...".into();
                this.progress = 45.;
                cx.notify();
            });

            let startup_data = cx
                .background_executor()
                .spawn(async move {
                    let runtime = Arc::new(
                        tokio::runtime::Builder::new_multi_thread()
                            .enable_all()
                            .build()
                            .expect("Tokio çalışma zamanı başlatılamadı"),
                    );
                    let saved = load_gui_config();
                    let plugins = discover_plugins();
                    StartupData {
                        runtime,
                        saved,
                        plugins,
                    }
                })
                .await;

            let _ = this.update_in(cx, |this, _, cx| {
                this.stage_label = "Arayüz hazırlanıyor...".into();
                this.progress = 85.;
                cx.notify();
            });

            let _ = this.update_in(cx, |this, window, cx| {
                let dark_mode = if !startup_data.saved.language.is_empty() {
                    let mode = if startup_data.saved.dark_mode {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                    Theme::change(mode, Some(window), cx);
                    startup_data.saved.dark_mode
                } else {
                    crate::theme::sync_initial_theme(window, cx)
                };
                let lang = Lang::from_code(&startup_data.saved.language);
                crate::locales::set_active_lang(lang);
                crate::tray::set_tray_language(lang);

                this.dark_mode = dark_mode;
                this.lang = lang;
                this.saved_config = startup_data.saved.clone();
                this.saved_config.dark_mode = dark_mode;
                this.saved_config.language = lang.code().to_string();
                this.runtime = Some(startup_data.runtime.clone());
                this.startup_data = Some(startup_data);
                this.progress = 100.;
                if let Some(target) = this.initial_editor_dir.take() {
                    if target.is_file() {
                        let parent = target.parent().map(std::path::Path::to_path_buf);
                        this.open_editor(parent, window, cx);
                        if let Some(editor) = &this.editor {
                            editor.update(cx, |ed, cx| {
                                ed.open_file_in_tab(target, window, cx);
                            });
                        }
                    } else {
                        this.open_editor(Some(target), window, cx);
                    }
                } else if let Some(tk_path) = this.initial_toolkit_path.take() {
                    this.open_toolkit(window, cx);
                    if let Some(tk) = &this.toolkit {
                        tk.update(cx, |app, cx| {
                            app.initial_path = Some(tk_path);
                            app.rebuild_plugin_param_inputs(window, cx);
                            cx.notify();
                        });
                    }
                } else {
                    this.mode = ShellMode::Launcher;
                }

                let shell_entity = cx.entity().clone();
                let tray_handle = crate::tray::init_tray_and_hotkey(handle, shell_entity, lang, cx);
                std::mem::forget(tray_handle);
                cx.notify();
            });
        })
        .detach();

        shell
    }

    pub(crate) fn open_toolkit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.toolkit.is_none() {
            if let Some(mut data) = self.startup_data.take() {
                data.saved = self.saved_config.clone();
                let app = cx.new(|cx| MedCliApp::from_startup_data(data, window, cx));
                cx.subscribe(&app, |this, _, event: &ToolkitShellEvent, cx| match event {
                    ToolkitShellEvent::ConfigChanged(snapshot) => {
                        this.apply_toolkit_snapshot(snapshot);
                        this.schedule_persist_shell_config(cx);
                    }
                })
                .detach();
                self.toolkit = Some(app);
            }
        } else if let Some(app) = &self.toolkit {
            let dark_mode = self.dark_mode;
            let lang = self.lang;
            app.update(cx, |a, cx| {
                a.dark_mode = dark_mode;
                a.lang = lang;
                cx.notify();
            });
        }
        self.mode = ShellMode::Toolkit;
        cx.notify();
    }

    pub(crate) fn open_editor(
        &mut self,
        initial_dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor.is_none() {
            let dark_mode = self.dark_mode;
            let lang = self.lang;
            let cfg_snapshot = self.saved_config.clone();
            let resolved_dir = initial_dir.or_else(|| {
                cfg_snapshot
                    .last_editor_dir
                    .as_ref()
                    .map(PathBuf::from)
                    .filter(|p| p.is_dir())
            });
            let editor = cx.new(|cx| {
                CodeEditorView::new(dark_mode, lang, &cfg_snapshot, resolved_dir, window, cx)
            });
            cx.subscribe_in(
                &editor,
                window,
                |this, _, event: &EditorShellEvent, _window, cx| match event {
                    EditorShellEvent::ConfigChanged(snapshot) => {
                        this.apply_editor_snapshot(snapshot);
                        this.schedule_persist_shell_config(cx);
                    }
                },
            )
            .detach();
            self.editor = Some(editor);
        } else if let Some(editor) = &self.editor {
            let dark_mode = self.dark_mode;
            let lang = self.lang;
            // `AppShell` zaten güncellenirken `EditorShellEvent::ConfigChanged` emit edilirse
            // GPUI re-entrant borrow (`0xc000041d`) panic'i oluşur; persist=false geçip
            // yapılandırmayı burada doğrudan kaydediyoruz.
            let updated_snapshot = editor.update(cx, |ed, cx| {
                ed.sync_prefs(dark_mode, lang, window, cx);
                if let Some(dir) = initial_dir {
                    ed.set_root_dir(dir, false, window, cx);
                    return Some(ed.config_snapshot());
                }
                None
            });
            if let Some(snapshot) = updated_snapshot {
                self.apply_editor_snapshot(&snapshot);
                self.schedule_persist_shell_config(cx);
            }
        }
        self.mode = ShellMode::Editor;
        cx.notify();
    }

    /// Önce klasör seçme penceresini açar; kullanıcı bir dizin seçtiğinde kod editörünü o dizinle açar.
    fn prompt_and_open_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = crate::locales::tr("select_a_folder_for_code_editor");
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(prompt.into()),
        });

        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(dir) = paths.into_iter().next() {
                    let _ = this.update_in(cx, |shell, window, cx| {
                        shell.open_editor(Some(dir), window, cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn open_toolkit_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_toolkit(window, cx);
        if let Some(app) = &self.toolkit {
            app.update(cx, |this, cx| {
                this.palette_open = true;
                this.palette_query
                    .update(cx, |s, cx| s.set_value("", window, cx));
                cx.notify();
            });
        }
    }

    fn sync_from_toolkit(&mut self, cx: &App) {
        if let Some(app) = &self.toolkit {
            let a = app.read(cx);
            self.dark_mode = a.dark_mode;
            self.lang = a.lang;
            self.saved_config.dark_mode = self.dark_mode;
            self.saved_config.language = self.lang.code().to_string();
        }
    }

    fn apply_toolkit_snapshot(&mut self, snap: &ToolkitConfigSnapshot) {
        self.dark_mode = snap.dark_mode;
        self.lang = snap.lang;
        self.saved_config.dark_mode = snap.dark_mode;
        self.saved_config.language = snap.lang.code().to_string();
        self.saved_config.favorites = snap.favorites.clone();
        self.saved_config.history = snap.history.clone();
        self.saved_config.vector = snap.vector.clone();
        self.saved_config.presets = snap.presets.clone();
        self.saved_config.open_tabs = snap.open_tabs.clone();
        self.saved_config.toolkit_active_page = Some(snap.active_page.clone());
        self.saved_config.toolkit_collapsed_groups = Some(snap.collapsed_groups.clone());
        self.saved_config.toolkit_sidebar_collapsed = snap.sidebar_collapsed;
        self.saved_config.toolkit_split_layout = snap.split_layout;
        self.saved_config.toolkit_main_split_width = snap.main_split_width;
    }

    fn apply_editor_snapshot(&mut self, snap: &EditorConfigSnapshot) {
        self.dark_mode = snap.dark_mode;
        self.lang = snap.lang;
        self.saved_config.dark_mode = snap.dark_mode;
        self.saved_config.language = snap.lang.code().to_string();
        self.saved_config.recent_editor_dirs = snap.recent_editor_dirs.clone();
        self.saved_config.last_editor_dir = snap.last_editor_dir.clone();
        self.saved_config.last_editor_files = snap.last_editor_files.clone();
        self.saved_config.last_editor_active_file = snap.last_editor_active_file.clone();
        self.saved_config.editor_font_size = Some(snap.editor_font_size);
        self.saved_config.editor_word_wrap = Some(snap.word_wrap);
        self.saved_config.editor_show_line_numbers = Some(snap.show_line_numbers);
        self.saved_config.editor_show_hidden = Some(snap.show_hidden);
        self.saved_config.editor_ignore_noisy_dirs = Some(snap.ignore_noisy_dirs);
        self.saved_config.editor_tree_width = Some(snap.tree_width);
        self.saved_config.editor_terminal_open = Some(snap.terminal_open);
        self.saved_config.editor_terminal_height = Some(snap.terminal_height);
        self.saved_config.editor_terminal_shell = snap.terminal_shell.clone();
        self.saved_config.editor_launch_action = Some(snap.launch_action.clone());
        self.saved_config.editor_format_on_save = Some(snap.format_on_save);
        self.saved_config.editor_auto_save = Some(snap.auto_save);
        self.saved_config.editor_workspaces = snap.workspaces.clone();
    }

    fn ensure_config_writer(&mut self) -> &std::sync::mpsc::Sender<GuiConfig> {
        if self.config_save_tx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel::<GuiConfig>();
            let _ = std::thread::Builder::new()
                .name("zez-cfg-writer".to_string())
                .spawn(move || {
                    while let Ok(mut cfg) = rx.recv() {
                        // Kuyrukta birikmiş daha yeni snapshot'lar varsa yalnızca en güncelini yaz.
                        while let Ok(newer) = rx.try_recv() {
                            cfg = newer;
                        }
                        let _ = save_gui_config(&cfg);
                    }
                });
            self.config_save_tx = Some(tx);
        }
        self.config_save_tx.as_ref().expect("yazıcı kanalı hazır")
    }

    /// Config yazımını 250ms debounce ile tek sıralı arka plan yazıcısına gönderir.
    /// Splitter sürükleme gibi sık olaylarda yarışan disk yazımlarını önler.
    fn schedule_persist_shell_config(&mut self, cx: &mut Context<Self>) {
        self.saved_config.dark_mode = self.dark_mode;
        self.saved_config.language = self.lang.code().to_string();
        if let Some(data) = &mut self.startup_data {
            data.saved = self.saved_config.clone();
        }
        self.config_save_gen = self.config_save_gen.wrapping_add(1);
        let gen = self.config_save_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let _ = this.update(cx, |this, _cx| {
                if this.config_save_gen == gen {
                    let cfg = this.saved_config.clone();
                    let tx = this.ensure_config_writer();
                    let _ = tx.send(cfg);
                }
            });
        })
        .detach();
    }

    fn render_loading(&self, cx: &Context<Self>) -> AnyElement {
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let card_bg = cx.theme().popover;

        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .bg(bg)
            .text_color(fg)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .w(px(340.))
                    .px_6()
                    .py_6()
                    .rounded_xl()
                    .border_1()
                    .border_color(border)
                    .bg(card_bg)
                    .child(app_icon(56.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .child(div().text_xl().font_weight(FontWeight::BOLD).child("zez"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child("Araç Kutusu & Kod Editörü"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Spinner::new().small())
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(self.stage_label.clone()),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .child(Progress::new("startup-progress").value(self.progress)),
                    ),
            )
            .into_any_element()
    }

    fn sync_children_prefs(&self, window: &mut Window, cx: &mut Context<Self>) {
        let dark_mode = self.dark_mode;
        let lang = self.lang;
        if let Some(app) = &self.toolkit {
            app.update(cx, |a, cx| {
                a.dark_mode = dark_mode;
                a.lang = lang;
                a.apply_language_placeholders(lang, window, cx);
                cx.notify();
            });
        }
        if let Some(editor) = &self.editor {
            editor.update(cx, |ed, cx| {
                ed.sync_prefs(dark_mode, lang, window, cx);
            });
        }
    }

    fn render_classic_menu_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};

        let is_editor = self.mode == ShellMode::Editor;
        let shell = cx.entity().clone();
        let editor_opt = self.editor.clone();
        let recent_dirs = self.saved_config.recent_editor_dirs.clone();
        let has_root = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).root_dir.is_some());
        let has_tab = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).active_tab.is_some());
        let word_wrap = editor_opt.as_ref().is_some_and(|e| e.read(cx).word_wrap);
        let show_ln = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).show_line_numbers);
        let term_open = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).terminal_open);
        let format_on_save = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).format_on_save);
        let auto_save = editor_opt.as_ref().is_some_and(|e| e.read(cx).auto_save);
        let icon_theme_name = editor_opt
            .as_ref()
            .and_then(|e| e.read(cx).icon_theme.as_ref().map(|t| t.theme_name.clone()));
        let icon_theme_installing = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).icon_theme_installing);

        // Dosya menüsü (her modda erişilebilir)
        let shell_file = shell.clone();
        let ed_file = editor_opt.clone();
        let recent_for_menu = recent_dirs;
        let file_menu = Button::new("menu-btn-file")
            .cursor_pointer()
            .ghost()
            .xsmall()
            .label(crate::locales::tr("file"))
            .dropdown_menu(move |mut menu, _window, _cx| {
                let s_open = shell_file.clone();
                menu = menu.item(
                    PopupMenuItem::new(crate::locales::tr("open_folder_2"))
                        .icon(IconName::FolderOpen)
                        .on_click(move |_, window, cx| {
                            s_open.update(cx, |this, cx| {
                                this.prompt_and_open_editor(window, cx);
                            });
                        }),
                );

                if let Some(ed) = ed_file.clone() {
                    let ed_qo = ed.clone();
                    let ed_nf = ed.clone();
                    let ed_nd = ed.clone();
                    let ed_ref = ed.clone();
                    let ed_save = ed.clone();
                    let ed_save_all = ed.clone();
                    let ed_close = ed;

                    menu = menu
                        .item(
                            PopupMenuItem::new(crate::locales::tr("quick_open_ctrlplus_p"))
                                .icon(IconName::Search)
                                .disabled(!has_root)
                                .on_click(move |_, window, cx| {
                                    ed_qo.update(cx, |e, cx| {
                                        e.open_quick_open_modal(window, cx);
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(crate::locales::tr("new_file"))
                                .icon(IconName::FilePlus)
                                .disabled(!has_root)
                                .on_click(move |_, window, cx| {
                                    ed_nf.update(cx, |e, cx| {
                                        if let Some(root) = e.root_dir.clone() {
                                            e.open_new_file_modal(root, window, cx);
                                        }
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("new_folder_2"))
                                .icon(IconName::FolderPlus)
                                .disabled(!has_root)
                                .on_click(move |_, window, cx| {
                                    ed_nd.update(cx, |e, cx| {
                                        if let Some(root) = e.root_dir.clone() {
                                            e.open_new_dir_modal(root, window, cx);
                                        }
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("refresh_explorer"))
                                .icon(IconName::RefreshCw)
                                .disabled(!has_root)
                                .on_click(move |_, _, cx| {
                                    ed_ref.update(cx, |e, cx| {
                                        e.refresh_tree(cx);
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(crate::locales::tr("save_ctrlplus_s"))
                                .icon(IconName::Save)
                                .disabled(!has_tab)
                                .on_click(move |_, window, cx| {
                                    ed_save.update(cx, |e, cx| {
                                        e.save_active_tab(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("save_all_ctrlplus_shiftplus_s"))
                                .disabled(!has_tab)
                                .on_click(move |_, window, cx| {
                                    ed_save_all.update(cx, |e, cx| {
                                        e.save_all_tabs(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("close_tab_ctrlplus_w"))
                                .disabled(!has_tab)
                                .on_click(move |_, _, cx| {
                                    ed_close.update(cx, |e, cx| {
                                        if let Some(idx) = e.active_tab {
                                            e.request_close_tab(idx, cx);
                                        }
                                    });
                                }),
                        );
                }

                if !recent_for_menu.is_empty() {
                    menu = menu.separator();
                    for dir_str in recent_for_menu.iter().take(5) {
                        let path = PathBuf::from(dir_str);
                        let short = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| dir_str.clone());
                        let s_rec = shell_file.clone();
                        menu = menu.item(
                            PopupMenuItem::new(format!(
                                "{}: {}",
                                crate::locales::tr("action_open"),
                                short
                            ))
                            .icon(IconName::Folder)
                            .on_click(move |_, window, cx| {
                                let p = path.clone();
                                s_rec.update(cx, |this, cx| {
                                    this.open_editor(Some(p), window, cx);
                                });
                            }),
                        );
                    }
                }

                menu
            });

        let mut bar = div()
            .flex()
            .items_center()
            .gap_0p5()
            .child(Separator::vertical())
            .child(file_menu);

        if is_editor {
            if let Some(ed) = editor_opt {
                // Düzen menüsü
                let ed_edit = ed.clone();
                let edit_menu = Button::new("menu-btn-edit")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .label(crate::locales::tr("edit"))
                    .dropdown_menu(move |menu, _, _| {
                        let ed_fmt = ed_edit.clone();
                        let ed_goto = ed_edit.clone();
                        let ed_gs = ed_edit.clone();
                        let ed_def = ed_edit.clone();
                        let ed_hov = ed_edit.clone();
                        let ed_lsp = ed_edit.clone();
                        let ed_fos = ed_edit.clone();
                        let ed_as = ed_edit.clone();
                        let ed_enc = ed_edit.clone();
                        menu.item(
                            PopupMenuItem::new(crate::locales::tr(
                                "global_search_ctrlplus_shiftplus_f",
                            ))
                            .icon(IconName::Search)
                            .disabled(!has_root)
                            .on_click(move |_, window, cx| {
                                ed_gs.update(cx, |e, cx| {
                                    e.open_global_search_modal(window, cx);
                                });
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(crate::locales::tr("goto_definition_f12"))
                                .disabled(!has_tab)
                                .on_click(move |_, window, cx| {
                                    ed_def.update(cx, |e, cx| {
                                        e.run_lsp_for_active(
                                            zez::LspQueryKind::Definition,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("lsp_hover"))
                                .disabled(!has_tab)
                                .on_click(move |_, window, cx| {
                                    ed_hov.update(cx, |e, cx| {
                                        e.run_lsp_for_active(zez::LspQueryKind::Hover, window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("lsp_status")).on_click(
                                move |_, window, cx| {
                                    ed_lsp.update(cx, |e, cx| {
                                        e.show_lsp_status_modal(window, cx);
                                    });
                                },
                            ),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(crate::locales::tr("format_altplus_shiftplus_f"))
                                .icon(IconName::Sparkles)
                                .disabled(!has_tab)
                                .on_click(move |_, window, cx| {
                                    ed_fmt.update(cx, |e, cx| {
                                        e.format_active_tab(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("go_to_line_ctrlplus_g_2"))
                                .disabled(!has_tab)
                                .on_click(move |_, window, cx| {
                                    ed_goto.update(cx, |e, cx| {
                                        e.open_go_to_line_modal(window, cx);
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(crate::locales::tr("format_on_save"))
                                .checked(format_on_save)
                                .on_click(move |_, _, cx| {
                                    ed_fos.update(cx, |e, cx| {
                                        e.format_on_save = !e.format_on_save;
                                        e.emit_config_changed(cx);
                                        cx.notify();
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("auto_save"))
                                .checked(auto_save)
                                .on_click(move |_, _, cx| {
                                    ed_as.update(cx, |e, cx| {
                                        e.auto_save = !e.auto_save;
                                        e.emit_config_changed(cx);
                                        cx.notify();
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(crate::locales::tr("encoding_and_line_endings_2"))
                                .disabled(!has_tab)
                                .on_click(move |_, _, cx| {
                                    ed_enc.update(cx, |e, cx| {
                                        e.open_encoding_modal(cx);
                                    });
                                }),
                        )
                    });

                // Görünüm menüsü
                let ed_view = ed.clone();
                let icon_name_for_menu = icon_theme_name.clone();
                let view_menu = Button::new("menu-btn-view")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .label(crate::locales::tr("view_2"))
                    .dropdown_menu(move |menu, _, _| {
                        let ed_wrap = ed_view.clone();
                        let ed_ln = ed_view.clone();
                        let ed_zin = ed_view.clone();
                        let ed_zout = ed_view.clone();
                        let ed_zrst = ed_view.clone();
                        let ed_term = ed_view.clone();
                        let ed_icon_install = ed_view.clone();
                        let ed_icon_reload = ed_view.clone();
                        let icon_label = if icon_theme_installing {
                            crate::locales::tr("downloading_material_icon_theme").to_string()
                        } else if let Some(name) = &icon_name_for_menu {
                            format!("{}: {}", crate::locales::tr("file_icons"), name)
                        } else {
                            crate::locales::tr("install_material_icon_theme").to_string()
                        };
                        let has_icon_theme = icon_name_for_menu.is_some();
                        menu.item(
                            PopupMenuItem::new(crate::locales::tr("word_wrap"))
                                .checked(word_wrap)
                                .on_click(move |_, window, cx| {
                                    ed_wrap.update(cx, |e, cx| {
                                        e.toggle_word_wrap(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("line_numbers"))
                                .checked(show_ln)
                                .on_click(move |_, window, cx| {
                                    ed_ln.update(cx, |e, cx| {
                                        e.toggle_line_numbers(window, cx);
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(crate::locales::tr("zoom_in_ctrlplus")).on_click(
                                move |_, _, cx| {
                                    ed_zin.update(cx, |e, cx| {
                                        e.adjust_font_size(1.0, cx);
                                    });
                                },
                            ),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("zoom_out_ctrlplus")).on_click(
                                move |_, _, cx| {
                                    ed_zout.update(cx, |e, cx| {
                                        e.adjust_font_size(-1.0, cx);
                                    });
                                },
                            ),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("reset_zoom_ctrlplus_0"))
                                .on_click(move |_, _, cx| {
                                    ed_zrst.update(cx, |e, cx| {
                                        e.reset_font_size(cx);
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(icon_label)
                                .checked(has_icon_theme)
                                .disabled(icon_theme_installing)
                                .on_click(move |_, _, cx| {
                                    ed_icon_install.update(cx, |e, cx| {
                                        if e.icon_theme.is_some() {
                                            e.reload_icon_theme(cx);
                                        } else {
                                            e.install_icon_theme(cx);
                                        }
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("reload_icon_theme"))
                                .icon(IconName::RefreshCw)
                                .disabled(icon_theme_installing)
                                .on_click(move |_, _, cx| {
                                    ed_icon_reload.update(cx, |e, cx| {
                                        e.reload_icon_theme(cx);
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(crate::locales::tr("terminal_panel_ctrlplus_tick"))
                                .icon(IconName::SquareTerminal)
                                .checked(term_open)
                                .on_click(move |_, window, cx| {
                                    ed_term.update(cx, |e, cx| {
                                        e.toggle_terminal(window, cx);
                                    });
                                }),
                        )
                    });

                // Çalıştır menüsü
                let ed_run_m = ed;
                let run_menu = Button::new("menu-btn-run")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .label(crate::locales::tr("run"))
                    .dropdown_menu(move |menu, _, _| {
                        let ed_r = ed_run_m.clone();
                        let ed_b = ed_run_m.clone();
                        let ed_t = ed_run_m.clone();
                        let ed_cfg = ed_run_m.clone();
                        let ed_ext = ed_run_m.clone();
                        menu.item(
                            PopupMenuItem::new(crate::locales::tr("run_f5"))
                                .disabled(!has_root)
                                .on_click(move |_, window, cx| {
                                    ed_r.update(cx, |e, cx| {
                                        let action = e.selected_launch_action;
                                        e.run_launch_config(None, action, window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("build_ctrlplus_shiftplus_b"))
                                .disabled(!has_root)
                                .on_click(move |_, window, cx| {
                                    ed_b.update(cx, |e, cx| {
                                        e.run_launch_config(
                                            None,
                                            zez::LaunchAction::Build,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .item(PopupMenuItem::new("Test").disabled(!has_root).on_click(
                            move |_, window, cx| {
                                ed_t.update(cx, |e, cx| {
                                    e.run_launch_config(None, zez::LaunchAction::Test, window, cx);
                                });
                            },
                        ))
                        .separator()
                        .item(
                            PopupMenuItem::new(crate::locales::tr("run_configuration_launch_json"))
                                .disabled(!has_root)
                                .on_click(move |_, _, cx| {
                                    ed_cfg.update(cx, |e, cx| {
                                        e.open_launch_modal(cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(crate::locales::tr("open_external_terminal"))
                                .on_click(move |_, window, cx| {
                                    ed_ext.update(cx, |e, cx| {
                                        e.launch_external_terminal(window, cx);
                                    });
                                }),
                        )
                    });

                bar = bar.child(edit_menu).child(view_menu).child(run_menu);
            }
        }

        bar
    }

    fn render_shell_nav_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let bg = cx.theme().title_bar;
        let group_bg = cx.theme().background;
        let lang = self.lang;
        let mode = self.mode;

        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .h(px(40.))
            .px_3()
            .border_b_1()
            .border_color(border)
            .bg(bg)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_0p5()
                            .p_0p5()
                            .rounded_md()
                            .border_1()
                            .border_color(border)
                            .bg(group_bg)
                            .child(
                                Button::new("shell-tab-launcher")
                                    .cursor_pointer()
                                    .when(mode == ShellMode::Launcher, |b| b.primary())
                                    .when(mode != ShellMode::Launcher, |b| b.ghost())
                                    .xsmall()
                                    .icon(IconName::House)
                                    .label(crate::locales::tr("home"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sync_from_toolkit(cx);
                                        this.mode = ShellMode::Launcher;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("shell-tab-toolkit")
                                    .cursor_pointer()
                                    .when(mode == ShellMode::Toolkit, |b| b.primary())
                                    .when(mode != ShellMode::Toolkit, |b| b.ghost())
                                    .xsmall()
                                    .icon(IconName::LayoutGrid)
                                    .label(crate::locales::tr("toolkit"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_toolkit(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("shell-tab-editor")
                                    .cursor_pointer()
                                    .when(mode == ShellMode::Editor, |b| b.primary())
                                    .when(mode != ShellMode::Editor, |b| b.ghost())
                                    .xsmall()
                                    .icon(IconName::Code)
                                    .label(crate::locales::tr("code_editor"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.sync_from_toolkit(cx);
                                        this.open_editor(None, window, cx);
                                    })),
                            ),
                    )
                    .child(self.render_classic_menu_bar(cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("shell-toggle-lang")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .label(lang.badge())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.lang = this.lang.toggle();
                                crate::locales::set_active_lang(this.lang);
                                crate::tray::set_tray_language(this.lang);
                                this.sync_children_prefs(window, cx);
                                this.schedule_persist_shell_config(cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("shell-toggle-theme")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .icon(if self.dark_mode {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dark_mode = !this.dark_mode;
                                let mode = if this.dark_mode {
                                    ThemeMode::Dark
                                } else {
                                    ThemeMode::Light
                                };
                                Theme::change(mode, Some(window), cx);
                                this.sync_children_prefs(window, cx);
                                this.schedule_persist_shell_config(cx);
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_launcher(&self, cx: &mut Context<Self>) -> AnyElement {
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let card_bg = cx.theme().popover;

        let recent_section = if self.saved_config.recent_editor_dirs.is_empty() {
            None
        } else {
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .w_full()
                    .pt_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted)
                            .child(crate::locales::tr("recent_folders_editor")),
                    )
                    .child(
                        div().flex().flex_wrap().gap_1p5().children(
                            self.saved_config
                                .recent_editor_dirs
                                .iter()
                                .take(6)
                                .enumerate()
                                .map(|(idx, dir_str)| {
                                    let path = PathBuf::from(dir_str);
                                    let short = path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| dir_str.clone());
                                    Button::new(SharedString::from(format!(
                                        "launch-recent-{}",
                                        idx
                                    )))
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .icon(IconName::Folder)
                                    .label(short)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_editor(Some(path.clone()), window, cx);
                                    }))
                                }),
                        ),
                    ),
            )
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px_6()
                    .pb_6()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_6()
                            .w(px(1020.))
                            .max_w(relative(1.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::BOLD)
                                            .child(crate::locales::tr("how_would_you_like_to_start")),
                                    )
                                    .child(
                                        div().text_sm().text_color(muted).child(crate::locales::tr("choose_your_workspace_you_can_switch_between")),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_4()
                                    .w_full()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(260.))
                                            .flex()
                                            .flex_col()
                                            .justify_between()
                                            .gap_4()
                                            .p_5()
                                            .rounded_xl()
                                            .border_1()
                                            .border_color(border)
                                            .bg(card_bg)
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(
                                                                Icon::new(IconName::LayoutGrid)
                                                                    .size(px(22.)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_lg()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .child(crate::locales::tr("toolkit")),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .text_color(muted)
                                                            .child(crate::locales::tr("k_87_built_in_tools_across_network_security")),
                                                    ),
                                            )
                                            .child(
                                                Button::new("launch-toolkit-btn")
                                                    .cursor_pointer()
                                                    .primary()
                                                    .w_full()
                                                    .label(crate::locales::tr("open_toolkit"))
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.open_toolkit(window, cx);
                                                    })),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(260.))
                                            .flex()
                                            .flex_col()
                                            .justify_between()
                                            .gap_4()
                                            .p_5()
                                            .rounded_xl()
                                            .border_1()
                                            .border_color(border)
                                            .bg(card_bg)
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(
                                                                Icon::new(IconName::Code)
                                                                    .size(px(22.)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_lg()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .child(crate::locales::tr("code_editor")),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .text_color(muted)
                                                            .child(crate::locales::tr("clean_file_browsing_editing_saving_and_deleting")),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .gap_2()
                                                    .child(
                                                        Button::new("launch-editor-btn")
                                                            .cursor_pointer()
                                                            .primary()
                                                            .flex_1()
                                                            .label(crate::locales::tr("open_editor"))
                                                            .on_click(cx.listener(
                                                                |this, _, window, cx| {
                                                                    this.open_editor(
                                                                        None, window, cx,
                                                                    );
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("launch-editor-folder-btn")
                                                            .cursor_pointer()
                                                            .outline()
                                                            .icon(IconName::FolderOpen)
                                                            .label(crate::locales::tr("folder"))
                                                            .on_click(cx.listener(
                                                                |this, _, window, cx| {
                                                                    this.prompt_and_open_editor(
                                                                        window, cx,
                                                                    );
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(260.))
                                            .flex()
                                            .flex_col()
                                            .justify_between()
                                            .gap_4()
                                            .p_5()
                                            .rounded_xl()
                                            .border_1()
                                            .border_color(border)
                                            .bg(card_bg)
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(
                                                                Icon::new(IconName::HardDrive)
                                                                    .size(px(22.)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_lg()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .child(if self.lang == Lang::En {
                                                                        "File Manager"
                                                                    } else {
                                                                        "Dosya Yöneticisi"
                                                                    }),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .text_color(muted)
                                                            .child(if self.lang == Lang::En {
                                                                "Windows Explorer-style standalone window with copy, paste, ZIP, grid view, and SHA-256 inspector."
                                                            } else {
                                                                "Kopyala, yapıştır, ZIP, ızgara görünümü ve SHA-256 özellikler paneliyle bağımsız Explorer penceresi."
                                                            }),
                                                    ),
                                            )
                                            .child(
                                                Button::new("launch-fm-btn")
                                                    .cursor_pointer()
                                                    .primary()
                                                    .w_full()
                                                    .label(if self.lang == Lang::En {
                                                        "Open File Manager"
                                                    } else {
                                                        "Dosya Yöneticisini Aç"
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        let start = this
                                                            .saved_config
                                                            .last_editor_dir
                                                            .as_ref()
                                                            .map(PathBuf::from)
                                                            .filter(|p| p.is_dir());
                                                        crate::editor_file_manager_ui::open_file_manager_window(
                                                            start,
                                                            this.dark_mode,
                                                            this.lang,
                                                            cx,
                                                        );
                                                    })),
                                            ),
                                    ),
                            )
                            .children(recent_section),
                    ),
            )
            .into_any_element()
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.mode == ShellMode::Loading {
            return self.render_loading(cx);
        }

        let body = match self.mode {
            ShellMode::Loading => unreachable!(),
            ShellMode::Launcher => self.render_launcher(cx),
            ShellMode::Toolkit => self
                .toolkit
                .clone()
                .map(|a| a.into_any_element())
                .unwrap_or_else(|| self.render_launcher(cx)),
            ShellMode::Editor => self
                .editor
                .clone()
                .map(|e| e.into_any_element())
                .unwrap_or_else(|| self.render_launcher(cx)),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_shell_nav_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(body),
            )
            .into_any_element()
    }
}
