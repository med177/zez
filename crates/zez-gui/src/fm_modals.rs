//! Dosya Yöneticisi onay, ayarlar (kısayollar) ve sağ tık bağlam menüleri.

use super::*;

impl FileManagerWindowView {
    pub(super) fn render_delete_confirm_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_en = self.lang == Lang::En;
        let bg = cx.theme().popover;
        let border = cx.theme().border;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;

        let count = self.confirm_delete.len();
        let desc = if count == 1 {
            let name = self.confirm_delete[0]
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if is_en {
                format!("Permanently delete \"{}\"?", name)
            } else {
                format!("\"{}\" kalıcı olarak silinsin mi?", name)
            }
        } else if is_en {
            format!("Permanently delete {} selected items?", count)
        } else {
            format!("Seçili {} öğe kalıcı olarak silinsin mi?", count)
        };

        div()
            .id("fm-del-backdrop")
            .absolute()
            .inset_0()
            .bg(gpui::black().opacity(0.45))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.confirm_delete.clear();
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                }),
            )
            .child(
                div()
                    .w(px(420.))
                    .max_w(relative(0.9))
                    .rounded_lg()
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(Icon::new(IconName::Trash).size(px(20.)).text_color(danger))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(fg)
                                    .child(if is_en {
                                        "Confirm Delete"
                                    } else {
                                        "Silme Onayı"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(fg)
                            .whitespace_normal()
                            .child(desc),
                    )
                    .child(div().text_xs().text_color(muted).child(if is_en {
                        "This action cannot be undone. Press Enter to confirm or Esc to cancel."
                    } else {
                        "Bu işlem geri alınamaz. Onaylamak için Enter, iptal için Esc tuşuna basın."
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                Button::new("fm-del-no")
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label(if is_en { "No (Esc)" } else { "Hayır (Esc)" })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.confirm_delete.clear();
                                        this.focus_handle.focus(window, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("fm-del-yes")
                                    .cursor_pointer()
                                    .danger()
                                    .small()
                                    .icon(IconName::Trash)
                                    .label(if is_en {
                                        "Yes, Delete (Enter)"
                                    } else {
                                        "Evet, Sil (Enter)"
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.confirm_delete(cx);
                                        this.focus_handle.focus(window, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_settings_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_en = self.lang == Lang::En;
        let bg = cx.theme().popover;
        let border = cx.theme().border;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;

        let mut rows: Vec<AnyElement> = Vec::new();
        for cmd in all_fm_commands() {
            let title = if is_en { cmd.title_en } else { cmd.title_tr };
            let cat = if is_en {
                cmd.category_en
            } else {
                cmd.category_tr
            };
            let current = self
                .keybindings
                .get(cmd.id)
                .map(String::as_str)
                .unwrap_or(cmd.default_key);
            let is_rec = self.recording_cmd.as_deref() == Some(cmd.id);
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
                format_keystroke_display(current)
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
                                Button::new(SharedString::from(format!("fm-m-rec-{}", cmd.id)))
                                    .cursor_pointer()
                                    .when(is_rec, |b| b.primary())
                                    .when(!is_rec, |b| b.outline())
                                    .xsmall()
                                    .label(display_key)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.recording_cmd = Some(cmd_id_rec.clone());
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("fm-m-rst-{}", cmd.id)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Undo2)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.keybindings
                                            .insert(cmd_id_rst.clone(), def_key.clone());
                                        let overrides =
                                            diff_fm_keybindings_from_defaults(&this.keybindings);
                                        let _ = save_fm_keybindings(&overrides);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element(),
            );
        }

        div()
            .id("fm-settings-backdrop")
            .absolute()
            .inset_0()
            .bg(gpui::black().opacity(0.45))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.settings_open = false;
                this.recording_cmd = None;
                cx.notify();
            }))
            .child(
                div()
                    .w(px(620.))
                    .max_w(relative(0.92))
                    .h(px(520.))
                    .max_h(relative(0.86))
                    .rounded_lg()
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_4()
                            .py_2p5()
                            .border_b_1()
                            .border_color(border)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Icon::new(IconName::Braces).size(px(16.)).text_color(primary))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(fg)
                                            .child(if is_en {
                                                "File Manager Settings & Shortcuts"
                                            } else {
                                                "Dosya Yöneticisi Ayarları & Kısayolları"
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        Button::new("fm-m-reset-all")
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
                                                this.keybindings = fm_default_keybindings_map();
                                                let _ = save_fm_keybindings(&[]);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("fm-m-close")
                                            .cursor_pointer()
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.settings_open = false;
                                                this.recording_cmd = None;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px_4()
                            .py_1p5()
                            .border_b_1()
                            .border_color(border.opacity(0.6))
                            .text_xs()
                            .text_color(muted)
                            .child(format!(
                                "{} · {}",
                                if is_en {
                                    "Click a shortcut to rebind (Esc cancels, Backspace clears)"
                                } else {
                                    "Değiştirmek için kısayola tıklayın (Esc iptal, Backspace temizler)"
                                },
                                zez_fm_keybindings_path().display()
                            )),
                    )
                    .child(
                        div()
                            .id("fm-settings-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scrollbar()
                            .children(rows),
                    )
                    .when(self.recording_cmd.is_some(), |d| {
                        d.child(
                            div()
                                .flex_none()
                                .px_4()
                                .py_1p5()
                                .bg(primary.opacity(0.14))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(fg)
                                .child(if is_en {
                                    "Listening for key combination…"
                                } else {
                                    "Yeni kısayol tuş kombinasyonu bekleniyor…"
                                }),
                        )
                    }),
            )
            .into_any_element()
    }

    pub(super) fn render_context_menu(
        &self,
        menu: &FileManagerContextMenu,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_en = self.lang == Lang::En;
        let bg = cx.theme().popover;
        let border = cx.theme().border;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let hover_bg = cx.theme().list_hover;
        let has_cb = self.clipboard.is_some() || shared_fm_clipboard().is_some();

        let item =
            |id: &'static str,
             icon: IconName,
             label: String,
             disabled: bool,
             on_click: Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>| {
                div()
                    .id(id)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(22.))
                    .px_2p5()
                    .rounded_sm()
                    .text_xs()
                    .text_color(if disabled { muted.opacity(0.6) } else { fg })
                    .when(!disabled, move |d| d.hover(move |s| s.bg(hover_bg)))
                    .when(!disabled, |d| d.on_click(on_click))
                    .child(Icon::new(icon).size(px(13.)).text_color(muted))
                    .child(label)
            };

        let vp = window.viewport_size();
        let vw = vp.width.as_f32();
        let vh = vp.height.as_f32();
        let menu_w = 224.0_f32;
        let is_empty_space = menu.target.is_none();
        let menu_h = if is_empty_space { 172.0_f32 } else { 360.0_f32 };
        let raw_x = menu.pos.x.as_f32();
        let raw_y = menu.pos.y.as_f32();
        let x = if raw_x + menu_w > vw - 8.0 {
            (vw - menu_w - 8.0).max(8.0)
        } else {
            raw_x.max(8.0)
        };
        let y = if raw_y + menu_h > vh - 8.0 {
            if raw_y - menu_h >= 8.0 {
                raw_y - menu_h
            } else {
                (vh - menu_h - 8.0).max(8.0)
            }
        } else {
            raw_y.max(8.0)
        };
        let left = px(x);
        let top = px(y);

        // Dosya listesinin boş alanına sağ tıklandıysa sade Explorer menüsü göster.
        let Some(target) = menu.target.clone() else {
            let cur_dir = self.current_dir.clone();
            let cur_dir_term = cur_dir.clone();
            let cur_dir_rev = cur_dir.clone();
            return div()
                .id("fm-ctx-backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .id("fm-ctx-card")
                        .absolute()
                        .left(left)
                        .top(top)
                        .w(px(menu_w))
                        .p_1()
                        .rounded_md()
                        .border_1()
                        .border_color(border)
                        .bg(bg)
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(item(
                            "fm-ctx-bg-paste",
                            IconName::ClipboardCopy,
                            if is_en {
                                "Paste (Ctrl+V)"
                            } else {
                                "Yapıştır (Ctrl+V)"
                            }
                            .to_string(),
                            !has_cb,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.paste_into(cur_dir.clone(), cx);
                            })),
                        ))
                        .child(div().h(px(1.)).my_0p5().bg(border))
                        .child(item(
                            "fm-ctx-bg-new-folder",
                            IconName::FolderPlus,
                            if is_en { "New Folder" } else { "Yeni Klasör" }.to_string(),
                            false,
                            Box::new(cx.listener(|this, _, window, cx| {
                                this.context_menu = None;
                                this.start_new_item(FileManagerNewKind::Folder, window, cx);
                            })),
                        ))
                        .child(item(
                            "fm-ctx-bg-new-file",
                            IconName::FilePlus,
                            if is_en { "New File" } else { "Yeni Dosya" }.to_string(),
                            false,
                            Box::new(cx.listener(|this, _, window, cx| {
                                this.context_menu = None;
                                this.start_new_item(FileManagerNewKind::File, window, cx);
                            })),
                        ))
                        .child(div().h(px(1.)).my_0p5().bg(border))
                        .child(item(
                            "fm-ctx-bg-refresh",
                            IconName::RefreshCw,
                            if is_en { "Refresh (F5)" } else { "Yenile (F5)" }.to_string(),
                            false,
                            Box::new(cx.listener(|this, _, _, cx| {
                                this.context_menu = None;
                                this.refresh_entries(cx);
                            })),
                        ))
                        .child(item(
                            "fm-ctx-bg-terminal",
                            IconName::SquareTerminal,
                            if is_en {
                                "Open in Terminal"
                            } else {
                                "Terminalde Aç"
                            }
                            .to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.open_terminal_at(&cur_dir_term, cx);
                            })),
                        ))
                        .child(item(
                            "fm-ctx-bg-reveal",
                            IconName::Search,
                            if is_en {
                                "Show in Explorer"
                            } else {
                                "Explorer'da Göster"
                            }
                            .to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                if let Err(e) = reveal_in_system_explorer(&cur_dir_rev) {
                                    this.error = Some(e.to_string());
                                    cx.notify();
                                }
                            })),
                        )),
                )
                .into_any_element();
        };

        let is_dir = menu.is_dir;
        let is_zip = is_zip_archive(&target);
        let paste_dir = if is_dir {
            target.clone()
        } else {
            self.current_dir.clone()
        };

        let t_open = target.clone();
        let t_copy = target.clone();
        let t_cut = target.clone();
        let t_dup = target.clone();
        let t_sc = target.clone();
        let t_ren = target.clone();
        let t_del = target.clone();
        let t_zip = target.clone();
        let t_cpath = target.clone();
        let t_rev = target.clone();
        let t_info = target.clone();

        div()
            .id("fm-ctx-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.context_menu = None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.context_menu = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("fm-ctx-card")
                    .absolute()
                    .left(left)
                    .top(top)
                    .w(px(menu_w))
                    .p_1()
                    .rounded_md()
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(item(
                        "fm-ctx-open",
                        if is_dir {
                            IconName::FolderOpen
                        } else {
                            IconName::ExternalLink
                        },
                        if is_dir {
                            if is_en {
                                "Open Folder"
                            } else {
                                "Klasörü Aç"
                            }
                        } else if is_en {
                            "Open"
                        } else {
                            "Aç"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, window, cx| {
                            this.context_menu = None;
                            this.open_entry(t_open.clone(), window, cx);
                        })),
                    ))
                    .child(div().h(px(1.)).my_0p5().bg(border))
                    .child(item(
                        "fm-ctx-copy",
                        IconName::Copy,
                        if is_en {
                            "Copy (Ctrl+C)"
                        } else {
                            "Kopyala (Ctrl+C)"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            if !this.selected_paths.contains(&t_copy) {
                                this.selected_paths = vec![t_copy.clone()];
                            }
                            this.copy_selected(FileManagerClipboardOp::Copy, cx);
                        })),
                    ))
                    .child(item(
                        "fm-ctx-cut",
                        IconName::Scissors,
                        if is_en {
                            "Cut (Ctrl+X)"
                        } else {
                            "Kes (Ctrl+X)"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            if !this.selected_paths.contains(&t_cut) {
                                this.selected_paths = vec![t_cut.clone()];
                            }
                            this.copy_selected(FileManagerClipboardOp::Cut, cx);
                        })),
                    ))
                    .child(item(
                        "fm-ctx-paste",
                        IconName::ClipboardCopy,
                        if is_dir {
                            if is_en {
                                "Paste Into Folder"
                            } else {
                                "Klasöre Yapıştır"
                            }
                        } else if is_en {
                            "Paste (Ctrl+V)"
                        } else {
                            "Yapıştır (Ctrl+V)"
                        }
                        .to_string(),
                        !has_cb,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            this.paste_into(paste_dir.clone(), cx);
                        })),
                    ))
                    .child(item(
                        "fm-ctx-dup",
                        IconName::CopyPlus,
                        if is_en {
                            "Duplicate (Ctrl+D)"
                        } else {
                            "Kopyasını Oluştur (Ctrl+D)"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            if !this.selected_paths.contains(&t_dup) {
                                this.selected_paths = vec![t_dup.clone()];
                            }
                            this.duplicate_selected(cx);
                        })),
                    ))
                    .child(item(
                        "fm-ctx-shortcut",
                        IconName::Link,
                        if is_en {
                            "Create Shortcut"
                        } else {
                            "Kısayol Oluştur"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            this.create_shortcut_for_target(t_sc.clone(), cx);
                        })),
                    ))
                    .child(div().h(px(1.)).my_0p5().bg(border))
                    .child(item(
                        "fm-ctx-rename",
                        IconName::Pencil,
                        if is_en {
                            "Rename (F2)"
                        } else {
                            "Yeniden Adlandır (F2)"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, window, cx| {
                            this.context_menu = None;
                            this.selected_paths = vec![t_ren.clone()];
                            this.start_rename(window, cx);
                        })),
                    ))
                    .child(item(
                        "fm-ctx-delete",
                        IconName::Trash,
                        if is_en { "Delete (Del)" } else { "Sil (Del)" }.to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            if !this.selected_paths.contains(&t_del) {
                                this.selected_paths = vec![t_del.clone()];
                            }
                            this.request_delete(cx);
                        })),
                    ))
                    .child(div().h(px(1.)).my_0p5().bg(border))
                    .child(item(
                        "fm-ctx-zip",
                        IconName::Archive,
                        if is_zip {
                            if is_en {
                                "Extract ZIP Here"
                            } else {
                                "ZIP Buraya Çıkar"
                            }
                        } else if is_en {
                            "Compress to ZIP"
                        } else {
                            "ZIP Olarak Sıkıştır"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            this.selected_paths = vec![t_zip.clone()];
                            if is_zip {
                                this.extract_selected(cx);
                            } else {
                                this.archive_selected(cx);
                            }
                        })),
                    ))
                    .child(item(
                        "fm-ctx-path",
                        IconName::Copy,
                        if is_en {
                            "Copy Full Path"
                        } else {
                            "Tam Yolu Kopyala"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                t_cpath.display().to_string(),
                            ));
                            this.status_message = Some(if this.lang == Lang::En {
                                "Path copied.".to_string()
                            } else {
                                "Yol panoya kopyalandı.".to_string()
                            });
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "fm-ctx-editor",
                        IconName::Code,
                        if is_en {
                            "Open in Code Editor"
                        } else {
                            "Kod Editörüyle Aç"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener({
                            let t_ed = target.clone();
                            move |this, _, _, cx| {
                                this.context_menu = None;
                                this.open_in_code_editor(&t_ed, cx);
                            }
                        })),
                    ))
                    .child(item(
                        "fm-ctx-terminal",
                        IconName::SquareTerminal,
                        if is_en {
                            "Open in Terminal"
                        } else {
                            "Terminalde Aç"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener({
                            let t_term = target.clone();
                            move |this, _, _, cx| {
                                this.context_menu = None;
                                this.open_terminal_at(&t_term, cx);
                            }
                        })),
                    ))
                    .child(item(
                        "fm-ctx-reveal",
                        IconName::Search,
                        if is_en {
                            "Show in Explorer"
                        } else {
                            "Explorer'da Göster"
                        }
                        .to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            if let Err(e) = reveal_in_system_explorer(&t_rev) {
                                this.error = Some(e.to_string());
                                cx.notify();
                            }
                        })),
                    ))
                    .child(item(
                        "fm-ctx-info",
                        IconName::FileBadge,
                        if is_en { "Properties" } else { "Özellikler" }.to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            this.selected_paths = vec![t_info.clone()];
                            this.info_open = true;
                            this.refresh_inspector(cx);
                            cx.notify();
                        })),
                    )),
            )
            .into_any_element()
    }
}
