//! Uygulama durumu (`MedCliApp`) ve başlangıç kurulumu.

use crate::prelude::*;
use crate::table_view::ParsedTable;

#[derive(Clone, Default)]
pub(crate) struct PageOutput {
    pub text: String,
    pub status: Option<(bool, SharedString)>,
    pub output_path: Option<PathBuf>,
}

/// Çıktı panelinde her render karesinde yeniden ayrıştırmayı önleyen revizyon tabanlı önbellek.
#[derive(Default)]
pub(crate) struct OutputDerivedCache {
    pub revision: u64,
    pub parsed_table: Option<Option<Arc<ParsedTable>>>,
    pub markdown_normalized: Option<SharedString>,
    pub table_view: crate::table_view::TableViewCache,
}

#[derive(Clone)]
pub(crate) struct HistoryEntry {
    pub page: Page,
    pub time: String,
    pub status: String,
    pub is_error: bool,
    pub output: String,
}

#[derive(Clone, Debug)]
pub(crate) struct RagChatTurn {
    pub is_user: bool,
    pub text: String,
    pub model: Option<String>,
    pub elapsed_ms: Option<u128>,
    pub hits: Vec<RagSourceHit>,
}

/// Araç Kutusu'nun üst `AppShell`'e ilettiği tam kalıcı ayar anlık görüntüsü.
#[derive(Clone, Debug)]
pub(crate) struct ToolkitConfigSnapshot {
    pub(crate) dark_mode: bool,
    pub(crate) lang: Lang,
    pub(crate) favorites: Vec<String>,
    pub(crate) history: Vec<SavedHistoryEntry>,
    pub(crate) vector: SavedVectorSettings,
    pub(crate) presets: Vec<zez::SavedPreset>,
    pub(crate) open_tabs: Vec<String>,
    pub(crate) active_page: String,
    pub(crate) collapsed_groups: Vec<String>,
    pub(crate) sidebar_collapsed: Option<bool>,
    pub(crate) split_layout: Option<bool>,
    pub(crate) main_split_width: Option<f32>,
}

/// `MedCliApp` tarafından üst `AppShell`'e iletilen kalıcı yapılandırma olayları.
#[derive(Clone, Debug)]
pub(crate) enum ToolkitShellEvent {
    ConfigChanged(Box<ToolkitConfigSnapshot>),
}

const SIDEBAR_GROUP_KEYS: [&str; 6] = ["fav", "net", "files", "dev", "vec", "plugins"];

