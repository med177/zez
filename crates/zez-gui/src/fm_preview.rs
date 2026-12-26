//! Dosya Yöneticisi ızgara küçük resim önizlemeleri ve sağ Özellikler (Inspector) paneli.

use super::*;

impl FileManagerWindowView {
    pub(super) fn schedule_grid_previews(&mut self, cx: &mut Context<Self>) {
        if self.view_mode != FileManagerViewMode::Grid {
            return;
        }
        const MAX_PDF_THUMBS_PER_BATCH: usize = 24;
        const MAX_LARGE_IMG_THUMBS_PER_BATCH: usize = 32;
        const LARGE_IMAGE_BYTES_THRESHOLD: u64 = 512 * 1024;
        let mut pdf_todo: Vec<PathBuf> = Vec::new();
        let mut img_todo: Vec<PathBuf> = Vec::new();
        let mut text_todo: Vec<PathBuf> = Vec::new();
        for entry in &self.entries {
            if entry.is_dir || self.thumb_loading.contains(&entry.path) {
                continue;
            }
            if is_pdf_ext(&entry.ext) && !self.thumb_images.contains_key(&entry.path) {
                // Yalnızca işlenecek ilk 24 PDF'i `thumb_loading` kümesine ekle.
                if pdf_todo.len() < MAX_PDF_THUMBS_PER_BATCH {
                    self.thumb_loading.insert(entry.path.clone());
                    pdf_todo.push(entry.path.clone());
                }
            } else if is_image_preview_ext(&entry.ext)
                && entry.size > LARGE_IMAGE_BYTES_THRESHOLD
                && !self.thumb_images.contains_key(&entry.path)
            {
                if img_todo.len() < MAX_LARGE_IMG_THUMBS_PER_BATCH {
                    self.thumb_loading.insert(entry.path.clone());
                    img_todo.push(entry.path.clone());
                }
            } else if is_text_preview_ext(&entry.ext)
                && !self.thumb_snippets.contains_key(&entry.path)
            {
                self.thumb_loading.insert(entry.path.clone());
                text_todo.push(entry.path.clone());
            }
        }
        if pdf_todo.is_empty() && img_todo.is_empty() && text_todo.is_empty() {
            return;
        }
        let gen = self.thumb_gen;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for p in text_todo {
                let snip = read_text_preview_snippet(&p);
                let _ = tx.send((p, None, snip));
            }
            for p in img_todo {
                let img = render_image_thumbnail_rgba(&p, 232, 148)
                    .ok()
                    .and_then(|(w, h, raw)| decode_rgba_to_bgra(w, h, raw));
                let _ = tx.send((p, img, None));
            }
            for p in pdf_todo {
                let img = render_pdf_page_png(&p, 0, 220)
                    .ok()
                    .and_then(|r| decode_png_to_bgra(&r.png_bytes));
                let _ = tx.send((p, img, None));
            }
        });

        cx.spawn(async move |this, cx| loop {
            let mut batch = Vec::new();
            let mut disconnected = false;
            loop {
                match rx.try_recv() {
                    Ok(item) => batch.push(item),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            if !batch.is_empty() {
                let keep_going = this
                    .update(cx, |view, cx| {
                        if view.thumb_gen != gen {
                            return false;
                        }
                        for (p, img_opt, snip_opt) in batch {
                            view.thumb_loading.remove(&p);
                            if let Some(im) = img_opt {
                                view.thumb_images.insert(p, im);
                            } else if let Some(sn) = snip_opt {
                                view.thumb_snippets.insert(p, sn);
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
            if disconnected {
                break;
            }
            cx.background_executor()
                .timer(std::time::Duration::from_millis(24))
                .await;
        })
        .detach();
    }

    pub(super) fn render_grid_preview(
        &self,
        entry: &FileManagerEntry,
        cx: &Context<Self>,
    ) -> AnyElement {
        let border = cx.theme().border;
        let bg = cx.theme().background;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let primary = cx.theme().primary;

        if !entry.is_dir {
            if is_image_preview_ext(&entry.ext) {
                if let Some(render_img) = self.thumb_images.get(&entry.path) {
                    return div()
                        .w(px(116.))
                        .h(px(74.))
                        .rounded_sm()
                        .overflow_hidden()
                        .border_1()
                        .border_color(border.opacity(0.6))
                        .bg(bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            img(ImageSource::Render(render_img.clone()))
                                .w(px(116.))
                                .h(px(74.))
                                .object_fit(ObjectFit::Contain),
                        )
                        .into_any_element();
                }
                if entry.size > 512 * 1024 {
                    return div()
                        .w(px(116.))
                        .h(px(74.))
                        .rounded_sm()
                        .border_1()
                        .border_color(border.opacity(0.6))
                        .bg(bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::Image).size(px(24.)).text_color(muted))
                        .into_any_element();
                }
                return div()
                    .w(px(116.))
                    .h(px(74.))
                    .rounded_sm()
                    .overflow_hidden()
                    .border_1()
                    .border_color(border.opacity(0.6))
                    .bg(bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        img(entry.path.clone())
                            .w(px(116.))
                            .h(px(74.))
                            .object_fit(ObjectFit::Contain),
                    )
                    .into_any_element();
            }
            if is_pdf_ext(&entry.ext) {
                if let Some(render_img) = self.thumb_images.get(&entry.path) {
                    return div()
                        .w(px(116.))
                        .h(px(74.))
                        .rounded_sm()
                        .overflow_hidden()
                        .border_1()
                        .border_color(border.opacity(0.6))
                        .bg(gpui::white())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            img(ImageSource::Render(render_img.clone()))
                                .w(px(116.))
                                .h(px(74.))
                                .object_fit(ObjectFit::Contain),
                        )
                        .into_any_element();
                }
                return div()
                    .w(px(116.))
                    .h(px(74.))
                    .rounded_sm()
                    .border_1()
                    .border_color(border.opacity(0.6))
                    .bg(bg)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        Icon::new(IconName::FileText)
                            .size(px(26.))
                            .text_color(primary),
                    )
                    .child(div().text_xs().text_color(muted).child("PDF"))
                    .into_any_element();
            }
            if is_video_ext(&entry.ext) {
                let tag = entry.ext.to_ascii_uppercase();
                return div()
                    .w(px(116.))
                    .h(px(74.))
                    .rounded_sm()
                    .border_1()
                    .border_color(border.opacity(0.7))
                    .bg(gpui::black().opacity(0.45))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        div()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded_full()
                            .bg(primary.opacity(0.9))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(IconName::Play)
                                    .size(px(14.))
                                    .text_color(cx.theme().primary_foreground),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(gpui::white().opacity(0.85))
                            .child(tag),
                    )
                    .into_any_element();
            }
            if is_text_preview_ext(&entry.ext) {
                if let Some(snippet) = self.thumb_snippets.get(&entry.path) {
                    return div()
                        .w(px(116.))
                        .h(px(74.))
                        .p_1p5()
                        .rounded_sm()
                        .overflow_hidden()
                        .border_1()
                        .border_color(border.opacity(0.6))
                        .bg(bg)
                        .text_size(px(9.0))
                        .line_height(px(11.5))
                        .text_color(fg.opacity(0.8))
                        .child(snippet.clone())
                        .into_any_element();
                }
            }
        }

        div()
            .w(px(116.))
            .h(px(74.))
            .flex()
            .items_center()
            .justify_center()
            .child(self.render_icon(entry, 42.0, cx))
            .into_any_element()
    }

    pub(super) fn render_icon(
        &self,
        entry: &FileManagerEntry,
        size: f32,
        cx: &Context<Self>,
    ) -> AnyElement {
        let primary = cx.theme().primary;
        let muted = cx.theme().muted_foreground;
        if let Some(svg_path) = self
            .icon_theme
            .as_ref()
            .and_then(|t| t.resolve_icon(&entry.name, entry.is_dir, false, self.dark_mode))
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

    pub(super) fn render_inspector(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_en = self.lang == Lang::En;
        let sidebar_bg = cx.theme().title_bar;
        let border = cx.theme().border;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;

        let kv = |label: &'static str, value: String| {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_xs().text_color(muted).child(label))
                .child(
                    div()
                        .text_xs()
                        .text_color(fg)
                        .font_weight(FontWeight::MEDIUM)
                        .child(value),
                )
        };

        let body: AnyElement = if self.info_loading {
            div()
                .text_xs()
                .text_color(muted)
                .child(if is_en {
                    "Inspecting…"
                } else {
                    "Hesaplanıyor…"
                })
                .into_any_element()
        } else if let Some(props) = &self.info_props {
            let size_label = if props.truncated {
                format!("≥ {}", format_bytes(props.total_size))
            } else {
                format_bytes(props.total_size)
            };
            let path_for_copy = props.path.display().to_string();
            let hash_section: AnyElement = if props.is_dir {
                div().into_any_element()
            } else if let Some((_, digest)) =
                self.info_hash.as_ref().filter(|(p, _)| p == &props.path)
            {
                let d_copy = digest.clone();
                let digest_preview = if digest.len() > 24
                    && digest.is_char_boundary(12)
                    && digest.is_char_boundary(digest.len() - 12)
                {
                    format!("{}…{}", &digest[..12], &digest[digest.len() - 12..])
                } else {
                    digest.clone()
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .pt_1()
                    .border_t_1()
                    .border_color(border)
                    .child(div().text_xs().text_color(muted).child("SHA-256"))
                    .child(div().text_xs().text_color(fg).child(digest_preview))
                    .child(
                        Button::new("fm-info-copy-hash")
                            .cursor_pointer()
                            .outline()
                            .xsmall()
                            .icon(IconName::Copy)
                            .label(if is_en { "Copy Hash" } else { "Hash Kopyala" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(d_copy.clone()));
                                this.status_message = Some(if this.lang == Lang::En {
                                    "SHA-256 copied.".to_string()
                                } else {
                                    "SHA-256 panoya kopyalandı.".to_string()
                                });
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            } else {
                div()
                    .pt_1()
                    .border_t_1()
                    .border_color(border)
                    .child(
                        Button::new("fm-info-sha256")
                            .cursor_pointer()
                            .outline()
                            .xsmall()
                            .disabled(self.info_hash_loading)
                            .icon(IconName::Hash)
                            .label(if self.info_hash_loading {
                                if is_en {
                                    "Calculating…"
                                } else {
                                    "Hesaplanıyor…"
                                }
                            } else if is_en {
                                "Calculate SHA-256"
                            } else {
                                "SHA-256 Hesapla"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.compute_inspector_sha256(cx);
                            })),
                    )
                    .into_any_element()
            };

            let flags = {
                let mut f = Vec::new();
                if props.readonly {
                    f.push(if is_en { "Read-only" } else { "Salt okunur" });
                }
                if props.is_hidden {
                    f.push(if is_en { "Hidden" } else { "Gizli" });
                }
                if f.is_empty() {
                    "Normal".to_string()
                } else {
                    f.join(", ")
                }
            };

            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(if props.is_dir {
                                IconName::Folder
                            } else {
                                IconName::File
                            })
                            .size(px(20.))
                            .text_color(if props.is_dir {
                                primary
                            } else {
                                muted
                            }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .child(props.name.clone()),
                        ),
                )
                .child(kv(
                    if is_en { "Type" } else { "Tür" },
                    props.kind_label.clone(),
                ))
                .child(kv(if is_en { "Size" } else { "Boyut" }, size_label))
                .when(props.is_dir, |d| {
                    d.child(kv(
                        if is_en { "Contents" } else { "İçerik" },
                        if is_en {
                            format!("{} files, {} folders", props.file_count, props.dir_count)
                        } else {
                            format!("{} dosya, {} klasör", props.file_count, props.dir_count)
                        },
                    ))
                })
                .child(kv(
                    if is_en { "Modified" } else { "Değiştirme" },
                    format_file_manager_time(props.modified),
                ))
                .child(kv(
                    if is_en { "Created" } else { "Oluşturma" },
                    format_file_manager_time(props.created),
                ))
                .child(kv(if is_en { "Attributes" } else { "Öznitelik" }, flags))
                .child(
                    Button::new("fm-info-copy-path")
                        .cursor_pointer()
                        .outline()
                        .xsmall()
                        .icon(IconName::Copy)
                        .label(if is_en { "Copy Path" } else { "Yolu Kopyala" })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(path_for_copy.clone()));
                            this.status_message = Some(if this.lang == Lang::En {
                                "Path copied.".to_string()
                            } else {
                                "Yol panoya kopyalandı.".to_string()
                            });
                            cx.notify();
                        })),
                )
                .child(hash_section)
                .into_any_element()
        } else {
            div()
                .text_xs()
                .text_color(muted)
                .child(if is_en {
                    "Select an item to inspect."
                } else {
                    "İncelemek için bir öğe seçin."
                })
                .into_any_element()
        };

        div()
            .id("fm-inspector-scroll")
            .flex_none()
            .w(px(236.))
            .h_full()
            .overflow_y_scrollbar()
            .p_2p5()
            .flex()
            .flex_col()
            .gap_2p5()
            .border_l_1()
            .border_color(border)
            .bg(sidebar_bg)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted)
                            .child(if is_en { "Properties" } else { "Özellikler" }),
                    )
                    .child(
                        Button::new("fm-info-close")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .icon(IconName::X)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.info_open = false;
                                this.persist_view_prefs();
                                cx.notify();
                            })),
                    ),
            )
            .child(body)
            .into_any_element()
    }
}
