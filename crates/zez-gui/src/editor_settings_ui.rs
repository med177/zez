//! VS Code tarzı Ayarlar / Tercihler (Preferences) modalı,
//! `settings.json` & `keybindings.json` canlı eşitlemesi,
//! kısayol kaydetme (key recorder) ve güvenilir yakalama fazı yönlendiricisi.

use crate::editor_view::{CodeEditorView, EditorModal};
use crate::prelude::*;

/// Preferences modalı içindeki aktif sekme.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum PreferencesTab {
    #[default]
    Settings,
    Keybindings,
    FmKeybindings,
    Json,
}

/// `keystroke` olayından kanonik küçük harf tuş dizgesi üretir (ör. `"ctrl+shift+f"`).
fn keystroke_event_to_spec(ev: &KeyDownEvent) -> Option<String> {
    let raw_key = ev.keystroke.key.trim().to_ascii_lowercase();
    if matches!(
        raw_key.as_str(),
        "control" | "ctrl" | "shift" | "alt" | "meta" | "super" | "command" | ""
    ) {
        return None;
    }
    let m = ev.keystroke.modifiers;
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
    let joined = parts.join("+");
    let norm = zez::normalize_keystroke_string(&joined);
    if norm.is_empty() {
        None
    } else {
        Some(norm)
    }
}

impl CodeEditorView {
    /// Bir komutun kullanıcı tarafından gösterilecek aktif kısayol etiketini döndürür.
    pub(crate) fn shortcut_display(&self, cmd_id: &str) -> String {
        self.keybindings
            .get(cmd_id)
            .map(|k| zez::format_keystroke_display(k))
            .unwrap_or_else(|| "—".to_string())
    }

    /// Mevcut editör durumundan `UserSettings` üretir (bilinmeyen `extra` alanları korur).
    pub(crate) fn current_user_settings(&self) -> zez::UserSettings {
        let mut s = self.user_settings.clone();
        s.color_theme = if self.dark_mode {
            "dark".to_string()
        } else {
            "light".to_string()
        };
        s.language = self.lang.code().to_string();
        s.editor_font_size = self.font_size;
        s.editor_word_wrap = self.word_wrap;
        s.editor_line_numbers = self.show_line_numbers;
        s.editor_format_on_save = self.format_on_save;
        s.editor_auto_save = self.auto_save;
        s.files_show_hidden = self.show_hidden;
        s.files_ignore_noisy_dirs = self.ignore_noisy_dirs;
        s.terminal_default_shell = self
            .terminal_shells
            .get(self.terminal_selected_shell)
            .map(|sh| sh.label.clone());
        s
    }

    /// Güncel `UserSettings`'i `settings.json` dosyasına yazar ve durum çubuğuna yansıtır.
    pub(crate) fn persist_user_settings(&mut self, cx: &mut Context<Self>) {
        let s = self.current_user_settings();
        self.user_settings = s.clone();
        if let Err(err) = zez::save_user_settings(&s) {
            self.status_msg = Some((true, format!("settings.json kaydedilemedi: {err}").into()));
        }
        self.emit_config_changed(cx);
        cx.notify();
    }

    /// Varsayılandan farklı kısayolları `keybindings.json` dosyasına yazar.
    pub(crate) fn persist_user_keybindings(&mut self, cx: &mut Context<Self>) {
        let overrides = zez::diff_keybindings_from_defaults(&self.keybindings);
        match zez::save_user_keybindings(&overrides) {
            Ok(()) => {
                self.status_msg = Some((false, "Kısayollar kaydedildi (keybindings.json).".into()));
            }
            Err(err) => {
                self.status_msg = Some((
                    true,
                    format!("keybindings.json kaydedilemedi: {err}").into(),
                ));
            }
        }
        cx.notify();
    }

    /// Diskteki `settings.json` ve `keybindings.json` dosyalarını yeniden okur ve canlı uygular.
    pub(crate) fn reload_user_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings_path = zez::zez_settings_path();
        if settings_path.exists() {
            match zez::load_user_settings_from(&settings_path) {
                Ok(s) => {
                    self.apply_user_settings_struct(s, window, cx);
                }
                Err(err) => {
                    self.status_msg =
                        Some((true, format!("settings.json okunamadı: {err}").into()));
                    cx.notify();
                    return;
                }
            }
        }