pub(crate) struct MedCliApp {
    pub(crate) runtime: Arc<tokio::runtime::Runtime>,
    pub(crate) active_page: Page,
    pub(crate) dark_mode: bool,
    pub(crate) lang: Lang,
    pub(crate) favorites: Vec<Page>,
    pub(crate) open_tabs: Vec<Page>,
    pub(crate) presets: Vec<zez::SavedPreset>,
    pub(crate) preset_name: Entity<InputState>,
    pub(crate) cancel_flag: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) roadmap: Option<Box<crate::forms_roadmap::RoadmapState>>,
    pub(crate) net_forms: Option<Box<crate::form_states::NetworkFormState>>,
    pub(crate) files_forms: Option<Box<crate::form_states::FilesFormState>>,
    pub(crate) dev_forms: Option<Box<crate::form_states::DevtoolsFormState>>,
    pub(crate) vec_forms: Option<Box<crate::form_states::VectorFormState>>,
    pub(crate) plugin_forms: Option<Box<crate::form_states::PluginFormState>>,

    // Sidebar arama, komut paleti ve geçmiş
    pub(crate) sidebar_filter: Entity<InputState>,
    pub(crate) collapsed_groups: HashSet<&'static str>,
    pub(crate) palette_open: bool,
    pub(crate) palette_query: Entity<InputState>,
    pub(crate) show_history: bool,
    pub(crate) history_filter: Entity<InputState>,
    pub(crate) history: Vec<HistoryEntry>,
    pub(crate) table_filter: Entity<InputState>,
    pub(crate) table_sort: Option<(usize, bool)>,
    pub(crate) table_scroll_handle: UniformListScrollHandle,
    pub(crate) save_path: Entity<InputState>,
    /// `None`: pencere genişliğine göre otomatik gizle/göster.
    pub(crate) sidebar_collapsed: Option<bool>,
    /// `None`: içerik genişliğine göre otomatik yan yana / alt alta yerleşim.
    pub(crate) split_layout: Option<bool>,
    pub(crate) main_split_width: Option<f32>,
    pub(crate) main_split_state: Entity<ResizableState>,

    // Ağ & Güvenlik alanları (Entity alanları `net_forms` altında tembel başlatılır)
    pub(crate) req_method: HttpMethod,
    pub(crate) dns_type: DnsRecordType,
    pub(crate) ip_include_public: bool,
    pub(crate) serve_stop_tx: Option<watch::Sender<bool>>,

    // Dosya & Sistem alanları (Entity alanları `files_forms` altında tembel başlatılır)
    pub(crate) copy_recursive: bool,
    pub(crate) hash_algo: HashAlgorithm,
    pub(crate) hash_is_file: bool,
    pub(crate) search_case_sensitive: bool,
    pub(crate) archive_action: ArchiveAction,
    pub(crate) rename_numbered: bool,

    // Geliştirici Araçları alanları (Entity alanları `dev_forms` altında tembel başlatılır)
    pub(crate) encode_kind: EncodeKind,
    pub(crate) gen_upper: bool,
    pub(crate) gen_lower: bool,
    pub(crate) gen_digits: bool,
    pub(crate) gen_symbols: bool,
    pub(crate) regex_ignore_case: bool,
    pub(crate) diff_files_mode: bool,
    pub(crate) format_from: DataFormat,
    pub(crate) format_to: DataFormat,
    pub(crate) mock_kind: MockKind,
    pub(crate) escape_kind: EscapeKind,

    // Vektör DB (Qdrant) & RAG Sohbet alanları (Entity alanları `vec_forms` altında tembel başlatılır)
    pub(crate) vec_show_guide: bool,
    pub(crate) vec_auto_fetched: bool,
    pub(crate) vec_distance: VectorDistance,
    pub(crate) vec_replace_source: bool,
    pub(crate) vec_source_filter: Option<String>,
    pub(crate) vec_available_models: Vec<String>,
    pub(crate) vec_available_collections: Vec<String>,
    pub(crate) vec_sources: Vec<SourceSummary>,
    pub(crate) vec_chat_history: Vec<RagChatTurn>,
    pub(crate) vec_last_context: String,
    pub(crate) saved_vector_settings: SavedVectorSettings,

    pub(crate) tail_ignore_case: bool,

    // Harici Eklenti Sistemi (plugin.json; Entity alanları `plugin_forms` altında tembel başlatılır)
    pub(crate) plugins_list: Vec<zez::LoadedPlugin>,
    pub(crate) plugin_manage_mode: bool,
    pub(crate) selected_plugin_idx: usize,
    pub(crate) initial_path: Option<PathBuf>,

    // Çıktı ve çalışma durumu
    pub(crate) is_running: bool,
    pub(crate) last_status: Option<(bool, SharedString)>,
    pub(crate) last_output_path: Option<PathBuf>,
    pub(crate) page_outputs: HashMap<Page, PageOutput>,
    pub(crate) qr_preview: Option<QrPreview>,
    pub(crate) color_preview: Option<(u8, u8, u8)>,
    pub(crate) output_state: Entity<TextareaState>,
    pub(crate) output_revision: u64,
    pub(crate) output_cache: std::cell::RefCell<OutputDerivedCache>,
    /// `None`: sayfa türüne göre otomatik (RAG Sohbet Markdown, diğerleri Ham Metin).
    pub(crate) output_view: Option<OutputViewMode>,
    pub(crate) _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ToolkitShellEvent> for MedCliApp {}

