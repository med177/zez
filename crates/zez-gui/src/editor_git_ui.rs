//! Kod editörü VS Code tarzı Activity Bar (dikey ikon şeridi), Kaynak Kontrol paneli
//! (depo/branch, Commit, Sync/Pull/Push, Aşamalı/Değişiklikler, alt Son Commitler grafiği)
//! ve varsayılan olarak **Yan Yana (Side-by-Side)** açılan satır içi vurgulu renkli Diff görünümü.
//!
//! Performans: tüm `git` alt süreçleri ve diff ayrıştırma işlemleri `cx.background_executor()`
//! üzerinde çalışır; önbelleğe alınan (`git_diff_cache`) diff'ler tekrar tıklandığında anında açılır.

use crate::editor_view::{CodeEditorView, EditorModal};
use crate::prelude::*;
use zez::{
    build_side_by_side_diff, get_editor_git_diff_scoped, git_discard_file, git_pull, git_push,
    git_smart_commit, git_stage_all, git_stage_file, git_sync, git_unstage_all, git_unstage_file,
    parse_unified_diff, DiffLineKind, GitFileChange, ParsedDiffLine, SideBySideCell,
    SideBySideDiffRow,
};

fn sync_tooltip(status: &zez::GitRepoStatus, busy: bool) -> SharedString {
    if busy {
        return crate::locales::tr("git_tip_busy").into();
    }
    if status.is_detached {
        return crate::locales::tr("git_tip_detached").into();
    }
    if status.upstream.is_none() {
        if !status.has_remote {
            return crate::locales::tr("git_tip_no_remote").into();
        }
        if !status.has_commits {
            return crate::locales::tr("git_tip_no_commits").into();
        }
        return crate::locales::tr("git_tip_sync_publish").into();
    }
    if status.has_tracked_changes() {
        return crate::locales::tr("git_tip_dirty_tracked").into();
    }
    match (status.behind, status.ahead) {
        (b, a) if b > 0 && a > 0 => crate::locales::tr("git_tip_sync_both").into(),
        (0, a) if a > 0 => crate::locales::tr("git_tip_sync_ahead").into(),
        (b, 0) if b > 0 => crate::locales::tr("git_tip_sync_behind").into(),
        _ => crate::locales::tr("git_tip_sync_check").into(),
    }
}

fn pull_tooltip(status: &zez::GitRepoStatus, busy: bool) -> SharedString {
    if busy {
        return crate::locales::tr("git_tip_busy").into();
    }
    if status.is_detached {
        return crate::locales::tr("git_tip_detached").into();
    }
    if status.upstream.is_none() {
        return crate::locales::tr("git_tip_no_upstream").into();
    }
    if status.has_tracked_changes() {
        return crate::locales::tr("git_tip_dirty_tracked").into();
    }
    if status.behind > 0 {
        crate::locales::tr("git_tip_pull_behind").into()
    } else {
        crate::locales::tr("git_tip_pull").into()
    }
}

fn push_tooltip(status: &zez::GitRepoStatus, busy: bool) -> SharedString {
    if busy {
        return crate::locales::tr("git_tip_busy").into();
    }
    if status.is_detached {
        return crate::locales::tr("git_tip_detached").into();
    }
    if !status.has_commits {
        return crate::locales::tr("git_tip_no_commits").into();
    }
    if status.upstream.is_none() {
        return if status.has_remote {
            crate::locales::tr("git_tip_push_publish").into()
        } else {
            crate::locales::tr("git_tip_no_remote").into()
        };
    }
    if status.behind > 0 {
        return crate::locales::tr("git_tip_push_behind").into();
    }
    if status.ahead == 0 {
        return crate::locales::tr("git_tip_push_clean").into();
    }
    crate::locales::tr("git_tip_push").into()
}

fn commit_tooltip(
    staged_count: usize,
    unstaged_count: usize,
    msg_empty: bool,
    busy: bool,
) -> SharedString {
    if busy {
        return crate::locales::tr("git_tip_busy").into();
    }
    if staged_count == 0 && unstaged_count == 0 {
        return crate::locales::tr("git_tip_commit_no_changes").into();
    }
    if msg_empty {
        return crate::locales::tr("git_tip_commit_no_msg").into();
    }
    if staged_count > 0 {
        crate::locales::tr("git_tip_commit").into()
    } else {
        crate::locales::tr("git_tip_commit_smart").into()
    }
}

/// Çok büyük dosyalarda GPUI layout akıcılığını korumak için gösterilecek maksimum diff satırı.
const MAX_RENDERED_DIFF_LINES: usize = 800;

/// Sol kenar çubuğu görünüm modu (`Dosyalar` / `Ara` / `Git` / `GitHub Actions`).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum EditorSidebarMode {
    #[default]
    Explorer,
    Search,
    SourceControl,
    GitHubActions,
}

/// Editör alanında açık olan formatlı ve renkli Git Diff görünümü.
#[derive(Clone)]
pub(crate) struct ActiveGitDiff {
    pub(crate) path: PathBuf,
    pub(crate) rel_path: String,
    pub(crate) name: String,
    pub(crate) staged: bool,
    pub(crate) is_untracked: bool,
    pub(crate) lines: Vec<ParsedDiffLine>,
    pub(crate) sbs_rows: Vec<SideBySideDiffRow>,
    pub(crate) added: usize,
    pub(crate) removed: usize,
    pub(crate) loading: bool,
}

fn build_parsed_diff(
    root: &std::path::Path,
    file: &std::path::Path,
    staged: bool,
    is_untracked: bool,
) -> anyhow::Result<ActiveGitDiff> {
    let raw = get_editor_git_diff_scoped(root, file, staged, is_untracked)?;
    let effective_raw = if raw.trim().is_empty() && !staged {
        get_editor_git_diff_scoped(root, file, true, false).unwrap_or_default()
    } else {
        raw
    };
    let lines = parse_unified_diff(&effective_raw);
    let sbs_rows = build_side_by_side_diff(&lines);
    let added = lines
        .iter()
        .filter(|l| l.kind == DiffLineKind::Added)
        .count();
    let removed = lines
        .iter()
        .filter(|l| l.kind == DiffLineKind::Removed)
        .count();
    let rel_path = file
        .strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/");
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| rel_path.clone());
    Ok(ActiveGitDiff {
        path: file.to_path_buf(),
        rel_path,
        name,
        staged,
        is_untracked,
        lines,
        sbs_rows,
        added,
        removed,
        loading: false,
    })
}

fn render_highlighted_text(
    text: &str,
    highlight: Option<(usize, usize)>,
    strong_bg: Hsla,
    text_color: Hsla,
) -> AnyElement {
    if text.is_empty() {
        return div().child(" ").into_any_element();
    }
    if let Some((start, end)) = highlight {
        if start < end
            && end <= text.len()
            && text.is_char_boundary(start)
            && text.is_char_boundary(end)
        {
            let style = HighlightStyle {
                background_color: Some(strong_bg),
                ..Default::default()
            };
            return div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .text_color(text_color)
                .child(StyledText::new(text.to_string()).with_highlights([(start..end, style)]))
                .into_any_element();
        }
    }
    div()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .text_color(text_color)
        .child(text.to_string())
        .into_any_element()
}

