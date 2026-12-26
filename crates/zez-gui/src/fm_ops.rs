//! Dosya Yöneticisi arka plan dosya işlemleri ve sürükle-bırak işleyicileri.

use super::*;

impl FileManagerWindowView {
    pub(super) fn copy_selected(&mut self, op: FileManagerClipboardOp, cx: &mut Context<Self>) {
        if self.selected_paths.is_empty() {
            return;
        }
        let count = self.selected_paths.len();
        let cb = FileManagerClipboard {
            op,
            paths: self.selected_paths.clone(),
        };
        self.clipboard = Some(cb.clone());
        set_shared_fm_clipboard(Some(cb));
        self.last_clip_epoch = SHARED_FM_CLIP_EPOCH.load(Ordering::Relaxed);
        self.status_message = Some(match (self.lang, op) {
            (Lang::En, FileManagerClipboardOp::Copy) => {
                format!("Copied {} item(s) to clipboard.", count)
            }
            (Lang::En, FileManagerClipboardOp::Cut) => {
                format!("Cut {} item(s) to clipboard.", count)
            }
            (Lang::Tr, FileManagerClipboardOp::Copy) => {
                format!("{} öğe panoya kopyalandı.", count)
            }
            (Lang::Tr, FileManagerClipboardOp::Cut) => {
                format!("{} öğe kesildi.", count)
            }
        });
        cx.notify();
    }

    pub(super) fn copy_paths_to_system_clipboard(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<String> = if self.selected_paths.is_empty() {
            vec![self.current_dir.display().to_string()]
        } else {
            self.selected_paths
                .iter()
                .map(|p| p.display().to_string())
                .collect()
        };
        cx.write_to_clipboard(ClipboardItem::new_string(targets.join("\n")));
        self.status_message = Some(if self.lang == Lang::En {
            format!("Copied {} path(s).", targets.len())
        } else {
            format!("{} yol panoya kopyalandı.", targets.len())
        });
        cx.notify();
    }