impl MedCliApp {
    pub(crate) fn from_startup_data(
        data: crate::startup::StartupData,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let runtime = data.runtime;
        let saved = data.saved;
        let plugins_list = data.plugins;
        let dark_mode = if !saved.language.is_empty() {
            saved.dark_mode
        } else {
            theme::sync_initial_theme(window, cx)
        };
        let lang = Lang::from_code(&saved.language);
        let favorites: Vec<Page> = saved
            .favorites
            .iter()
            .filter_map(|id| Page::from_id(id))
            .collect();
        let presets = saved.presets.clone();
        let mut open_tabs: Vec<Page> = saved
            .open_tabs
            .iter()
            .filter_map(|id| Page::from_id(id))
            .collect();
        let history: Vec<HistoryEntry> = saved
            .history
            .into_iter()
            .filter_map(|h| {
                Some(HistoryEntry {
                    page: Page::from_id(&h.tool_id)?,
                    time: h.time,
                    status: h.status,
                    is_error: h.is_error,
                    output: h.output,
                })
            })
            .collect();

        let inp = |ph: &'static str, def: &str, w: &mut Window, cx: &mut Context<Self>| {
            let def_owned = def.to_string();
            cx.new(|cx| {
                let st = InputState::new(w, cx).placeholder(ph);
                if def_owned.is_empty() {
                    st
                } else {
                    st.default_value(def_owned)
                }
            })
        };
        let ta = |ph: &'static str, w: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| TextareaState::new(w, cx).placeholder(ph))
        };

        let sidebar_filter = inp("Araç filtrele...", "", window, cx);
        let palette_query = inp("Araç adı veya açıklama yazın...", "", window, cx);
        let history_filter = inp("Geçmişte ara...", "", window, cx);
        let table_filter = inp("Tabloda filtrele...", "", window, cx);
        let filter_sub = cx.subscribe(&sidebar_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let palette_sub = cx.subscribe(&palette_query, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let hist_filter_sub = cx.subscribe(&history_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let tbl_filter_sub = cx.subscribe(&table_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let sv = saved.vector;
        let pick = |val: &str, fallback: &str| -> String {
            if val.trim().is_empty() {
                fallback.to_string()
            } else {
                val.trim().to_string()
            }
        };
        let vec_q_url = pick(&sv.qdrant_url, DEFAULT_QDRANT_URL);
        let vec_col = pick(&sv.collection, "docs");
        let vec_e_url = pick(&sv.embed_url, DEFAULT_EMBEDDING_URL);
        let vec_e_model = pick(&sv.embed_model, DEFAULT_EMBEDDING_MODEL);
        let vec_c_url = pick(&sv.chat_url, DEFAULT_CHAT_URL);
        let vec_c_model = pick(&sv.chat_model, DEFAULT_CHAT_MODEL);
        let vec_c_size = pick(&sv.chunk_size, "800");
        let vec_ov = pick(&sv.overlap, "100");
        let vec_tk = pick(&sv.top_k, "5");
        let vec_ms = pick(&sv.min_score, "0.25");
        let vec_ext = pick(&sv.extensions, DEFAULT_INGEST_EXTENSIONS);
        let vec_replace_source = sv.replace_source;
        let saved_vector_settings = SavedVectorSettings {
            qdrant_url: vec_q_url.clone(),
            collection: vec_col.clone(),
            embed_url: vec_e_url.clone(),
            embed_model: vec_e_model.clone(),
            chat_url: vec_c_url.clone(),
            chat_model: vec_c_model.clone(),
            chunk_size: vec_c_size.clone(),
            overlap: vec_ov.clone(),
            top_k: vec_tk.clone(),
            min_score: vec_ms.clone(),
            extensions: vec_ext.clone(),
            replace_source: vec_replace_source,
        };

        let initial_page = saved
            .toolkit_active_page
            .as_deref()
            .and_then(Page::from_id)
            .or_else(|| favorites.first().copied())
            .unwrap_or(Page::Request);
        if !open_tabs.contains(&initial_page) {
            open_tabs.insert(0, initial_page);
        }
        let preset_name = inp("Ön ayar adı...", "", window, cx);
        let initial_collapsed: HashSet<&'static str> =
            if let Some(saved_groups) = saved.toolkit_collapsed_groups {
                SIDEBAR_GROUP_KEYS
                    .into_iter()
                    .filter(|k| saved_groups.iter().any(|sg| sg == k))
                    .collect()
            } else {
                let mut defaults: HashSet<&'static str> = ["net", "files", "dev", "vec", "plugins"]
                    .into_iter()
                    .collect();
                // Favori yoksa Ağ & Güvenlik açık gelsin ki başlangıç ekranı boş kalmasın
                if favorites.is_empty() {
                    defaults.remove("net");
                }
                defaults
            };
        let main_split_state = cx.new(|_| ResizableState::default());

        let output_state = ta(initial_page.output_placeholder_for(lang), window, cx);
        let output_sub = cx.subscribe(&output_state, |this, _, event: &InputEvent, _cx| {
            if matches!(event, InputEvent::Change) {
                this.output_revision = this.output_revision.wrapping_add(1);
            }
        });

        let mut app = Self {
            runtime,
            active_page: initial_page,
            dark_mode,
            lang,
            favorites,
            open_tabs,
            presets,
            preset_name,
            cancel_flag: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            roadmap: None,
            net_forms: None,
            files_forms: None,
            dev_forms: None,
            vec_forms: None,
            plugin_forms: None,
            sidebar_filter,
            collapsed_groups: initial_collapsed,
            palette_open: false,
            palette_query,
            show_history: false,
            history_filter,
            history,
            table_filter,
            table_sort: None,
            table_scroll_handle: UniformListScrollHandle::new(),
            save_path: inp("./cikti.txt", "", window, cx),
            sidebar_collapsed: saved.toolkit_sidebar_collapsed,
            split_layout: saved.toolkit_split_layout,
            main_split_width: saved.toolkit_main_split_width,
            main_split_state,

            req_method: HttpMethod::Get,
            dns_type: DnsRecordType::A,
            ip_include_public: false,
            serve_stop_tx: None,

            copy_recursive: false,
            hash_algo: HashAlgorithm::Sha256,
            hash_is_file: true,
            search_case_sensitive: false,
            archive_action: ArchiveAction::Create,
            rename_numbered: false,

            encode_kind: EncodeKind::Base64,
            gen_upper: true,
            gen_lower: true,
            gen_digits: true,
            gen_symbols: true,
            regex_ignore_case: false,
            diff_files_mode: false,
            format_from: DataFormat::Json,
            format_to: DataFormat::Yaml,
            mock_kind: MockKind::Lorem,
            escape_kind: EscapeKind::Json,

            vec_show_guide: true,
            vec_auto_fetched: false,
            vec_distance: VectorDistance::Cosine,
            vec_replace_source,
            vec_source_filter: None,
            vec_available_models: Vec::new(),
            vec_available_collections: Vec::new(),
            vec_sources: Vec::new(),
            vec_chat_history: Vec::new(),
            vec_last_context: String::new(),
            saved_vector_settings,

            tail_ignore_case: true,

            plugins_list,
            plugin_manage_mode: true,
            selected_plugin_idx: 0,
            initial_path: None,

            is_running: false,
            last_status: None,
            last_output_path: None,
            page_outputs: HashMap::new(),
            qr_preview: None,
            color_preview: None,
            output_state,
            output_revision: 0,
            output_cache: std::cell::RefCell::new(OutputDerivedCache::default()),
            output_view: None,
            _subscriptions: vec![
                filter_sub,
                palette_sub,
                hist_filter_sub,
                tbl_filter_sub,
                output_sub,
            ],
        };
        if lang == Lang::En {
            crate::locales::set_active_lang(lang);
            app.apply_language_placeholders(lang, window, cx);
            window.set_window_title(crate::locales::tr("zez_87_tool_desktop_kit"));
        } else {
            crate::locales::set_active_lang(lang);
        }
        // Yalnızca başlangıç sayfasının form grubunu oluştur (kalan gruplar tembel başlatılır).
        app.ensure_form_group_for_page(initial_page, window, cx);
        if matches!(
            initial_page,
            Page::VectorChat | Page::VectorIngest | Page::VectorManage
        ) {
            app.auto_fetch_vector_metadata(window, cx);
        }
        app
    }

    /// Belirtilen sayfanın form grubu henüz oluşturulmadıysa GPUI entity'lerini tembel başlatır.
    pub(crate) fn ensure_form_group_for_page(
        &mut self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::form_states::{
            page_form_group, DevtoolsFormState, FilesFormState, FormGroup, NetworkFormState,
            PluginFormState, VectorFormState,
        };
        match page_form_group(page) {
            FormGroup::Network if self.net_forms.is_none() => {
                self.net_forms = Some(Box::new(NetworkFormState::new(self.lang, window, cx)));
            }
            FormGroup::Files if self.files_forms.is_none() => {
                self.files_forms = Some(Box::new(FilesFormState::new(self.lang, window, cx)));
            }
            FormGroup::Devtools if self.dev_forms.is_none() => {
                self.dev_forms = Some(Box::new(DevtoolsFormState::new(self.lang, window, cx)));
            }
            FormGroup::Vector if self.vec_forms.is_none() => {
                self.vec_forms = Some(Box::new(VectorFormState::new(
                    &self.saved_vector_settings,
                    self.lang,
                    window,
                    cx,
                )));
            }
            FormGroup::Roadmap if self.roadmap.is_none() => {
                self.roadmap = Some(Box::new(crate::forms_roadmap::RoadmapState::new(
                    window, cx,
                )));
            }
            FormGroup::Plugins if self.plugin_forms.is_none() => {
                self.plugin_forms = Some(Box::new(PluginFormState::new(window, cx)));
                self.rebuild_plugin_param_inputs(window, cx);
            }
            _ => {}
        }
    }

    pub(crate) fn tr_ui(&self, text: impl Into<SharedString>) -> SharedString {
        crate::i18n::ui_key(text)
    }

    pub(crate) fn config_snapshot(&self) -> ToolkitConfigSnapshot {
        let mut collapsed_groups: Vec<String> = self
            .collapsed_groups
            .iter()
            .map(|k| (*k).to_string())
            .collect();
        collapsed_groups.sort();
        ToolkitConfigSnapshot {
            dark_mode: self.dark_mode,
            lang: self.lang,
            favorites: self.favorites.iter().map(|p| p.id().to_string()).collect(),
            history: self
                .history
                .iter()
                .map(|h| SavedHistoryEntry {
                    tool_id: h.page.id().to_string(),
                    tool_label: h.page.sidebar_label().to_string(),
                    time: h.time.clone(),
                    status: h.status.clone(),
                    is_error: h.is_error,
                    output: h.output.clone(),
                })
                .collect(),
            vector: self.saved_vector_settings.clone(),
            presets: self.presets.clone(),
            open_tabs: self.open_tabs.iter().map(|p| p.id().to_string()).collect(),
            active_page: self.active_page.id().to_string(),
            collapsed_groups,
            sidebar_collapsed: self.sidebar_collapsed,
            split_layout: self.split_layout,
            main_split_width: self.main_split_width,
        }
    }

    pub(crate) fn persist_config(&self, cx: &mut Context<Self>) {
        cx.emit(ToolkitShellEvent::ConfigChanged(Box::new(
            self.config_snapshot(),
        )));
    }

    pub(crate) fn snapshot_and_persist_vector_settings(&mut self, cx: &mut Context<Self>) {
        let Some(vf) = self.vec_forms.as_deref() else {
            return;
        };
        self.saved_vector_settings = SavedVectorSettings {
            qdrant_url: vf.vec_qdrant_url.read(cx).value().trim().to_string(),
            collection: vf.vec_collection.read(cx).value().trim().to_string(),
            embed_url: vf.vec_embed_url.read(cx).value().trim().to_string(),
            embed_model: vf.vec_embed_model.read(cx).value().trim().to_string(),
            chat_url: vf.vec_chat_url.read(cx).value().trim().to_string(),
            chat_model: vf.vec_chat_model.read(cx).value().trim().to_string(),
            chunk_size: vf.vec_chunk_size.read(cx).value().trim().to_string(),
            overlap: vf.vec_overlap.read(cx).value().trim().to_string(),
            top_k: vf.vec_limit.read(cx).value().trim().to_string(),
            min_score: vf.vec_min_score.read(cx).value().trim().to_string(),
            extensions: vf.vec_extensions.read(cx).value().trim().to_string(),
            replace_source: self.vec_replace_source,
        };
        self.persist_config(cx);
    }

    pub(crate) fn toggle_favorite(&mut self, page: Page, cx: &mut Context<Self>) {
        if let Some(pos) = self.favorites.iter().position(|&p| p == page) {
            self.favorites.remove(pos);
        } else {
            self.favorites.push(page);
        }
        self.persist_config(cx);
        cx.notify();
    }
}