        let kb_path = zez::zez_keybindings_path();
        if kb_path.exists() {
            match zez::load_user_keybindings_from(&kb_path) {
                Ok(entries) => {
                    self.keybindings = zez::resolve_keybindings(&entries);
                }
                Err(err) => {
                    self.status_msg =
                        Some((true, format!("keybindings.json okunamadı: {err}").into()));
                    cx.notify();
                    return;
                }
            }
        } else {
            self.keybindings = zez::default_keybindings_map();
        }

        self.refresh_preferences_json_editors(window, cx);
        self.status_msg = Some((false, "Ayarlar ve kısayollar yeniden yüklendi.".into()));
        self.emit_config_changed(cx);
        cx.notify();
    }

    fn apply_user_settings_struct(
        &mut self,
        s: zez::UserSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dark_mode = s.color_theme != "light";
        let mode = if self.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        Theme::change(mode, Some(window), cx);
        let new_lang = if s.language == "en" {
            Lang::En
        } else {
            Lang::Tr
        };
        if self.lang != new_lang {
            self.lang = new_lang;
            crate::locales::set_active_lang(new_lang);
            let placeholder = crate::locales::tr("search_files");
            self.tree_filter.update(cx, |state, cx| {
                state.set_placeholder(placeholder, window, cx);
            });
        }
        self.font_size = s.editor_font_size.clamp(10.0, 28.0);
        self.word_wrap = s.editor_word_wrap;
        self.show_line_numbers = s.editor_line_numbers;
        self.format_on_save = s.editor_format_on_save;
        self.auto_save = s.editor_auto_save;
        let tree_changed = self.show_hidden != s.files_show_hidden
            || self.ignore_noisy_dirs != s.files_ignore_noisy_dirs;
        self.show_hidden = s.files_show_hidden;
        self.ignore_noisy_dirs = s.files_ignore_noisy_dirs;
        if let Some(shell_label) = s.terminal_default_shell.as_deref() {
            if let Some(pos) = self
                .terminal_shells
                .iter()
                .position(|sh| sh.label.eq_ignore_ascii_case(shell_label))
            {
                self.terminal_selected_shell = pos;
            }
        }
        self.user_settings = s;
        if tree_changed {
            self.dir_cache.clear();
            self.invalidate_tree_rows();
        }
    }

    fn refresh_preferences_json_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings_text = zez::format_user_settings_json(&self.current_user_settings());
        let overrides = zez::diff_keybindings_from_defaults(&self.keybindings);
        let kb_text = zez::format_keybindings_json(&overrides);
        self.pref_settings_json.update(cx, |s, cx| {
            s.set_value(settings_text, window, cx);
        });
        self.pref_keybinds_json.update(cx, |s, cx| {
            s.set_value(kb_text, window, cx);
        });
    }

    /// Ayarlar / Tercihler modalını belirtilen sekmede açar.
    pub(crate) fn open_settings_modal(
        &mut self,
        tab: PreferencesTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pref_tab = tab;
        self.pref_error = None;
        self.recording_keybind_cmd = None;
        self.refresh_preferences_json_editors(window, cx);
        self.modal = Some(EditorModal::Preferences);
        if tab == PreferencesTab::Keybindings {
            self.pref_search_input.update(cx, |s, cx| {
                s.focus(window, cx);
            });
        }
        cx.notify();
    }

    /// `settings.json` veya `keybindings.json` dosyasını (yoksa oluşturarak) doğrudan editörde açar.
    pub(crate) fn open_config_json_in_editor(
        &mut self,
        is_keybindings: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = if is_keybindings {
            let p = zez::zez_keybindings_path();
            if !p.exists() {
                let overrides = zez::diff_keybindings_from_defaults(&self.keybindings);
                let _ = zez::save_user_keybindings_to(&p, &overrides);
            }
            p
        } else {
            let p = zez::zez_settings_path();
            if !p.exists() {
                let s = self.current_user_settings();
                let _ = zez::save_user_settings_to(&p, &s);
            }
            p
        };
        self.modal = None;
        self.recording_keybind_cmd = None;
        self.open_file_in_tab(path, window, cx);
        cx.notify();
    }

    /// Yakalama fazında (`DispatchPhase::Capture`) gelen tuş olayını önce kısayol kaydı,
    /// ardından kayıtlı komut kısayolları için değerlendirir.
    /// İşlendiyse `true` döndürür (`cx.stop_propagation()` çağrılmalıdır).
    pub(crate) fn try_handle_global_keystroke(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // 1) Kısayol kaydetme modu aktifse tuşu yakala ve komuta ata.
        if let Some(cmd_id) = self.recording_keybind_cmd.clone() {
            let is_fm = cmd_id.starts_with("fm.");
            let key_lower = ev.keystroke.key.trim().to_ascii_lowercase();
            if key_lower == "escape" {
                self.recording_keybind_cmd = None;
                cx.notify();
                return true;
            }
            if key_lower == "backspace" || key_lower == "delete" {
                if is_fm {
                    self.fm_keybindings.insert(cmd_id, String::new());
                    let overrides = zez::diff_fm_keybindings_from_defaults(&self.fm_keybindings);
                    let _ = zez::save_fm_keybindings(&overrides);
                    self.recording_keybind_cmd = None;
                    cx.notify();
                } else {
                    self.keybindings.insert(cmd_id, String::new());
                    self.recording_keybind_cmd = None;
                    self.persist_user_keybindings(cx);
                    self.refresh_preferences_json_editors(window, cx);
                }
                return true;
            }
            if let Some(spec) = keystroke_event_to_spec(ev) {
                if is_fm {
                    self.fm_keybindings.insert(cmd_id, spec);
                    let overrides = zez::diff_fm_keybindings_from_defaults(&self.fm_keybindings);
                    let _ = zez::save_fm_keybindings(&overrides);
                    self.recording_keybind_cmd = None;
                    cx.notify();
                } else {
                    self.keybindings.insert(cmd_id, spec);
                    self.recording_keybind_cmd = None;
                    self.persist_user_keybindings(cx);
                    self.refresh_preferences_json_editors(window, cx);
                }
                return true;
            }
            return true;
        }

        // 2) Normal modda `Esc` yalnızca modal açıkken modalı kapatır (autoscroll zaten ayrı işleniyor).
        let raw_key = ev.keystroke.key.trim();
        let m = ev.keystroke.modifiers;
        if raw_key.eq_ignore_ascii_case("escape")
            && !m.control
            && !m.alt
            && !m.shift
            && !m.platform
            && self.modal.is_some()
        {
            self.modal = None;
            self.recording_keybind_cmd = None;
            cx.notify();
            return true;
        }

        // 3) Modifiye edilmemiş tek tuşlar (`f5`, `f12` hariç) yazı yazarken yakalanmamalı.
        let is_fn_key = raw_key.len() >= 2
            && (raw_key.starts_with('f') || raw_key.starts_with('F'))
            && raw_key[1..].chars().all(|c| c.is_ascii_digit());
        if !m.control && !m.alt && !m.platform && !is_fn_key {
            return false;
        }

        // 4) Kullanıcı kısayol tablosunu tarayarak eşleşen ilk komutu çalıştır.
        let mut matched_cmd: Option<String> = None;
        for (cmd_id, spec) in &self.keybindings {
            if spec.trim().is_empty() {
                continue;
            }
            if let Some(parsed) = zez::parse_keystroke(spec) {
                if zez::matches_keystroke(&parsed, raw_key, m.control, m.shift, m.alt, m.platform) {
                    matched_cmd = Some(cmd_id.clone());
                    break;
                }
            }
        }

        let Some(cmd) = matched_cmd else {
            return false;
        };

        self.dispatch_command(&cmd, window, cx)
    }

    /// Komut kimliğini çalıştırır; tanınan ve çalıştırılan komutlar için `true` döndürür.
    pub(crate) fn dispatch_command(
        &mut self,
        cmd: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match cmd {
            "workbench.openSettings" => {
                self.open_settings_modal(PreferencesTab::Settings, window, cx);
                true
            }
            "editor.quickOpen" | "workbench.openPalette" => {
                self.open_quick_open_modal(window, cx);
                true
            }
            "editor.globalSearch" => {
                self.open_global_search_panel(window, cx);
                true
            }
            "editor.save" => {
                self.save_active_tab(window, cx);
                true
            }
            "editor.saveAll" => {
                self.save_all_tabs(window, cx);
                true
            }
            "editor.closeTab" => {
                if let Some(idx) = self.active_tab {
                    self.request_close_tab(idx, cx);
                }
                true
            }
            "editor.nextTab" => {
                self.cycle_active_tab(1, cx);
                true
            }
            "editor.prevTab" => {
                self.cycle_active_tab(-1, cx);
                true
            }
            "editor.formatDocument" => {
                self.format_active_tab(window, cx);
                true
            }
            "editor.goToLine" => {
                self.open_go_to_line_modal(window, cx);
                true
            }
            "editor.gotoDefinition" => {
                self.run_lsp_for_active(zez::LspQueryKind::Definition, window, cx);
                true
            }
            "editor.zoomIn" => {
                self.adjust_font_size(1.0, cx);
                true
            }
            "editor.zoomOut" => {
                self.adjust_font_size(-1.0, cx);
                true
            }
            "editor.zoomReset" => {
                self.reset_font_size(cx);
                true
            }
            "terminal.toggle" | "terminal.toggleAlt" => {
                self.toggle_terminal(window, cx);
                true
            }
            "run.start" => {
                self.run_launch_config(None, zez::LaunchAction::Run, window, cx);
                true
            }
            "run.build" => {
                self.run_launch_config(None, zez::LaunchAction::Build, window, cx);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn render_preferences_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let primary = cx.theme().primary;
        let danger = cx.theme().danger;
        let is_en = self.lang == Lang::En;

        let tab_btn = |id: &'static str, label: &'static str, tab: PreferencesTab| {
            let active = self.pref_tab == tab;
            Button::new(id)
                .cursor_pointer()
                .when(active, |b| b.primary())
                .when(!active, |b| b.ghost())
                .small()
                .label(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.pref_tab = tab;
                    this.pref_error = None;
                    this.recording_keybind_cmd = None;
                    if tab == PreferencesTab::Json {
                        this.refresh_preferences_json_editors(window, cx);
                    }
                    cx.notify();
                }))
        };

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .pb_2()
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(fg)
                            .child(if is_en {
                                "Preferences & Settings"
                            } else {
                                "Tercihler ve Ayarlar"
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("Ctrl+,  •  {}", zez::zez_settings_path().display())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(tab_btn(
                        "pref-tab-settings",
                        if is_en { "Settings" } else { "Ayarlar" },
                        PreferencesTab::Settings,
                    ))
                    .child(tab_btn(
                        "pref-tab-keybinds",
                        if is_en {
                            "Editor Shortcuts"
                        } else {
                            "Editör Kısayolları"
                        },
                        PreferencesTab::Keybindings,
                    ))
                    .child(tab_btn(
                        "pref-tab-fm-keybinds",
                        if is_en {
                            "File Manager"
                        } else {
                            "Dosya Yöneticisi"
                        },
                        PreferencesTab::FmKeybindings,
                    ))
                    .child(tab_btn("pref-tab-json", "JSON", PreferencesTab::Json))
                    .child(
                        Button::new("pref-close-top")
                            .cursor_pointer()
                            .ghost()
                            .small()
                            .icon(IconName::X)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.modal = None;
                                this.recording_keybind_cmd = None;
                                cx.notify();
                            })),
                    ),
            );

        let content: AnyElement = match self.pref_tab {
            PreferencesTab::Settings => self.render_pref_settings_tab(is_en, cx),
            PreferencesTab::Keybindings => self.render_pref_keybindings_tab(is_en, cx),
            PreferencesTab::FmKeybindings => self.render_pref_fm_keybindings_tab(is_en, cx),
            PreferencesTab::Json => self.render_pref_json_tab(is_en, cx),
        };

        let error_banner = self.pref_error.as_ref().map(|msg| {
            div()
                .px_3()
                .py_1p5()
                .rounded_md()
                .border_1()
                .border_color(danger)
                .text_xs()
                .text_color(danger)
                .child(msg.clone())
        });

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .pt_2()
            .border_t_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("pref-open-settings-json")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .icon(IconName::Braces)
                            .label("settings.json")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_config_json_in_editor(false, window, cx);
                            })),
                    )
                    .child(
                        Button::new("pref-open-keybinds-json")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .icon(IconName::KeyRound)
                            .label("keybindings.json")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_config_json_in_editor(true, window, cx);
                            })),
                    )
                    .child(
                        Button::new("pref-reload-disk")
                            .cursor_pointer()
                            .ghost()
                            .small()
                            .icon(IconName::RefreshCw)
                            .label(if is_en { "Reload" } else { "Yeniden Yükle" })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reload_user_preferences(window, cx);
                            })),
                    ),
            )
            .child(
                Button::new("pref-close-bottom")
                    .cursor_pointer()
                    .primary()
                    .small()
                    .label(if is_en { "Done" } else { "Tamam" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.modal = None;
                        this.recording_keybind_cmd = None;
                        cx.notify();
                    })),
            );

        div()
            .flex()
            .flex_col()
            .gap_3()
            .h_full()
            .child(header)
            .children(error_banner)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(content),
            )
            .when(self.recording_keybind_cmd.is_some(), |d| {
                d.child(
                    div()
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .border_1()
                        .border_color(primary)
                        .text_xs()
                        .text_color(primary)
                        .child(if is_en {
                            "Press desired key combination… (Esc to cancel, Backspace to clear)"
                        } else {
                            "Atamak istediğiniz tuş kombinasyonuna basın… (Esc: iptal, Backspace: temizle)"
                        }),
                )
            })
            .child(footer)
            .into_any_element()
    }

    fn render_pref_settings_tab(&self, is_en: bool, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;

        let row = |title: &'static str, key_name: &'static str, control: AnyElement| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(border)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(fg)
                                .child(title),
                        )
                        .child(div().text_xs().text_color(muted).child(key_name)),
                )
                .child(control)
        };

        div()
            .id("pref-settings-scroll")
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .child(row(
                if is_en { "Color Theme" } else { "Renk Teması" },
                "workbench.colorTheme",
                div()
                    .flex()
                    .gap_1()
                    .child(
                        Button::new("pref-theme-dark")
                            .cursor_pointer()
                            .when(self.dark_mode, |b| b.primary())
                            .when(!self.dark_mode, |b| b.outline())
                            .small()
                            .icon(IconName::Moon)
                            .label(if is_en { "Dark" } else { "Koyu" })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dark_mode = true;
                                Theme::change(ThemeMode::Dark, Some(window), cx);
                                this.persist_user_settings(cx);
                            })),
                    )
                    .child(
                        Button::new("pref-theme-light")
                            .cursor_pointer()
                            .when(!self.dark_mode, |b| b.primary())
                            .when(self.dark_mode, |b| b.outline())
                            .small()
                            .icon(IconName::Sun)
                            .label(if is_en { "Light" } else { "Açık" })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dark_mode = false;
                                Theme::change(ThemeMode::Light, Some(window), cx);
                                this.persist_user_settings(cx);
                            })),
                    )
                    .into_any_element(),
            ))
            .child(row(
                if is_en {
                    "Display Language"
                } else {
                    "Arayüz Dili"
                },
                "workbench.language",
                div()
                    .flex()
                    .gap_1()
                    .child(
                        Button::new("pref-lang-tr")
                            .cursor_pointer()
                            .when(self.lang == Lang::Tr, |b| b.primary())
                            .when(self.lang != Lang::Tr, |b| b.outline())
                            .small()
                            .label("TUR")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.lang = Lang::Tr;
                                crate::locales::set_active_lang(Lang::Tr);
                                let ph = crate::locales::tr("search_files");
                                this.tree_filter.update(cx, |s, cx| {
                                    s.set_placeholder(ph, window, cx);
                                });
                                this.persist_user_settings(cx);
                            })),
                    )
                    .child(
                        Button::new("pref-lang-en")
                            .cursor_pointer()
                            .when(self.lang == Lang::En, |b| b.primary())
                            .when(self.lang != Lang::En, |b| b.outline())
                            .small()
                            .label("ENG")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.lang = Lang::En;
                                crate::locales::set_active_lang(Lang::En);
                                let ph = crate::locales::tr("search_files");
                                this.tree_filter.update(cx, |s, cx| {
                                    s.set_placeholder(ph, window, cx);
                                });
                                this.persist_user_settings(cx);
                            })),
                    )
                    .into_any_element(),
            ))
            .child(row(
                if is_en {
                    "Font Size"
                } else {
                    "Yazı Tipi Boyutu"
                },
                "editor.fontSize",
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("pref-font-dec")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .icon(IconName::Minus)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adjust_font_size(-1.0, cx);
                                this.persist_user_settings(cx);
                            })),
                    )
                    .child(
                        div()
                            .w(px(46.))
                            .text_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{:.0} px", self.font_size)),
                    )
                    .child(
                        Button::new("pref-font-inc")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .icon(IconName::Plus)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adjust_font_size(1.0, cx);
                                this.persist_user_settings(cx);
                            })),
                    )
                    .into_any_element(),
            ))
            .child(row(
                if is_en {
                    "Word Wrap"
                } else {
                    "Satır Kaydırma (Word Wrap)"
                },
                "editor.wordWrap",
                Switch::new("pref-sw-wrap")
                    .checked(self.word_wrap)
                    .on_click(cx.listener(|this, checked, _, cx| {
                        this.word_wrap = *checked;
                        this.persist_user_settings(cx);
                    }))
                    .into_any_element(),
            ))
            .child(row(
                if is_en {
                    "Line Numbers"
                } else {
                    "Satır Numaraları"
                },
                "editor.lineNumbers",
                Switch::new("pref-sw-lines")
                    .checked(self.show_line_numbers)
                    .on_click(cx.listener(|this, checked, _, cx| {
                        this.show_line_numbers = *checked;
                        this.persist_user_settings(cx);
                    }))
                    .into_any_element(),
            ))
            .child(row(
                if is_en {
                    "Format on Save"
                } else {
                    "Kaydederken Biçimlendir"
                },
                "editor.formatOnSave",
                Switch::new("pref-sw-fmt")
                    .checked(self.format_on_save)
                    .on_click(cx.listener(|this, checked, _, cx| {
                        this.format_on_save = *checked;
                        this.persist_user_settings(cx);
                    }))
                    .into_any_element(),
            ))
            .child(row(
                if is_en {
                    "Auto Save"
                } else {
                    "Otomatik Kaydet"
                },
                "editor.autoSave",
                Switch::new("pref-sw-autosave")
                    .checked(self.auto_save)
                    .on_click(cx.listener(|this, checked, _, cx| {
                        this.auto_save = *checked;
                        this.persist_user_settings(cx);
                    }))
                    .into_any_element(),
            ))
            .child(row(
                if is_en {
                    "Show Hidden Files"
                } else {
                    "Gizli Dosyaları Göster"
                },
                "files.showHidden",
                Switch::new("pref-sw-hidden")
                    .checked(self.show_hidden)
                    .on_click(cx.listener(|this, checked, _, cx| {
                        this.show_hidden = *checked;
                        this.dir_cache.clear();
                        this.invalidate_tree_rows();
                        this.persist_user_settings(cx);
                    }))
                    .into_any_element(),
            ))
            .child(row(
                if is_en {
                    "Ignore Noisy Directories"
                } else {
                    "Gürültülü Klasörleri Gizle (node_modules, target)"
                },
                "files.ignoreNoisyDirs",
                Switch::new("pref-sw-ignore")
                    .checked(self.ignore_noisy_dirs)
                    .on_click(cx.listener(|this, checked, _, cx| {
                        this.ignore_noisy_dirs = *checked;
                        this.dir_cache.clear();
                        this.invalidate_tree_rows();
                        this.persist_user_settings(cx);
                    }))
                    .into_any_element(),
            ))
            .into_any_element()
    }

    fn render_pref_fm_keybindings_tab(&self, is_en: bool, cx: &mut Context<Self>) -> AnyElement {
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let primary = cx.theme().primary;
        let query = self
            .pref_search_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();

        let mut rows: Vec<AnyElement> = Vec::new();
        for cmd in zez::all_fm_commands() {
            let title = if is_en { cmd.title_en } else { cmd.title_tr };
            let cat = if is_en {
                cmd.category_en
            } else {
                cmd.category_tr
            };
            let current = self
                .fm_keybindings
                .get(cmd.id)
                .map(String::as_str)
                .unwrap_or(cmd.default_key);
            if !query.is_empty()
                && !title.to_lowercase().contains(&query)
                && !cat.to_lowercase().contains(&query)
                && !cmd.id.to_lowercase().contains(&query)
                && !current.to_lowercase().contains(&query)
            {
                continue;
            }
            let is_rec = self.recording_keybind_cmd.as_deref() == Some(cmd.id);
            let cmd_id_rec = cmd.id.to_string();
            let cmd_id_rst = cmd.id.to_string();
            let def_key = cmd.default_key.to_string();
            let display_key = if is_rec {
                if is_en {
                    "Press a key…".to_string()
                } else {
                    "Tuşa basın…".to_string()
                }
            } else if current.is_empty() {
                "—".to_string()
            } else {
                zez::format_keystroke_display(current)
            };

            rows.push(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(border.opacity(0.6))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(format!("{} · {}", cat, cmd.id)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new(SharedString::from(format!("fm-kb-rec-{}", cmd.id)))
                                    .cursor_pointer()
                                    .when(is_rec, |b| b.primary())
                                    .when(!is_rec, |b| b.outline())
                                    .xsmall()
                                    .label(display_key)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.recording_keybind_cmd = Some(cmd_id_rec.clone());
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("fm-kb-rst-{}", cmd.id)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Undo2)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.fm_keybindings
                                            .insert(cmd_id_rst.clone(), def_key.clone());
                                        let overrides = zez::diff_fm_keybindings_from_defaults(
                                            &this.fm_keybindings,
                                        );
                                        let _ = zez::save_fm_keybindings(&overrides);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.pref_search_input).small()),
                    )
                    .child(
                        Button::new("fm-kb-reset-all")
                            .cursor_pointer()
                            .outline()
                            .xsmall()
                            .icon(IconName::Undo2)
                            .label(if is_en {
                                "Reset All"
                            } else {
                                "Tümünü Sıfırla"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.fm_keybindings = zez::fm_default_keybindings_map();
                                let _ = zez::save_fm_keybindings(&[]);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(muted)
                    .border_b_1()
                    .border_color(border.opacity(0.6))
                    .child(if is_en {
                        format!(
                            "Stored in {} · Click a key to record",
                            zez::zez_fm_keybindings_path().display()
                        )
                    } else {
                        format!(
                            "Dosya: {} · Kaydetmek için kısayola tıklayın",
                            zez::zez_fm_keybindings_path().display()
                        )
                    }),
            )
            .child(
                div()
                    .id("pref-fm-kb-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .children(rows),
            )
            .when(
                self.recording_keybind_cmd
                    .as_deref()
                    .is_some_and(|id| id.starts_with("fm.")),
                |d| {
                    d.child(
                        div()
                            .flex_none()
                            .px_3()
                            .py_1p5()
                            .bg(primary.opacity(0.12))
                            .text_xs()
                            .text_color(fg)
                            .child(if is_en {
                                "Press desired shortcut key… (Esc cancels, Backspace clears)"
                            } else {
                                "Yeni kısayol tuşuna basın… (Esc iptal, Backspace temizler)"
                            }),
                    )
                },
            )
            .into_any_element()
    }

    fn render_pref_keybindings_tab(&self, is_en: bool, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let primary = cx.theme().primary;
        let danger = cx.theme().danger;
        let badge_bg = cx.theme().secondary;

        let query = self
            .pref_search_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let conflicts = zez::find_keybinding_conflicts(&self.keybindings);

        let mut rows = Vec::new();
        for cmd in zez::all_commands() {
            let title = if is_en { cmd.title_en } else { cmd.title_tr };
            let category = if is_en {
                cmd.category_en
            } else {
                cmd.category_tr
            };
            let cur_key = self
                .keybindings
                .get(cmd.id)
                .map(String::as_str)
                .unwrap_or(cmd.default_key);
            let display_key = zez::format_keystroke_display(cur_key);
            if !query.is_empty() {
                let hay = format!(
                    "{} {} {} {} {}",
                    title, category, cmd.id, cur_key, display_key
                )
                .to_ascii_lowercase();
                if !hay.contains(&query) {
                    continue;
                }
            }
            let norm_cur = zez::normalize_keystroke_string(cur_key);
            let is_conflict = !norm_cur.is_empty() && conflicts.contains_key(&norm_cur);
            let is_recording = self.recording_keybind_cmd.as_deref() == Some(cmd.id);
            let is_modified = norm_cur != zez::normalize_keystroke_string(cmd.default_key);
            let cmd_id_rec = cmd.id.to_string();
            let cmd_id_reset = cmd.id.to_string();
            let default_key = cmd.default_key.to_string();

            rows.push(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2p5()
                    .py_1p5()
                    .border_b_1()
                    .border_color(border)
                    .when(is_recording, |d| d.bg(hsla(0.58, 0.5, 0.3, 0.16)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(fg)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_sm()
                                            .bg(badge_bg)
                                            .text_size(px(10.))
                                            .text_color(muted)
                                            .child(category),
                                    ),
                            )
                            .child(div().text_size(px(10.)).text_color(muted).child(cmd.id)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .border_1()
                                    .border_color(if is_recording {
                                        primary
                                    } else if is_conflict {
                                        danger
                                    } else {
                                        border
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if is_recording {
                                        primary
                                    } else if is_conflict {
                                        danger
                                    } else {
                                        fg
                                    })
                                    .child(if is_recording {
                                        if is_en {
                                            "Press keys…"
                                        } else {
                                            "Tuşa basın…"
                                        }
                                        .to_string()
                                    } else {
                                        display_key
                                    }),
                            )
                            .child(
                                Button::new(SharedString::from(format!("kb-rec-{}", cmd.id)))
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label(if is_recording {
                                        if is_en {
                                            "Cancel"
                                        } else {
                                            "İptal"
                                        }
                                    } else if is_en {
                                        "Change"
                                    } else {
                                        "Değiştir"
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.recording_keybind_cmd.as_deref()
                                            == Some(cmd_id_rec.as_str())
                                        {
                                            this.recording_keybind_cmd = None;
                                        } else {
                                            this.recording_keybind_cmd = Some(cmd_id_rec.clone());
                                        }
                                        cx.notify();
                                    })),
                            )
                            .when(is_modified, |d| {
                                d.child(
                                    Button::new(SharedString::from(format!("kb-rst-{}", cmd.id)))
                                        .cursor_pointer()
                                        .ghost()
                                        .small()
                                        .icon(IconName::Undo2)
                                        .tooltip(if is_en {
                                            "Reset to default"
                                        } else {
                                            "Varsayılana sıfırla"
                                        })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.keybindings
                                                .insert(cmd_id_reset.clone(), default_key.clone());
                                            this.recording_keybind_cmd = None;
                                            this.persist_user_keybindings(cx);
                                            this.refresh_preferences_json_editors(window, cx);
                                        })),
                                )
                            }),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_2()
            .h_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.pref_search_input).small()),
                    )
                    .child(
                        Button::new("kb-reset-all")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .icon(IconName::Undo2)
                            .label(if is_en {
                                "Reset All"
                            } else {
                                "Tümünü Sıfırla"
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.keybindings = zez::default_keybindings_map();
                                this.recording_keybind_cmd = None;
                                this.persist_user_keybindings(cx);
                                this.refresh_preferences_json_editors(window, cx);
                            })),
                    ),
            )
            .when(!conflicts.is_empty(), |d| {
                d.child(
                    div()
                        .px_2p5()
                        .py_1()
                        .rounded_sm()
                        .border_1()
                        .border_color(danger)
                        .text_xs()
                        .text_color(danger)
                        .child(if is_en {
                            format!(
                                "{} shortcut conflict(s) detected. Highlighted in red.",
                                conflicts.len()
                            )
                        } else {
                            format!(
                                "{} kısayol çakışması algılandı (kırmızı ile işaretlendi).",
                                conflicts.len()
                            )
                        }),
                )
            })
            .child(
                div()
                    .id("pref-keybinds-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .border_1()
                    .border_color(border)
                    .rounded_md()
                    .children(rows),
            )
            .into_any_element()
    }

    fn render_pref_json_tab(&self, is_en: bool, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .h_full()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("settings.json"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(muted)
                                    .truncate()
                                    .child(zez::zez_settings_path().display().to_string()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .child(Textarea::new(&self.pref_settings_json).h_full()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("keybindings.json"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(muted)
                                    .truncate()
                                    .child(zez::zez_keybindings_path().display().to_string()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .child(Textarea::new(&self.pref_keybinds_json).h_full()),
                            ),
                    ),
            )
            .child(
                div().flex().justify_end().gap_2().child(
                    Button::new("pref-json-apply")
                        .cursor_pointer()
                        .primary()
                        .small()
                        .icon(IconName::Save)
                        .label(if is_en {
                            "Save & Apply JSON"
                        } else {
                            "JSON'u Kaydet ve Uygula"
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let raw_s = this.pref_settings_json.read(cx).value().to_string();
                            let raw_k = this.pref_keybinds_json.read(cx).value().to_string();
                            let parsed_s = match zez::parse_user_settings_json(&raw_s) {
                                Ok(s) => s,
                                Err(err) => {
                                    this.pref_error = Some(err.to_string());
                                    cx.notify();
                                    return;
                                }
                            };
                            let parsed_k = match zez::parse_keybindings_json(&raw_k) {
                                Ok(k) => k,
                                Err(err) => {
                                    this.pref_error = Some(err.to_string());
                                    cx.notify();
                                    return;
                                }
                            };
                            if let Err(err) = zez::save_user_settings(&parsed_s) {
                                this.pref_error = Some(format!("settings.json: {err}"));
                                cx.notify();
                                return;
                            }
                            if let Err(err) = zez::save_user_keybindings(&parsed_k) {
                                this.pref_error = Some(format!("keybindings.json: {err}"));
                                cx.notify();
                                return;
                            }
                            this.pref_error = None;
                            this.apply_user_settings_struct(parsed_s, window, cx);
                            this.keybindings = zez::resolve_keybindings(&parsed_k);
                            this.status_msg = Some((
                                false,
                                if is_en {
                                    "settings.json and keybindings.json saved."
                                } else {
                                    "settings.json ve keybindings.json kaydedildi."
                                }
                                .into(),
                            ));
                            this.emit_config_changed(cx);
                            cx.notify();
                        })),
                ),
            )
            .into_any_element()
    }
}