    pub(super) fn duplicate_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected_paths.is_empty() {
            return;
        }
        let targets = self.selected_paths.clone();
        self.status_message = Some(if self.lang == Lang::En {
            "Duplicating…".to_string()
        } else {
            "Kopyası oluşturuluyor…".to_string()
        });
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = duplicate_file_manager_entries(&targets);
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let res = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(20))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| match res {
                Ok(created) => {
                    let count = created.len();
                    view.selected_paths = created;
                    view.error = None;
                    view.status_message = Some(if view.lang == Lang::En {
                        format!("Duplicated {} item(s).", count)
                    } else {
                        format!("{} öğenin kopyası oluşturuldu.", count)
                    });
                    view.notify_fs_changed(None);
                    view.refresh_entries(cx);
                }
                Err(e) => {
                    view.error = Some(e.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn archive_selected(&mut self, cx: &mut Context<Self>) {
        let Some(src) = self.selected_paths.first().cloned() else {
            return;
        };
        let src_name = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "arsiv".to_string());
        let dst = zez::unique_destination_path(&self.current_dir, &format!("{}.zip", src_name));
        let src_s = src.to_string_lossy().into_owned();
        let dst_s = dst.to_string_lossy().into_owned();
        self.status_message = Some(if self.lang == Lang::En {
            "Creating archive…".to_string()
        } else {
            "Arşiv oluşturuluyor…".to_string()
        });
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = run_archive(ArchiveAction::Create, &src_s, &dst_s);
            let _ = tx.send((dst, res));
        });

        cx.spawn(async move |this, cx| {
            let (dst, res) = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(20))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(_) => {
                        view.selected_paths = vec![dst.clone()];
                        view.error = None;
                        view.status_message = Some(if view.lang == Lang::En {
                            format!(
                                "Archive created: {}",
                                dst.file_name().unwrap_or_default().to_string_lossy()
                            )
                        } else {
                            format!(
                                "Arşiv oluşturuldu: {}",
                                dst.file_name().unwrap_or_default().to_string_lossy()
                            )
                        });
                        view.notify_fs_changed(dst.parent().map(Path::to_path_buf));
                        view.refresh_entries(cx);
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

    pub(super) fn extract_selected(&mut self, cx: &mut Context<Self>) {
        let Some(src) = self.selected_paths.first().cloned() else {
            return;
        };
        if !is_zip_archive(&src) {
            return;
        }
        let stem = src
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "extracted".to_string());
        let dst = zez::unique_destination_path(&self.current_dir, &stem);
        let src_s = src.to_string_lossy().into_owned();
        let dst_s = dst.to_string_lossy().into_owned();
        self.status_message = Some(if self.lang == Lang::En {
            "Extracting archive…".to_string()
        } else {
            "Arşiv çıkarılıyor…".to_string()
        });
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = run_archive(ArchiveAction::Extract, &src_s, &dst_s);
            let _ = tx.send((dst, res));
        });

        cx.spawn(async move |this, cx| {
            let (dst, res) = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(20))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(_) => {
                        view.selected_paths = vec![dst.clone()];
                        view.error = None;
                        view.status_message = Some(if view.lang == Lang::En {
                            format!(
                                "Extracted to: {}",
                                dst.file_name().unwrap_or_default().to_string_lossy()
                            )
                        } else {
                            format!(
                                "Çıkarıldı: {}",
                                dst.file_name().unwrap_or_default().to_string_lossy()
                            )
                        });
                        view.notify_fs_changed(dst.parent().map(Path::to_path_buf));
                        view.refresh_entries(cx);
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

    pub(super) fn paste(&mut self, cx: &mut Context<Self>) {
        let target_dir = self.current_dir.clone();
        self.paste_into(target_dir, cx);
    }

    pub(super) fn paste_into(&mut self, target_dir: PathBuf, cx: &mut Context<Self>) {
        let Some(cb) = self.clipboard.clone().or_else(shared_fm_clipboard) else {
            return;
        };
        let is_cut = cb.op == FileManagerClipboardOp::Cut;
        self.status_message = Some(if self.lang == Lang::En {
            if is_cut {
                "Moving…".to_string()
            } else {
                "Pasting…".to_string()
            }
        } else if is_cut {
            "Taşınıyor…".to_string()
        } else {
            "Yapıştırılıyor…".to_string()
        });
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = paste_file_manager_entries(&cb, &target_dir);
            let _ = tx.send((target_dir, res));
        });

        cx.spawn(async move |this, cx| {
            let (target_dir, res) = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(20))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| match res {
                Ok(created) => {
                    let count = created.len();
                    if is_cut {
                        view.clipboard = None;
                        set_shared_fm_clipboard(None);
                        view.last_clip_epoch = SHARED_FM_CLIP_EPOCH.load(Ordering::Relaxed);
                    }
                    if view.current_dir == target_dir {
                        view.selected_paths = created;
                    }
                    view.error = None;
                    view.status_message = Some(if view.lang == Lang::En {
                        format!("Pasted {} item(s).", count)
                    } else {
                        format!("{} öğe yapıştırıldı.", count)
                    });
                    view.notify_fs_changed(if is_cut { None } else { Some(target_dir) });
                    view.refresh_entries(cx);
                }
                Err(e) => {
                    view.error = Some(e.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn start_new_item(
        &mut self,
        kind: FileManagerNewKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing_address = false;
        self.rename_target = None;
        self.confirm_delete.clear();
        self.new_item_kind = Some(kind);
        self.new_item_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn confirm_new_item(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.new_item_kind else {
            return;
        };
        let raw = self.new_item_input.read(cx).value().to_string();
        let name = match validate_entry_name(raw.trim()) {
            Ok(n) => n.to_string(),
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let target = self.current_dir.join(&name);
        let res = match kind {
            FileManagerNewKind::Folder => create_editor_dir(&target),
            FileManagerNewKind::File => create_editor_file(&target),
        };
        match res {
            Ok(()) => {
                self.new_item_kind = None;
                self.selected_paths = vec![target];
                self.error = None;
                self.status_message = Some(if self.lang == Lang::En {
                    format!("Created: {}", name)
                } else {
                    format!("Oluşturuldu: {}", name)
                });
                self.notify_fs_changed(Some(self.current_dir.clone()));
                self.refresh_entries(cx);
            }
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    pub(super) fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.selected_paths.first().cloned() else {
            return;
        };
        let current_name = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.editing_address = false;
        self.new_item_kind = None;
        self.confirm_delete.clear();
        self.rename_target = Some(target);
        self.rename_input.update(cx, |state, cx| {
            state.set_value(current_name, window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn confirm_rename(&mut self, cx: &mut Context<Self>) {
        let Some(from) = self.rename_target.clone() else {
            return;
        };
        let raw = self.rename_input.read(cx).value().to_string();
        let new_name = match validate_entry_name(raw.trim()) {
            Ok(n) => n.to_string(),
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let Some(parent) = from.parent() else {
            return;
        };
        let to = parent.join(&new_name);
        if to == from {
            self.rename_target = None;
            cx.notify();
            return;
        }
        match rename_editor_entry(&from, &to) {
            Ok(()) => {
                self.rename_target = None;
                self.selected_paths = vec![to];
                self.error = None;
                self.status_message = Some(if self.lang == Lang::En {
                    format!("Renamed to: {}", new_name)
                } else {
                    format!("Yeniden adlandırıldı: {}", new_name)
                });
                self.notify_fs_changed(Some(parent.to_path_buf()));
                self.refresh_entries(cx);
            }
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    pub(super) fn request_delete(&mut self, cx: &mut Context<Self>) {
        if self.selected_paths.is_empty() {
            return;
        }
        self.new_item_kind = None;
        self.rename_target = None;
        self.confirm_delete = self.selected_paths.clone();
        cx.notify();
    }

    pub(super) fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        let targets = std::mem::take(&mut self.confirm_delete);
        if targets.is_empty() {
            return;
        }
        self.status_message = Some(if self.lang == Lang::En {
            "Deleting…".to_string()
        } else {
            "Siliniyor…".to_string()
        });
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut deleted = 0usize;
            let mut last_err = None;
            for target in &targets {
                match delete_editor_entry(target) {
                    Ok(()) => deleted += 1,
                    Err(e) => last_err = Some(e.to_string()),
                }
            }
            let _ = tx.send((deleted, last_err));
        });

        cx.spawn(async move |this, cx| {
            let (deleted, last_err) = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(20))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| {
                if let Some(err) = last_err {
                    view.error = Some(err);
                }
                if deleted > 0 {
                    view.status_message = Some(if view.lang == Lang::En {
                        format!("Deleted {} item(s).", deleted)
                    } else {
                        format!("{} öğe silindi.", deleted)
                    });
                    view.selected_paths.clear();
                    view.notify_fs_changed(None);
                    view.refresh_entries(cx);
                    if view.info_open {
                        view.refresh_inspector(cx);
                    }
                } else {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn handle_internal_drop(
        &mut self,
        sources: Vec<PathBuf>,
        target_dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _ = take_shared_fm_active_drag();
        let self_id = window.window_handle().window_id();
        // Kendi entity'si zaten borrow edilmiş olduğundan doğrudan temizle (re-entrant update panik önleme).
        if self.cross_drag_preview.take().is_some() {
            cx.notify();
        }
        clear_cross_window_drag_previews(Some(self_id), cx);
        let mods = window.modifiers();
        let op = if mods.alt {
            FmDropOp::Shortcut
        } else if mods.control || mods.platform {
            FmDropOp::Copy
        } else {
            FmDropOp::Move
        };
        self.handle_internal_drop_with_op(sources, target_dir, op, cx);
    }

    pub(super) fn handle_internal_drop_with_op(
        &mut self,
        sources: Vec<PathBuf>,
        target_dir: PathBuf,
        drop_op: FmDropOp,
        cx: &mut Context<Self>,
    ) {
        if sources.is_empty() || !target_dir.is_dir() {
            return;
        }
        // Taşıma işleminde tüm öğeler zaten hedef klasördeyse sessizce yoksay.
        if drop_op == FmDropOp::Move
            && sources
                .iter()
                .all(|src| src.parent().is_some_and(|p| p == target_dir))
        {
            return;
        }
        if drop_op == FmDropOp::Shortcut {
            self.status_message = Some(if self.lang == Lang::En {
                "Creating shortcut(s)…".to_string()
            } else {
                "Kısayol oluşturuluyor…".to_string()
            });
            cx.notify();

            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut created = Vec::new();
                let mut last_err = None;
                for src in &sources {
                    match create_file_manager_shortcut(src, &target_dir) {
                        Ok(p) => created.push(p),
                        Err(e) => last_err = Some(e.to_string()),
                    }
                }
                let _ = tx.send((target_dir, created, last_err));
            });

            cx.spawn(async move |this, cx| {
                let (target_dir, created, last_err) = loop {
                    match rx.try_recv() {
                        Ok(r) => break r,
                        Err(std::sync::mpsc::TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(20))
                                .await;
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                    }
                };
                let _ = this.update(cx, |view, cx| {
                    if let Some(err) = last_err {
                        view.error = Some(err);
                    }
                    if !created.is_empty() {
                        let n = created.len();
                        view.status_message = Some(if view.lang == Lang::En {
                            format!("Created {} shortcut(s) in {}.", n, target_dir.display())
                        } else {
                            format!("{} kısayol oluşturuldu: {}", n, target_dir.display())
                        });
                        if target_dir == view.current_dir {
                            view.selected_paths = created;
                        }
                        view.notify_fs_changed(Some(target_dir));
                        view.refresh_entries(cx);
                    } else {
                        cx.notify();
                    }
                });
            })
            .detach();
            return;
        }

        let op = if drop_op == FmDropOp::Copy {
            FileManagerClipboardOp::Copy
        } else {
            FileManagerClipboardOp::Cut
        };
        let cb = FileManagerClipboard { op, paths: sources };
        self.status_message = Some(match (self.lang, op) {
            (Lang::En, FileManagerClipboardOp::Copy) => "Copying…".to_string(),
            (Lang::En, FileManagerClipboardOp::Cut) => "Moving…".to_string(),
            (Lang::Tr, FileManagerClipboardOp::Copy) => "Kopyalanıyor…".to_string(),
            (Lang::Tr, FileManagerClipboardOp::Cut) => "Taşınıyor…".to_string(),
        });
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = paste_file_manager_entries(&cb, &target_dir);
            let _ = tx.send((target_dir, op, res));
        });

        cx.spawn(async move |this, cx| {
            let (target_dir, op, res) = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(20))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| match res {
                Ok(created) => {
                    let n = created.len();
                    view.error = None;
                    view.status_message = Some(match (view.lang, op) {
                        (Lang::En, FileManagerClipboardOp::Copy) => {
                            format!("Copied {} item(s) to {}.", n, target_dir.display())
                        }
                        (Lang::En, FileManagerClipboardOp::Cut) => {
                            format!("Moved {} item(s) to {}.", n, target_dir.display())
                        }
                        (Lang::Tr, FileManagerClipboardOp::Copy) => {
                            format!("{} öğe kopyalandı → {}", n, target_dir.display())
                        }
                        (Lang::Tr, FileManagerClipboardOp::Cut) => {
                            format!("{} öğe taşındı → {}", n, target_dir.display())
                        }
                    });
                    view.notify_fs_changed(if op == FileManagerClipboardOp::Cut {
                        None
                    } else {
                        Some(target_dir)
                    });
                    view.refresh_entries(cx);
                }
                Err(e) => {
                    view.error = Some(e.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn handle_external_drop(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let cb = FileManagerClipboard {
            op: FileManagerClipboardOp::Copy,
            paths: paths.to_vec(),
        };
        let target_dir = self.current_dir.clone();
        self.status_message = Some(if self.lang == Lang::En {
            "Copying dropped item(s)…".to_string()
        } else {
            "Bırakılan öğeler kopyalanıyor…".to_string()
        });
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = paste_file_manager_entries(&cb, &target_dir);
            let _ = tx.send((target_dir, res));
        });

        cx.spawn(async move |this, cx| {
            let (target_dir, res) = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(20))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| match res {
                Ok(created) => {
                    let n = created.len();
                    if view.current_dir == target_dir {
                        view.selected_paths = created;
                    }
                    view.error = None;
                    view.status_message = Some(if view.lang == Lang::En {
                        format!("Copied {} dropped item(s).", n)
                    } else {
                        format!("Bırakılan {} öğe kopyalandı.", n)
                    });
                    view.notify_fs_changed(Some(target_dir));
                    view.refresh_entries(cx);
                }
                Err(e) => {
                    view.error = Some(e.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn create_shortcut_for_target(&mut self, target: PathBuf, cx: &mut Context<Self>) {
        let dir = self.current_dir.clone();
        self.status_message = Some(if self.lang == Lang::En {
            "Creating shortcut…".to_string()
        } else {
            "Kısayol oluşturuluyor…".to_string()
        });
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = create_file_manager_shortcut(&target, &dir);
            let _ = tx.send((dir, res));
        });

        cx.spawn(async move |this, cx| {
            let (dir, res) = loop {
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(20))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |view, cx| match res {
                Ok(lnk) => {
                    if view.current_dir == dir {
                        view.selected_paths = vec![lnk.clone()];
                    }
                    view.error = None;
                    view.status_message = Some(if view.lang == Lang::En {
                        format!(
                            "Shortcut created: {}",
                            lnk.file_name().unwrap_or_default().to_string_lossy()
                        )
                    } else {
                        format!(
                            "Kısayol oluşturuldu: {}",
                            lnk.file_name().unwrap_or_default().to_string_lossy()
                        )
                    });
                    view.notify_fs_changed(Some(dir));
                    view.refresh_entries(cx);
                }
                Err(e) => {
                    view.error = Some(e.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn make_drag_payload(&self, entry: &FileManagerEntry) -> FileManagerDragPayload {
        let paths = if self.selected_paths.contains(&entry.path) {
            self.selected_paths.clone()
        } else {
            vec![entry.path.clone()]
        };
        let count = paths.len();
        let label = if count == 1 {
            entry.name.clone()
        } else if self.lang == Lang::En {
            format!("{} items", count)
        } else {
            format!("{} öğe", count)
        };
        let icon_svg = self
            .icon_theme
            .as_ref()
            .and_then(|t| t.resolve_icon(&entry.name, entry.is_dir, false, self.dark_mode))
            .map(Path::to_path_buf);
        FileManagerDragPayload {
            paths,
            label,
            icon_svg,
            is_dir: entry.is_dir,
            count,
        }
    }
}