impl CodeEditorView {
    pub(crate) fn open_git_diff_in_editor(
        &mut self,
        file: PathBuf,
        staged: bool,
        is_untracked: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        let cache_key = (file.clone(), staged);
        if let Some(cached) = self.git_diff_cache.get(&cache_key).cloned() {
            self.active_diff = Some(cached);
            cx.notify();
            return;
        }

        let rel_path = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| rel_path.clone());

        self.git_diff_gen = self.git_diff_gen.wrapping_add(1);
        let gen = self.git_diff_gen;
        self.active_diff = Some(ActiveGitDiff {
            path: file.clone(),
            rel_path,
            name,
            staged,
            is_untracked,
            lines: Vec::new(),
            sbs_rows: Vec::new(),
            added: 0,
            removed: 0,
            loading: true,
        });
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { build_parsed_diff(&root, &file, staged, is_untracked) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                if view.git_diff_gen != gen {
                    return;
                }
                match res {
                    Ok(diff) => {
                        view.git_diff_cache.insert(cache_key, diff.clone());
                        view.active_diff = Some(diff);
                    }
                    Err(err) => {
                        view.active_diff = None;
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn refresh_active_diff_async(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            self.active_diff = None;
            return;
        };
        let Some(cur) = self.active_diff.as_ref() else {
            return;
        };
        let file = cur.path.clone();
        let staged = cur.staged;
        let is_untracked = self
            .git_status
            .as_ref()
            .is_some_and(|st| st.unstaged.iter().any(|c| c.path == file && c.is_untracked));
        self.git_diff_gen = self.git_diff_gen.wrapping_add(1);
        let gen = self.git_diff_gen;
        let cache_key = (file.clone(), staged);

        let task = cx
            .background_executor()
            .spawn(async move { build_parsed_diff(&root, &file, staged, is_untracked) });
        cx.spawn(async move |this, cx| {
            if let Ok(diff) = task.await {
                let _ = this.update(cx, |view, cx| {
                    if view.git_diff_gen != gen {
                        return;
                    }
                    view.git_diff_cache.insert(cache_key, diff.clone());
                    view.active_diff = Some(diff);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn git_run_action_async<F>(
        &mut self,
        ok_msg: &'static str,
        flip_diff_staged: bool,
        op: F,
        cx: &mut Context<Self>,
    ) where
        F: FnOnce(&std::path::Path) -> anyhow::Result<()> + Send + 'static,
    {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.git_busy {
            return;
        }
        self.git_busy = true;
        cx.notify();

        let task = cx.background_executor().spawn(async move { op(&root) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.git_busy = false;
                match res {
                    Ok(()) => {
                        view.status_msg = Some((false, ok_msg.into()));
                        view.git_diff_cache.clear();
                        if flip_diff_staged {
                            if let Some(d) = view.active_diff.as_mut() {
                                d.staged = !d.staged;
                            }
                        }
                        view.refresh_git_status_async(cx);
                        view.refresh_active_diff_async(cx);
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn git_stage_one(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let flip = self
            .active_diff
            .as_ref()
            .is_some_and(|d| d.path == path && !d.staged);
        self.git_run_action_async(
            "Aşamalandırıldı",
            flip,
            move |root| git_stage_file(root, &path),
            cx,
        );
    }

    pub(crate) fn git_unstage_one(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let flip = self
            .active_diff
            .as_ref()
            .is_some_and(|d| d.path == path && d.staged);
        self.git_run_action_async(
            "Aşamadan çıkarıldı",
            flip,
            move |root| git_unstage_file(root, &path),
            cx,
        );
    }

    pub(crate) fn git_stage_everything(&mut self, cx: &mut Context<Self>) {
        self.git_run_action_async("Tümü aşamalandırıldı", false, git_stage_all, cx);
    }

    pub(crate) fn git_unstage_everything(&mut self, cx: &mut Context<Self>) {
        self.git_run_action_async("Tümü aşamadan çıkarıldı", false, git_unstage_all, cx);
    }

    pub(crate) fn request_git_discard(&mut self, change: GitFileChange, cx: &mut Context<Self>) {
        self.modal = Some(EditorModal::ConfirmGitDiscard {
            path: change.path,
            rel_path: change.rel_path,
            is_untracked: change.is_untracked,
        });
        cx.notify();
    }

    pub(crate) fn confirm_git_discard(
        &mut self,
        path: PathBuf,
        is_untracked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.git_busy {
            return;
        }
        self.git_busy = true;
        let path_op = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { git_discard_file(&root, &path_op, is_untracked) });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.git_busy = false;
                match res {
                    Ok(()) => {
                        if is_untracked {
                            if let Some(idx) = view.tabs.iter().position(|t| t.path == path) {
                                view.force_close_tab(idx, cx);
                            }
                            if view.active_diff.as_ref().is_some_and(|d| d.path == path) {
                                view.active_diff = None;
                            }
                            view.refresh_tree(cx);
                        } else if let Some(idx) = view.tabs.iter().position(|t| t.path == path) {
                            view.reload_tab_from_disk(idx, window, cx);
                        }
                        if view
                            .active_diff
                            .as_ref()
                            .is_some_and(|d| d.path == path && !d.staged)
                        {
                            view.active_diff = None;
                        }
                        view.git_diff_cache.clear();
                        view.status_msg = Some((false, "Değişiklikler geri alındı.".into()));
                        view.refresh_git_status_async(cx);
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn git_commit_staged(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.git_busy {
            return;
        }
        let msg = self.git_commit_input.read(cx).value().trim().to_string();
        if msg.is_empty() {
            self.status_msg = Some((true, "Commit mesajı girin.".into()));
            cx.notify();
            return;
        }
        let (has_staged, has_unstaged) = self
            .git_status
            .as_ref()
            .map(|s| (!s.staged.is_empty(), !s.unstaged.is_empty()))
            .unwrap_or((false, false));
        if !has_staged && !has_unstaged {
            self.status_msg = Some((true, crate::locales::tr("git_tip_commit_no_changes").into()));
            cx.notify();
            return;
        }
        let auto_staged = !has_staged && has_unstaged;
        self.git_busy = true;
        self.status_msg = Some((false, "Commit oluşturuluyor...".into()));
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { git_smart_commit(&root, &msg) });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.git_busy = false;
                match res {
                    Ok(summary) => {
                        view.git_commit_input.update(cx, |s, cx| {
                            s.set_value("", window, cx);
                        });
                        if auto_staged || view.active_diff.as_ref().is_some_and(|d| d.staged) {
                            view.active_diff = None;
                        }
                        view.git_diff_cache.clear();
                        view.status_msg = Some((false, summary.into()));
                        view.refresh_git_status_async(cx);
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn run_git_remote_op(
        &mut self,
        op_name: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.git_busy {
            return;
        }
        self.git_busy = true;
        self.status_msg = Some((false, format!("Git {}...", op_name).into()));
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            match op_name {
                "pull" => git_pull(&root),
                "push" => git_push(&root),
                _ => git_sync(&root),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.git_busy = false;
                match res {
                    Ok(msg) => {
                        view.status_msg = Some((false, msg.into()));
                        view.git_diff_cache.clear();
                        view.refresh_git_status_async(cx);
                        if op_name != "push" {
                            view.check_external_file_changes(window.is_window_active(), window, cx);
                            view.refresh_tree(cx);
                        }
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// VS Code tarzı en sol dikey Activity Bar (`Dosyalar`, `Ara`, `Kaynak Kontrol`, `Projeme Sor`).
    pub(crate) fn render_activity_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let bg = cx.theme().title_bar;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;
        let total = self
            .git_status
            .as_ref()
            .map(|s| s.total_changes())
            .unwrap_or(0);
        let is_exp = self.sidebar_mode == EditorSidebarMode::Explorer;
        let is_search = self.sidebar_mode == EditorSidebarMode::Search;
        let is_git = self.sidebar_mode == EditorSidebarMode::SourceControl;
        let is_gh = self.sidebar_mode == EditorSidebarMode::GitHubActions;

        let activity_item =
            |id: &'static str,
             icon: IconName,
             label: &'static str,
             active: bool,
             badge: Option<usize>,
             on_click: Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>| {
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(48.))
                    .h(px(48.))
                    .when(active, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(2.))
                                .bottom(px(2.))
                                .w(px(2.))
                                .bg(primary),
                        )
                    })
                    .child(
                        Button::new(id)
                            .cursor_pointer()
                            .ghost()
                            .w(px(44.))
                            .h(px(44.))
                            .accessibility_label(label)
                            .tooltip(label)
                            .tooltip_placement(Placement::Right)
                            .on_click(on_click)
                            .child(Icon::new(icon).size(px(24.)).text_color(if active {
                                fg
                            } else {
                                muted
                            })),
                    )
                    .when_some(badge.filter(|&n| n > 0), |d, n| {
                        let text = if n > 99 {
                            "99+".to_string()
                        } else {
                            n.to_string()
                        };
                        d.child(
                            div()
                                .absolute()
                                .right(px(5.))
                                .bottom(px(6.))
                                .px(px(4.))
                                .min_w(px(18.))
                                .h(px(18.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(primary)
                                .text_color(cx.theme().primary_foreground)
                                .text_size(px(11.))
                                .font_weight(FontWeight::BOLD)
                                .child(text),
                        )
                    })
            };

        div()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .w(px(48.))
            .h_full()
            .py_1()
            .border_r_1()
            .border_color(border)
            .bg(bg)
            .child(activity_item(
                "ed-act-explorer",
                IconName::Files,
                crate::locales::tr("explorer"),
                is_exp,
                None,
                Box::new(cx.listener(|this, _, _, cx| {
                    this.sidebar_mode = EditorSidebarMode::Explorer;
                    cx.notify();
                })),
            ))
            .child(activity_item(
                "ed-act-search",
                IconName::Search,
                crate::locales::tr("global_search_ctrlplus_shiftplus_f"),
                is_search,
                None,
                Box::new(cx.listener(|this, _, window, cx| {
                    this.open_global_search_panel(window, cx);
                })),
            ))
            .child(activity_item(
                "ed-act-git",
                IconName::GitBranch,
                crate::locales::tr("source_control"),
                is_git,
                Some(total),
                Box::new(cx.listener(|this, _, _, cx| {
                    this.sidebar_mode = EditorSidebarMode::SourceControl;
                    this.refresh_git_status_async(cx);
                    cx.notify();
                })),
            ))
            .child(activity_item(
                "ed-act-gh",
                IconName::Workflow,
                "GitHub Actions",
                is_gh,
                None,
                Box::new(cx.listener(|this, _, _, cx| {
                    this.sidebar_mode = EditorSidebarMode::GitHubActions;
                    this.refresh_github_actions_async(cx);
                    cx.notify();
                })),
            ))
            .child(div().flex_1())
            .child(activity_item(
                "ed-act-file-manager",
                IconName::HardDrive,
                if self.lang == Lang::En {
                    "File Manager (New Window)"
                } else {
                    "Dosya Yöneticisi (Ayrı Pencere)"
                },
                false,
                None,
                Box::new(cx.listener(|this, _, _, cx| {
                    crate::editor_file_manager_ui::open_file_manager_window(
                        this.root_dir.clone(),
                        this.dark_mode,
                        this.lang,
                        cx,
                    );
                })),
            ))
            .child(activity_item(
                "ed-act-settings",
                IconName::Braces,
                if self.lang == Lang::En {
                    "Settings / Preferences (Ctrl+,)"
                } else {
                    "Ayarlar / Tercihler (Ctrl+,)"
                },
                matches!(
                    self.modal,
                    Some(crate::editor_view::EditorModal::Preferences)
                ),
                None,
                Box::new(cx.listener(|this, _, window, cx| {
                    this.open_settings_modal(
                        crate::editor_settings_ui::PreferencesTab::Settings,
                        window,
                        cx,
                    );
                })),
            ))
    }

    fn render_git_change_row(
        &self,
        change: &GitFileChange,
        staged: bool,
        row_idx: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let is_active = self
            .active_diff
            .as_ref()
            .is_some_and(|d| d.path == change.path && d.staged == staged);
        let file_name = change
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| change.rel_path.clone());
        let parent_rel = change
            .rel_path
            .rsplit_once('/')
            .map(|(dir, _)| dir.to_string())
            .unwrap_or_default();
        let icon_el: AnyElement = if let Some(svg_path) = self
            .icon_theme
            .as_ref()
            .and_then(|t| t.resolve_icon(&file_name, false, false, self.dark_mode))
        {
            img(svg_path.to_path_buf())
                .size(px(17.))
                .flex_none()
                .into_any_element()
        } else {
            Icon::new(IconName::File)
                .size(px(16.))
                .flex_none()
                .text_color(muted)
                .into_any_element()
        };
        let badge_color = match change.badge.as_str() {
            "A" | "U" => cx.theme().success,
            "D" => cx.theme().danger,
            _ => cx.theme().warning,
        };
        let prefix = if staged { "st" } else { "un" };
        let path_diff = change.path.clone();
        let path_op = change.path.clone();
        let untracked = change.is_untracked;
        let change_discard = change.clone();

        div()
            .flex()
            .items_center()
            .gap_1()
            .w_full()
            .px_1p5()
            .py_0p5()
            .rounded_sm()
            .when(is_active, |el| el.bg(cx.theme().list_active))
            .child(
                Button::new(SharedString::from(format!(
                    "ed-git-{}-open-{}",
                    prefix, row_idx
                )))
                .cursor_pointer()
                .ghost()
                .xsmall()
                .flex_1()
                .min_w_0()
                .justify_start()
                .accessibility_label(change.rel_path.clone())
                .tooltip(change.rel_path.clone())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .w_full()
                        .min_w_0()
                        .child(icon_el)
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(cx.theme().foreground)
                                .child(file_name),
                        )
                        .when(!parent_rel.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(muted)
                                    .truncate()
                                    .child(parent_rel),
                            )
                        }),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_git_diff_in_editor(path_diff.clone(), staged, untracked, window, cx);
                })),
            )
            .when(!staged, |row| {
                row.child(
                    Button::new(SharedString::from(format!(
                        "ed-git-{}-disc-{}",
                        prefix, row_idx
                    )))
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(self.git_busy)
                    .icon(IconName::Undo2)
                    .accessibility_label(crate::locales::tr("discard_changes"))
                    .tooltip(crate::locales::tr("git_tip_discard_file"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.request_git_discard(change_discard.clone(), cx);
                    })),
                )
            })
            .child(
                Button::new(SharedString::from(format!(
                    "ed-git-{}-tog-{}",
                    prefix, row_idx
                )))
                .cursor_pointer()
                .ghost()
                .xsmall()
                .disabled(self.git_busy)
                .icon(if staged {
                    IconName::Minus
                } else {
                    IconName::Plus
                })
                .accessibility_label(if staged {
                    crate::locales::tr("unstage")
                } else {
                    crate::locales::tr("stage")
                })
                .tooltip(if staged {
                    crate::locales::tr("git_tip_unstage_file")
                } else {
                    crate::locales::tr("git_tip_stage_file")
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if staged {
                        this.git_unstage_one(path_op.clone(), cx);
                    } else {
                        this.git_stage_one(path_op.clone(), cx);
                    }
                })),
            )
            .child(
                div()
                    .w(px(14.))
                    .text_center()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(badge_color)
                    .child(change.badge.clone()),
            )
            .into_any_element()
    }

    fn render_recent_commits_section(&self, cx: &Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let primary = cx.theme().primary;

        div()
            .flex_none()
            .flex()
            .flex_col()
            .max_h(px(260.))
            .border_t_1()
            .border_color(border)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_2p5()
                    .py_1()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted)
                            .child(Icon::new(IconName::GitBranch).size(px(12.)))
                            .child(crate::locales::tr("recent_commits")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{}", self.git_commits.len())),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .max_h(px(225.))
                    .overflow_y_scrollbar()
                    .py_1()
                    .children(self.git_commits.iter().enumerate().map(|(i, c)| {
                        let is_head = i == 0;
                        let branch_pill = if !c.refs.is_empty() {
                            c.refs
                                .split(',')
                                .next()
                                .map(|s| s.trim().trim_start_matches("HEAD -> ").to_string())
                                .filter(|s| !s.is_empty())
                        } else {
                            None
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .px_2()
                            .py_0p5()
                            .w_full()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .w(px(10.))
                                    .child(
                                        div()
                                            .size(px(if is_head { 7. } else { 5. }))
                                            .rounded_full()
                                            .bg(if is_head { primary } else { muted }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(if is_head { fg } else { muted })
                                    .when(is_head, |d| d.font_weight(FontWeight::SEMIBOLD))
                                    .truncate()
                                    .child(c.subject.clone()),
                            )
                            .when_some(branch_pill, |row, pill| {
                                row.child(
                                    div()
                                        .flex_none()
                                        .px_1p5()
                                        .rounded_sm()
                                        .bg(primary.opacity(0.22))
                                        .text_color(primary)
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(pill),
                                )
                            })
                    })),
            )
    }

    pub(crate) fn render_source_control_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let sidebar_bg = cx.theme().sidebar;
        let primary = cx.theme().primary;
        let repo_name = self
            .root_dir
            .as_ref()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "repo".to_string());

        let body: AnyElement = match &self.git_status {
            None => div()
                .p_3()
                .text_xs()
                .text_color(muted)
                .child(crate::locales::tr("no_git_repo"))
                .into_any_element(),
            Some(status) => {
                let staged_count = status.staged.len();
                let unstaged_count = status.unstaged.len();
                let sync_badge = match (status.behind, status.ahead) {
                    (0, 0) => String::new(),
                    (b, a) => format!("↓{} ↑{}", b, a),
                };

                let count_pill = |n: usize| {
                    div()
                        .px_1p5()
                        .rounded_full()
                        .bg(primary.opacity(0.2))
                        .text_color(primary)
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .child(n.to_string())
                };

                let staged_section = if status.staged.is_empty() {
                    None
                } else {
                    Some(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .py_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(muted)
                                                    .child(crate::locales::tr("staged_changes")),
                                            )
                                            .child(count_pill(staged_count)),
                                    )
                                    .child(
                                        Button::new("ed-git-unstage-all")
                                            .cursor_pointer()
                                            .ghost()
                                            .xsmall()
                                            .disabled(self.git_busy)
                                            .icon(IconName::Minus)
                                            .accessibility_label(crate::locales::tr("unstage_all"))
                                            .tooltip(crate::locales::tr("git_tip_unstage_all"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.git_unstage_everything(cx);
                                            })),
                                    ),
                            )
                            .children(
                                status
                                    .staged
                                    .iter()
                                    .enumerate()
                                    .map(|(i, c)| self.render_git_change_row(c, true, i, cx)),
                            ),
                    )
                };

                let unstaged_section = if status.unstaged.is_empty() {
                    None
                } else {
                    Some(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .py_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(muted)
                                                    .child(crate::locales::tr("changes")),
                                            )
                                            .child(count_pill(unstaged_count)),
                                    )
                                    .child(
                                        Button::new("ed-git-stage-all")
                                            .cursor_pointer()
                                            .ghost()
                                            .xsmall()
                                            .disabled(self.git_busy)
                                            .icon(IconName::Plus)
                                            .accessibility_label(crate::locales::tr("stage_all"))
                                            .tooltip(crate::locales::tr("git_tip_stage_all"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.git_stage_everything(cx);
                                            })),
                                    ),
                            )
                            .children(
                                status
                                    .unstaged
                                    .iter()
                                    .enumerate()
                                    .map(|(i, c)| self.render_git_change_row(c, false, i, cx)),
                            ),
                    )
                };

                let busy = self.git_busy;
                let total_changes = staged_count + unstaged_count;
                let commit_msg_empty = self.git_commit_input.read(cx).value().trim().is_empty();
                let commit_disabled = busy || total_changes == 0 || commit_msg_empty;
                let sync_disabled = busy || !status.can_sync();
                let pull_disabled = busy || !status.can_pull();
                let push_disabled = busy || !status.can_push();
                let sync_tip = sync_tooltip(status, busy);
                let pull_tip = pull_tooltip(status, busy);
                let push_tip = push_tooltip(status, busy);
                let commit_tip =
                    commit_tooltip(staged_count, unstaged_count, commit_msg_empty, busy);

                let show_publish_btn =
                    total_changes == 0 && status.upstream.is_none() && status.can_sync();
                let show_sync_btn = total_changes == 0
                    && status.upstream.is_some()
                    && (status.ahead > 0 || status.behind > 0)
                    && status.can_sync();
                let commit_label = if staged_count > 0 {
                    format!("{} ({})", crate::locales::tr("commit"), staged_count)
                } else if unstaged_count > 0 {
                    format!("{} ({})", crate::locales::tr("commit"), unstaged_count)
                } else {
                    crate::locales::tr("commit").to_string()
                };
                let primary_action_btn: AnyElement = if show_publish_btn {
                    Button::new("ed-git-publish-btn")
                        .cursor_pointer()
                        .primary()
                        .small()
                        .w_full()
                        .disabled(busy)
                        .icon(IconName::Upload)
                        .label(crate::locales::tr("publish_branch"))
                        .tooltip(sync_tip.clone())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.run_git_remote_op("sync", window, cx);
                        }))
                        .into_any_element()
                } else if show_sync_btn {
                    let counts = match (status.behind, status.ahead) {
                        (b, a) if b > 0 && a > 0 => format!(" {}↓ {}↑", b, a),
                        (0, a) => format!(" {}↑", a),
                        (b, 0) => format!(" {}↓", b),
                        _ => String::new(),
                    };
                    let sync_btn_label =
                        format!("{}{}", crate::locales::tr("sync_changes"), counts);
                    Button::new("ed-git-sync-changes-btn")
                        .cursor_pointer()
                        .primary()
                        .small()
                        .w_full()
                        .disabled(busy)
                        .icon(IconName::RefreshCw)
                        .label(sync_btn_label)
                        .tooltip(sync_tip.clone())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.run_git_remote_op("sync", window, cx);
                        }))
                        .into_any_element()
                } else {
                    Button::new("ed-git-commit-btn")
                        .cursor_pointer()
                        .primary()
                        .small()
                        .w_full()
                        .disabled(commit_disabled)
                        .icon(IconName::Check)
                        .label(commit_label)
                        .tooltip(commit_tip)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.git_commit_staged(window, cx);
                        }))
                        .into_any_element()
                };

                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .min_h_0()
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .px_2p5()
                            .py_1p5()
                            .border_b_1()
                            .border_color(border)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(repo_name),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_0p5()
                                            .text_xs()
                                            .text_color(muted)
                                            .child(Icon::new(IconName::GitBranch).size(px(12.)))
                                            .child(status.branch.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_0p5()
                                    .when(!sync_badge.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_size(px(10.))
                                                .text_color(muted)
                                                .child(sync_badge),
                                        )
                                    })
                                    .child(
                                        Button::new("ed-git-sync-btn")
                                            .cursor_pointer()
                                            .ghost()
                                            .xsmall()
                                            .disabled(sync_disabled)
                                            .icon(IconName::ArrowUpDown)
                                            .accessibility_label(crate::locales::tr("sync"))
                                            .tooltip(sync_tip)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.run_git_remote_op("sync", window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ed-git-pull-btn")
                                            .cursor_pointer()
                                            .ghost()
                                            .xsmall()
                                            .disabled(pull_disabled)
                                            .icon(IconName::Download)
                                            .accessibility_label(crate::locales::tr("pull"))
                                            .tooltip(pull_tip)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.run_git_remote_op("pull", window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ed-git-push-btn")
                                            .cursor_pointer()
                                            .ghost()
                                            .xsmall()
                                            .disabled(push_disabled)
                                            .icon(IconName::Upload)
                                            .accessibility_label(crate::locales::tr("push"))
                                            .tooltip(push_tip)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.run_git_remote_op("push", window, cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .p_2()
                            .border_b_1()
                            .border_color(border)
                            .child(Input::new(&self.git_commit_input).small())
                            .child(primary_action_btn),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scrollbar()
                            .py_1()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(staged_section)
                            .children(unstaged_section)
                            .when(staged_count == 0 && unstaged_count == 0, |el| {
                                el.child(
                                    div()
                                        .p_3()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(crate::locales::tr("no_git_changes")),
                                )
                            }),
                    )
                    .child(self.render_recent_commits_section(cx))
                    .into_any_element()
            }
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .border_r_1()
            .border_color(border)
            .bg(sidebar_bg)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_2p5()
                    .py_2()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted)
                            .child(crate::locales::tr("source_control")),
                    )
                    .child(
                        Button::new("ed-git-refresh")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .disabled(self.git_busy || self.git_refresh_in_flight)
                            .icon(IconName::RefreshCw)
                            .accessibility_label(crate::locales::tr("git_refresh_tip"))
                            .tooltip(crate::locales::tr("git_refresh_tip"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.git_diff_cache.clear();
                                this.refresh_git_status_async(cx);
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().child(body))
    }

    #[allow(clippy::too_many_arguments)]
    fn render_sbs_cell(
        &self,
        cell: Option<&SideBySideCell>,
        added_bg: Hsla,
        removed_bg: Hsla,
        added_strong: Hsla,
        removed_strong: Hsla,
        filler_bg: Hsla,
        added_fg: Hsla,
        removed_fg: Hsla,
        muted: Hsla,
        fg: Hsla,
    ) -> AnyElement {
        let Some(c) = cell else {
            return div()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .min_h(px(self.font_size * 1.55))
                .bg(filler_bg)
                .into_any_element();
        };
        let (bg, marker, marker_color, strong_bg) = match c.kind {
            DiffLineKind::Added => (Some(added_bg), "+", added_fg, added_strong),
            DiffLineKind::Removed => (Some(removed_bg), "-", removed_fg, removed_strong),
            _ => (None, " ", muted, hsla(0.0, 0.0, 0.0, 0.0)),
        };
        let line_s = c
            .line_no
            .map(|n| format!("{:>4}", n))
            .unwrap_or_else(|| "    ".to_string());

        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .items_start()
            .min_h(px(self.font_size * 1.55))
            .px_1p5()
            .when_some(bg, |d, col| d.bg(col))
            .child(
                div()
                    .flex_none()
                    .w(px(36.))
                    .pr_1p5()
                    .text_right()
                    .text_color(muted)
                    .child(line_s),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(14.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(marker_color)
                    .child(marker),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(render_highlighted_text(&c.text, c.highlight, strong_bg, fg)),
            )
            .into_any_element()
    }

    pub(crate) fn render_in_editor_diff_view(
        &self,
        diff: &ActiveGitDiff,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let mono = cx.theme().mono_font_family.clone();
        let font_px = px(self.font_size);

        let added_bg = hsla(
            135.0 / 360.0,
            0.45,
            0.35,
            if self.dark_mode { 0.18 } else { 0.13 },
        );
        let added_strong = hsla(
            135.0 / 360.0,
            0.55,
            0.42,
            if self.dark_mode { 0.36 } else { 0.28 },
        );
        let removed_bg = hsla(0.0, 0.55, 0.45, if self.dark_mode { 0.18 } else { 0.13 });
        let removed_strong = hsla(0.0, 0.65, 0.50, if self.dark_mode { 0.36 } else { 0.28 });
        let filler_bg = cx
            .theme()
            .muted
            .opacity(if self.dark_mode { 0.28 } else { 0.4 });
        let hunk_bg = hsla(
            210.0 / 360.0,
            0.65,
            0.50,
            if self.dark_mode { 0.16 } else { 0.10 },
        );
        let meta_bg = cx.theme().muted.opacity(0.45);
        let added_fg = hsla(
            135.0 / 360.0,
            0.60,
            if self.dark_mode { 0.68 } else { 0.30 },
            1.0,
        );
        let removed_fg = hsla(0.0, 0.72, if self.dark_mode { 0.68 } else { 0.40 }, 1.0);
        let hunk_fg = cx.theme().primary;

        let path_open = diff.path.clone();
        let path_stage = diff.path.clone();
        let staged = diff.staged;
        let discard_change = GitFileChange {
            path: diff.path.clone(),
            rel_path: diff.rel_path.clone(),
            badge: if diff.is_untracked { "U" } else { "M" }.to_string(),
            is_untracked: diff.is_untracked,
        };
        let scope_label = if staged {
            crate::locales::tr("staged_badge")
        } else {
            crate::locales::tr("working_tree")
        };

        let sbs = self.diff_side_by_side;
        let total_lines = if sbs {
            diff.sbs_rows.len()
        } else {
            diff.lines.len()
        };
        let truncated = total_lines > MAX_RENDERED_DIFF_LINES;

        let body_el: AnyElement = if diff.loading {
            div()
                .p_6()
                .text_xs()
                .text_color(muted)
                .child("Diff yükleniyor...")
                .into_any_element()
        } else if sbs {
            if diff.sbs_rows.is_empty() {
                div()
                    .p_6()
                    .text_xs()
                    .text_color(muted)
                    .child(crate::locales::tr("no_diff_lines"))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .font_family(mono)
                    .text_size(font_px)
                    .children(
                        diff.sbs_rows
                            .iter()
                            .take(MAX_RENDERED_DIFF_LINES)
                            .map(|row| {
                                if row.is_meta {
                                    let bg = if row.meta_kind == DiffLineKind::Hunk {
                                        hunk_bg
                                    } else {
                                        meta_bg
                                    };
                                    let tc = if row.meta_kind == DiffLineKind::Hunk {
                                        hunk_fg
                                    } else {
                                        muted
                                    };
                                    return div()
                                        .flex()
                                        .items_center()
                                        .w_full()
                                        .min_h(px(self.font_size * 1.5))
                                        .px_3()
                                        .bg(bg)
                                        .text_color(tc)
                                        .when(row.meta_kind == DiffLineKind::Header, |d| {
                                            d.font_weight(FontWeight::BOLD)
                                        })
                                        .child(row.meta_text.clone().unwrap_or_default())
                                        .into_any_element();
                                }

                                div()
                                    .flex()
                                    .items_stretch()
                                    .w_full()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .border_r_1()
                                            .border_color(border)
                                            .child(self.render_sbs_cell(
                                                row.left.as_ref(),
                                                added_bg,
                                                removed_bg,
                                                added_strong,
                                                removed_strong,
                                                filler_bg,
                                                added_fg,
                                                removed_fg,
                                                muted,
                                                fg,
                                            )),
                                    )
                                    .child(div().flex_1().min_w_0().overflow_hidden().child(
                                        self.render_sbs_cell(
                                            row.right.as_ref(),
                                            added_bg,
                                            removed_bg,
                                            added_strong,
                                            removed_strong,
                                            filler_bg,
                                            added_fg,
                                            removed_fg,
                                            muted,
                                            fg,
                                        ),
                                    ))
                                    .into_any_element()
                            }),
                    )
                    .when(truncated, |el| {
                        el.child(
                            div()
                                .px_3()
                                .py_2()
                                .text_xs()
                                .text_color(muted)
                                .bg(meta_bg)
                                .child(format!(
                                "… (toplam {} satır; performans için ilk {} satır gösteriliyor)",
                                total_lines, MAX_RENDERED_DIFF_LINES
                            )),
                        )
                    })
                    .into_any_element()
            }
        } else if diff.lines.is_empty() {
            div()
                .p_6()
                .text_xs()
                .text_color(muted)
                .child(crate::locales::tr("no_diff_lines"))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(relative(1.0))
                .font_family(mono)
                .text_size(font_px)
                .children(diff.lines.iter().take(MAX_RENDERED_DIFF_LINES).map(|line| {
                    let (bg, marker, marker_color, text_color) = match line.kind {
                        DiffLineKind::Added => (Some(added_bg), "+", added_fg, fg),
                        DiffLineKind::Removed => (Some(removed_bg), "-", removed_fg, fg),
                        DiffLineKind::Hunk => (Some(hunk_bg), "", hunk_fg, hunk_fg),
                        DiffLineKind::Header | DiffLineKind::Meta => {
                            (Some(meta_bg), "", muted, muted)
                        }
                        DiffLineKind::Context => (None, " ", muted, fg),
                    };
                    let is_hunk_or_meta = matches!(
                        line.kind,
                        DiffLineKind::Hunk | DiffLineKind::Header | DiffLineKind::Meta
                    );

                    if is_hunk_or_meta {
                        return div()
                            .flex()
                            .items_center()
                            .w_full()
                            .min_h(px(self.font_size * 1.55))
                            .px_3()
                            .when_some(bg, |d, c| d.bg(c))
                            .text_color(text_color)
                            .when(line.kind == DiffLineKind::Header, |d| {
                                d.font_weight(FontWeight::BOLD)
                            })
                            .child(line.text.clone())
                            .into_any_element();
                    }

                    let old_s = line
                        .old_line
                        .map(|n| format!("{:>4}", n))
                        .unwrap_or_else(|| "    ".to_string());
                    let new_s = line
                        .new_line
                        .map(|n| format!("{:>4}", n))
                        .unwrap_or_else(|| "    ".to_string());

                    div()
                        .flex()
                        .items_start()
                        .w_full()
                        .min_h(px(self.font_size * 1.55))
                        .px_2()
                        .when_some(bg, |d, c| d.bg(c))
                        .child(
                            div()
                                .flex_none()
                                .w(px(42.))
                                .pr_1p5()
                                .text_right()
                                .text_color(muted)
                                .child(old_s),
                        )
                        .child(
                            div()
                                .flex_none()
                                .w(px(42.))
                                .pr_2()
                                .text_right()
                                .text_color(muted)
                                .child(new_s),
                        )
                        .child(
                            div()
                                .flex_none()
                                .w(px(16.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(marker_color)
                                .child(marker),
                        )
                        .child(div().flex_1().min_w_0().text_color(text_color).child(
                            if line.text.is_empty() {
                                " ".to_string()
                            } else {
                                line.text.clone()
                            },
                        ))
                        .into_any_element()
                }))
                .when(truncated, |el| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .text_xs()
                            .text_color(muted)
                            .bg(meta_bg)
                            .child(format!(
                                "… (toplam {} satır; performans için ilk {} satır gösteriliyor)",
                                total_lines, MAX_RENDERED_DIFF_LINES
                            )),
                    )
                })
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .bg(cx.theme().background)
            .child(self.render_tabs_bar(cx))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(border)
                    .bg(cx.theme().tab_bar)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(
                                Icon::new(IconName::FileDiff)
                                    .size(px(15.))
                                    .text_color(hunk_fg),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(diff.rel_path.clone()),
                            )
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(meta_bg)
                                    .text_xs()
                                    .text_color(muted)
                                    .child(scope_label),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(added_fg)
                                    .child(format!("+{}", diff.added)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(removed_fg)
                                    .child(format!("-{}", diff.removed)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("ed-diff-mode-toggle")
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .label(if sbs {
                                        crate::locales::tr("inline_diff")
                                    } else {
                                        crate::locales::tr("side_by_side_diff")
                                    })
                                    .tooltip(if sbs {
                                        crate::locales::tr("diff_tip_toggle_inline")
                                    } else {
                                        crate::locales::tr("diff_tip_toggle_sbs")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.diff_side_by_side = !this.diff_side_by_side;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ed-diff-open-file")
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .label(crate::locales::tr("open_file"))
                                    .tooltip(crate::locales::tr("diff_tip_open_file"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.active_diff = None;
                                        this.open_file_in_tab(path_open.clone(), window, cx);
                                    })),
                            )
                            .when(!staged, |el| {
                                el.child(
                                    Button::new("ed-diff-discard")
                                        .cursor_pointer()
                                        .danger()
                                        .xsmall()
                                        .disabled(self.git_busy)
                                        .icon(IconName::Undo2)
                                        .label(crate::locales::tr("git_discard"))
                                        .tooltip(crate::locales::tr("git_tip_discard_file"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.request_git_discard(discard_change.clone(), cx);
                                        })),
                                )
                            })
                            .child(
                                Button::new("ed-diff-stage-toggle")
                                    .cursor_pointer()
                                    .primary()
                                    .xsmall()
                                    .disabled(self.git_busy)
                                    .icon(if staged {
                                        IconName::Minus
                                    } else {
                                        IconName::Plus
                                    })
                                    .label(if staged {
                                        crate::locales::tr("unstage")
                                    } else {
                                        crate::locales::tr("stage")
                                    })
                                    .tooltip(if staged {
                                        crate::locales::tr("git_tip_unstage_file")
                                    } else {
                                        crate::locales::tr("git_tip_stage_file")
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if staged {
                                            this.git_unstage_one(path_stage.clone(), cx);
                                        } else {
                                            this.git_stage_one(path_stage.clone(), cx);
                                        }
                                    })),
                            )
                            .child(
                                Button::new("ed-diff-close-view")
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
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(
                        div()
                            .id("ed-diff-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.diff_scroll_handle)
                            .scrollbar(
                                &self.diff_scroll_handle,
                                gpui_kit::component::scroll::ScrollbarAxis::Vertical,
                            )
                            .child(body_el),
                    )
                    .child(self.render_editor_pointer_overlay(cx)),
            )
            .into_any_element()
    }

    // ------------------------------------------------------------------
    // VS Code tarzı Alt Durum Çubuğu Dal / Etiket Seçici (Branch Picker)
    // ------------------------------------------------------------------

    /// Dal/etiket seçici modalını açar ve referans listesini arka planda günceller.
    pub(crate) fn open_git_branch_picker_modal(
        &mut self,
        pick_base: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        self.git_branch_pick_base = pick_base;
        self.git_branch_selected = 0;
        self.git_refs_loading = true;
        self.modal_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.set_placeholder(
                if pick_base {
                    "Yeni dalın oluşturulacağı dal veya etiketi seçin..."
                } else {
                    "Geçmek istediğiniz dal veya etiketi arayın..."
                },
                window,
                cx,
            );
            s.focus(window, cx);
        });
        self.modal = Some(crate::editor_view::EditorModal::GitBranchPicker);
        cx.notify();

        let current_branch = self
            .git_status
            .as_ref()
            .map(|s| s.branch.clone())
            .or_else(|| self.git_branch.clone())
            .unwrap_or_default();
        let task = cx
            .background_executor()
            .spawn(async move { zez::list_editor_git_refs(&root, &current_branch) });
        cx.spawn_in(window, async move |this, cx| {
            let refs = task.await;
            let _ = this.update_in(cx, |view, _, cx| {
                view.git_refs = refs;
                view.git_refs_loading = false;
                if view.git_branch_selected >= view.filtered_git_refs(cx).len() {
                    view.git_branch_selected = 0;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_git_create_branch_modal(
        &mut self,
        start_point: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.modal_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.set_placeholder("Yeni dal adı (ör. feat/yeni-ozellik)", window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(crate::editor_view::EditorModal::GitCreateBranch { start_point });
        cx.notify();
    }

    pub(crate) fn open_git_checkout_detached_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.modal_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.set_placeholder("Commit hash, etiket veya ref (ör. HEAD~1)", window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(crate::editor_view::EditorModal::GitCheckoutDetached);
        cx.notify();
    }

    pub(crate) fn filtered_git_refs(&self, cx: &Context<Self>) -> Vec<zez::GitRefItem> {
        let q = self.modal_input.read(cx).value().trim().to_lowercase();
        if q.is_empty() {
            return self.git_refs.clone();
        }
        self.git_refs
            .iter()
            .filter(|r| {
                r.name.to_lowercase().contains(&q)
                    || r.subject.to_lowercase().contains(&q)
                    || r.short_hash.to_lowercase().contains(&q)
                    || r.author.to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }

    pub(crate) fn run_git_branch_checkout(
        &mut self,
        item: zez::GitRefItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.git_branch_pick_base {
            self.open_git_create_branch_modal(Some(item.name), window, cx);
            return;
        }
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.git_busy {
            return;
        }
        self.modal = None;
        self.git_busy = true;
        self.status_msg = Some((false, format!("Geçiliyor: {}...", item.name).into()));
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            match item.kind {
                zez::GitRefKind::RemoteBranch => zez::git_checkout_remote(&root, &item.name),
                zez::GitRefKind::LocalBranch | zez::GitRefKind::Tag => {
                    zez::git_checkout(&root, &item.name)
                }
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.git_busy = false;
                match res {
                    Ok(msg) => {
                        view.status_msg = Some((false, msg.into()));
                        view.git_diff_cache.clear();
                        view.refresh_git_status_async(cx);
                        view.check_external_file_changes(window.is_window_active(), window, cx);
                        view.refresh_tree(cx);
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn run_git_create_branch(
        &mut self,
        name: String,
        start_point: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            self.status_msg = Some((true, "Yeni dal adı boş olamaz.".into()));
            cx.notify();
            return;
        }
        if self.git_busy {
            return;
        }
        self.git_busy = true;
        self.status_msg = Some((false, format!("Dal oluşturuluyor: {}...", trimmed).into()));
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { zez::git_create_branch(&root, &trimmed, start_point.as_deref()) });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.git_busy = false;
                match res {
                    Ok(msg) => {
                        view.status_msg = Some((false, msg.into()));
                        view.git_diff_cache.clear();
                        view.refresh_git_status_async(cx);
                        view.check_external_file_changes(window.is_window_active(), window, cx);
                        view.refresh_tree(cx);
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn run_git_checkout_detached(
        &mut self,
        target: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        let trimmed = target.trim().to_string();
        if trimmed.is_empty() {
            self.status_msg = Some((true, "Hedef ref veya commit boş olamaz.".into()));
            cx.notify();
            return;
        }
        if self.git_busy {
            return;
        }
        self.git_busy = true;
        self.status_msg = Some((false, format!("Detached checkout: {}...", trimmed).into()));
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { zez::git_checkout_detached(&root, &trimmed) });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.git_busy = false;
                match res {
                    Ok(msg) => {
                        view.status_msg = Some((false, msg.into()));
                        view.git_diff_cache.clear();
                        view.refresh_git_status_async(cx);
                        view.check_external_file_changes(window.is_window_active(), window, cx);
                        view.refresh_tree(cx);
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn submit_git_branch_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.filtered_git_refs(cx);
        if let Some(item) = items
            .get(self.git_branch_selected)
            .or_else(|| items.first())
            .cloned()
        {
            self.run_git_branch_checkout(item, window, cx);
        } else {
            let typed = self.modal_input.read(cx).value().trim().to_string();
            if !typed.is_empty() && !self.git_branch_pick_base {
                self.run_git_create_branch(typed, None, window, cx);
            }
        }
    }

    pub(crate) fn render_git_branch_picker_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let primary = cx.theme().primary;
        let active_bg = cx.theme().list_active;
        let filtered = self.filtered_git_refs(cx);
        let total_items = filtered.len();

        let actions_section: Option<AnyElement> = if self.git_branch_pick_base {
            None
        } else {
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .pb_1p5()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        Button::new("ed-git-bp-new")
                            .cursor_pointer()
                            .ghost()
                            .w_full()
                            .h_auto()
                            .justify_start()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .w_full()
                                    .px_2()
                                    .py_1()
                                    .child(
                                        Icon::new(IconName::Plus).size(px(13.)).text_color(primary),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child("Yeni dal oluştur..."),
                                    ),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_git_create_branch_modal(None, window, cx);
                            })),
                    )
                    .child(
                        Button::new("ed-git-bp-new-from")
                            .cursor_pointer()
                            .ghost()
                            .w_full()
                            .h_auto()
                            .justify_start()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .w_full()
                                    .px_2()
                                    .py_1()
                                    .child(
                                        Icon::new(IconName::Plus).size(px(13.)).text_color(muted),
                                    )
                                    .child(div().text_xs().child("Şuradan yeni dal oluştur...")),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_git_branch_picker_modal(true, window, cx);
                            })),
                    )
                    .child(
                        Button::new("ed-git-bp-detached")
                            .cursor_pointer()
                            .ghost()
                            .w_full()
                            .h_auto()
                            .justify_start()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .w_full()
                                    .px_2()
                                    .py_1()
                                    .child(
                                        Icon::new(IconName::ArrowUpDown)
                                            .size(px(13.))
                                            .text_color(muted),
                                    )
                                    .child(div().text_xs().child("Detached checkout...")),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_git_checkout_detached_modal(window, cx);
                            })),
                    )
                    .into_any_element(),
            )
        };

        let list_items: Vec<AnyElement> = if self.git_refs_loading && filtered.is_empty() {
            vec![div()
                .p_3()
                .text_xs()
                .text_color(muted)
                .child("Dallar yükleniyor...")
                .into_any_element()]
        } else if filtered.is_empty() {
            vec![div()
                .p_3()
                .text_xs()
                .text_color(muted)
                .child("Eşleşen dal veya etiket bulunamadı.")
                .into_any_element()]
        } else {
            filtered
                .into_iter()
                .enumerate()
                .map(|(i, item)| {
                    let is_sel = i == self.git_branch_selected;
                    let (icon_name, group_label) = match item.kind {
                        zez::GitRefKind::LocalBranch => (IconName::GitBranch, "dallar"),
                        zez::GitRefKind::RemoteBranch => (IconName::Globe, "uzak dallar"),
                        zez::GitRefKind::Tag => (IconName::Link, "etiketler"),
                    };
                    let mut meta_parts = Vec::new();
                    if !item.author.is_empty() {
                        meta_parts.push(item.author.clone());
                    }
                    if !item.short_hash.is_empty() {
                        meta_parts.push(item.short_hash.clone());
                    }
                    if !item.subject.is_empty() {
                        meta_parts.push(item.subject.clone());
                    }
                    let meta_line = meta_parts.join(" • ");
                    let name_label = item.name.clone();
                    let rel_time = item.rel_time.clone();
                    let is_current = item.is_current;
                    let item_click = item;

                    Button::new(SharedString::from(format!("ed-git-bp-item-{}", i)))
                        .cursor_pointer()
                        .ghost()
                        .w_full()
                        .h_auto()
                        .justify_start()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .w_full()
                                .px_2()
                                .py_1p5()
                                .rounded_sm()
                                .when(is_sel, |d| d.bg(active_bg))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .min_w_0()
                                                .child(
                                                    Icon::new(icon_name)
                                                        .size(px(13.))
                                                        .flex_none()
                                                        .text_color(if is_current {
                                                            primary
                                                        } else {
                                                            muted
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .truncate()
                                                        .child(name_label),
                                                )
                                                .when(is_current, |d| {
                                                    d.child(
                                                        Icon::new(IconName::Check)
                                                            .size(px(11.))
                                                            .flex_none()
                                                            .text_color(primary),
                                                    )
                                                })
                                                .when(!rel_time.is_empty(), |d| {
                                                    d.child(
                                                        div()
                                                            .text_size(px(11.))
                                                            .text_color(muted)
                                                            .flex_none()
                                                            .child(rel_time),
                                                    )
                                                }),
                                        )
                                        .when(!meta_line.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .pl_5()
                                                    .text_size(px(11.))
                                                    .text_color(muted)
                                                    .truncate()
                                                    .child(meta_line),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .text_size(px(10.))
                                        .text_color(muted)
                                        .child(group_label),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.run_git_branch_checkout(item_click.clone(), window, cx);
                        }))
                        .into_any_element()
                })
                .collect()
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                match ev.keystroke.key.as_str() {
                    "down" if total_items > 0 => {
                        this.git_branch_selected = (this.git_branch_selected + 1) % total_items;
                        cx.notify();
                    }
                    "up" if total_items > 0 => {
                        this.git_branch_selected = this
                            .git_branch_selected
                            .checked_sub(1)
                            .unwrap_or(total_items - 1);
                        cx.notify();
                    }
                    _ => {}
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_sm().font_weight(FontWeight::BOLD).child(
                        if self.git_branch_pick_base {
                            "Başlangıç dalı / etiketi seçin"
                        } else {
                            "Dal veya etiket seçin"
                        },
                    ))
                    .child(
                        Button::new("ed-git-bp-close")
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
            .children(actions_section)
            .child(
                div()
                    .max_h(px(340.))
                    .overflow_y_scrollbar()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(list_items),
            )
            .into_any_element()
    }

    pub(crate) fn render_git_create_branch_modal(
        &self,
        start_point: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let subtitle = match &start_point {
            Some(sp) => format!(
                "'{}' üzerinden yeni bir yerel dal oluşturulup geçilecek.",
                sp
            ),
            None => "Mevcut HEAD üzerinden yeni bir yerel dal oluşturulup geçilecek.".to_string(),
        };
        let sp_confirm = start_point;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child("Yeni dal oluştur"),
            )
            .child(div().text_xs().text_color(muted).child(subtitle))
            .child(Input::new(&self.modal_input).small())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("ed-git-cb-cancel")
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
                        Button::new("ed-git-cb-ok")
                            .cursor_pointer()
                            .primary()
                            .small()
                            .label("Oluştur")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let name = this.modal_input.read(cx).value().to_string();
                                this.modal = None;
                                this.run_git_create_branch(name, sp_confirm.clone(), window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_git_checkout_detached_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child("Detached checkout"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Geçmek istediğiniz commit hash, etiket veya ref adını girin."),
            )
            .child(Input::new(&self.modal_input).small())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("ed-git-dt-cancel")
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
                        Button::new("ed-git-dt-ok")
                            .cursor_pointer()
                            .primary()
                            .small()
                            .label("Geç")
                            .on_click(cx.listener(|this, _, window, cx| {
                                let target = this.modal_input.read(cx).value().to_string();
                                this.modal = None;
                                this.run_git_checkout_detached(target, window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}
