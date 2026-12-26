pub mod tools;

pub use tools::{resolve_absolute_path, resolve_text_or_file};

pub use tools::config::{
    dedup_recent_dirs, gui_config_path, load_gui_config, load_gui_config_from, save_gui_config,
    save_gui_config_to, GuiConfig, SavedEditorWorkspace, SavedHistoryEntry, SavedPreset,
    SavedVectorSettings, SavedWindowBounds,
};
pub use tools::devtools::{
    base64_decode, base64_encode, base64url_decode, format_unix_utc, run_encode, run_gen_password,
    run_gen_uuid, run_json, run_jwt_decode, run_time_from_datetime, run_time_from_timestamp,
    run_time_now, url_decode, url_encode, EncodeAction, EncodeKind, JsonAction, JwtDecoded,
    PasswordOptions, TimeResult,
};
pub use tools::devtools_extra::{
    parse_color_to_rgb, run_convert_color, run_convert_number, run_cron_explain, run_diff_files,
    run_diff_texts, run_format_convert, run_mock, run_qr, run_qr_detailed, run_regex_test,
    DataFormat, MockKind, QrPreview,
};
pub use tools::devtools_more::{
    run_chmod, run_curl_parse, run_escape, run_hexdump_bytes, run_hexdump_file, run_jq,
    run_jwt_sign, run_jwt_verify, run_markdown_to_html, run_semver_compare, run_sql_format,
    run_text_tool, EscapeKind, TextAction,
};
pub use tools::devtools_plus::{
    available_gitignore_templates, run_cert_inspect, run_gitignore, run_unit_convert, run_url_parse,
};
pub use tools::devtools_roadmap::{
    csv_to_json, diff_env_contents, format_bits_report, format_csv_table, format_env_diff,
    format_git_stats, parse_curl_structured, run_bits, run_csv_parse, run_docker_logs,
    run_docker_ps, run_env_diff, run_fake, run_git_stats, run_http_snippet, BitsReport, CsvReport,
    EnvDiffReport, FakeKind, GitAuthorStat, GitStatsReport, ParsedCurl, SnippetLang,
};
pub use tools::editor::{
    convert_line_endings, create_editor_dir, create_editor_file, decode_editor_bytes,
    delete_editor_entry, detect_editor_language, detect_editor_language_label, detect_line_ending,
    encode_editor_text, format_editor_content, format_editor_content_ex, fuzzy_match_score,
    fuzzy_search_editor_files, is_ignored_editor_dir, list_editor_dir, list_editor_files_recursive,
    read_editor_file, rename_editor_entry, replace_in_editor_files, replace_in_editor_files_ex,
    search_editor_content, search_editor_content_ex, search_editor_files, validate_entry_name,
    write_editor_file_atomic, write_editor_file_with_options, EditorEncoding, EditorEntry,
    EditorFileContent, EditorSearchOptions, GlobalSearchHit, LineEnding, DEFAULT_IGNORED_DIRS,
    DEFAULT_MAX_EDITOR_FILE_BYTES,
};
pub use tools::editor_git::{
    build_side_by_side_diff, detect_editor_git_status, fetch_editor_git_log, get_editor_git_diff,
    get_editor_git_diff_scoped, git_checkout, git_checkout_detached, git_checkout_remote,
    git_commit, git_create_branch, git_discard_file, git_pull, git_push, git_smart_commit,
    git_stage_all, git_stage_file, git_sync, git_unstage_all, git_unstage_file,
    list_editor_git_refs, parse_git_log, parse_git_porcelain, parse_git_refs, parse_unified_diff,
    DiffLineKind, GitCommitSummary, GitFileChange, GitRefItem, GitRefKind, GitRepoStatus,
    ParsedDiffLine, SideBySideCell, SideBySideDiffRow,
};
pub use tools::editor_github::{
    build_workflow_dispatch_args, cancel_github_workflow_run, create_github_environment,
    delete_github_environment, delete_github_secret, delete_github_variable,
    discover_github_workflows, fetch_github_environments, fetch_github_run_jobs,
    fetch_github_run_log, fetch_github_secrets, fetch_github_variables, fetch_github_workflow_runs,
    format_gh_duration, is_gh_cli_available, open_url_in_browser, parse_gh_environments_json,
    parse_gh_run_jobs_json, parse_gh_runs_json, parse_gh_secrets_json, parse_gh_variables_json,
    parse_github_actions_log, parse_workflow_yaml, rerun_github_job, rerun_github_workflow,
    set_github_secret, set_github_variable, trigger_github_workflow, validate_gh_setting_name,
    GitHubEnvironment, GitHubRunsResult, GitHubSecret, GitHubVariable, GitHubWorkflow,
    GitHubWorkflowJob, GitHubWorkflowRun, GitHubWorkflowStep, LogLineKind, ParsedActionsLogLine,
    WorkflowInput,
};
pub use tools::editor_icons::{
    discover_vscode_icon_theme, install_material_icon_theme, parse_vscode_icon_theme,
    zez_icon_themes_dir, VsCodeIconTheme,
};
pub use tools::editor_launch::{
    detect_default_launch_configs, load_vscode_launch_configs, parse_vscode_launch_json,
    resolve_launch_plan, strip_jsonc, LaunchAction, LaunchConfig, LaunchPlan,
};
pub use tools::editor_lsp::{
    active_lsp_session_count, file_uri_to_path, has_active_lsp_session, is_lsp_server_installed,
    lsp_server_spec_for_language, notify_lsp_did_change, notify_lsp_did_close, notify_lsp_did_save,
    parse_lsp_query_result, path_to_file_uri, query_editor_project_rag, run_lsp_query,
    shutdown_all_lsp_sessions, shutdown_lsp_session, LspQueryKind, LspQueryResult, LspServerSpec,
    DEFAULT_LSP_DID_CHANGE_DEBOUNCE, DEFAULT_LSP_IDLE_TIMEOUT,
};
pub use tools::editor_preview::{
    detect_editor_preview_kind, extract_pdf_page_text, inspect_pdf_meta,
    open_path_with_default_app, render_pdf_page_png, resolve_preview_relative_path,
    EditorPreviewKind, PdfDocumentMeta, PdfPageImage,
};
pub use tools::editor_terminal::{
    detect_available_shells, extract_terminal_file_locations, open_external_terminal,
    resolve_cd_command, run_terminal_command_streaming, TerminalFileLocation, TerminalShell,
    TerminalStreamEvent,
};
pub use tools::extras::{
    format_port_proc_report, format_secrets_report, run_kill_pid, run_port_proc_find,
    run_secrets_scan, run_tail_follow, run_tail_snapshot, PortProcessEntry, SecretFinding,
    SecretScanReport, TailOptions,
};
pub use tools::file_manager::{
    all_fm_commands, copy_entry_recursive, create_file_manager_shortcut,
    diff_fm_keybindings_from_defaults, duplicate_file_manager_entries, file_manager_kind_label,
    fm_default_keybindings_map, format_file_manager_time, inspect_file_manager_entry,
    list_file_manager_dir, list_file_manager_drives, list_file_manager_quick_places,
    load_fm_keybindings, open_with_system_default, paste_file_manager_entries,
    render_image_thumbnail_rgba, resolve_fm_keybindings, reveal_in_system_explorer,
    save_fm_keybindings, sort_file_manager_entries, split_path_breadcrumbs,
    unique_destination_path, zez_fm_keybindings_path, FileManagerClipboard, FileManagerClipboardOp,
    FileManagerEntry, FileManagerProperties, FileManagerQuickPlace, FileManagerSortColumn,
    FileManagerSortOrder,
};
pub use tools::files::{
    format_bytes, run_copy, run_du, run_hash_file, run_hash_text, run_search, DuEntry, DuReport,
    HashAlgorithm, HashResult, SearchMatch, SearchOptions,
};
pub use tools::files_extra::{
    format_dedup_report, format_rename_plan, run_archive, run_batch_rename, run_dedup, run_sysinfo,
    run_watch_polling, ArchiveAction, DedupReport, DuplicateGroup, RenameOptions, RenamePlanItem,
};
pub use tools::files_more::{
    run_clean_scan, run_clip_read, run_clip_write, run_env_check, run_eol, run_join_files, run_loc,
    run_ps, run_split_file, EolMode,
};
pub use tools::files_roadmap::{
    format_bulk_replace_report, format_image_info, format_sync_report, format_tree_report,
    run_bulk_replace, run_decrypt_file, run_encrypt_file, run_image_info, run_image_transform,
    run_pdf_extract_text, run_pdf_info, run_pdf_merge, run_pdf_split, run_sync, run_tree,
    BulkReplaceReport, ImageInfoReport, ReplaceFileChange, SyncAction, SyncReport, TreeReport,
    ValueInfo,
};
pub use tools::network::{
    parse_ports, run_dns, run_download, run_ping, run_ping_with_callback, run_port_check,
    run_port_check_async, run_request, shared_http_client, DnsRecord, DnsRecordType,
    DownloadResult, HttpMethod, PortStatus, RequestResponse,
};
pub use tools::network_extra::{
    format_headers_report, format_ip_report, format_subnet_report, format_tls_report,
    run_headers_inspect, run_ip_info, run_serve, run_subnet, run_tls_check, run_whois,
    HeadersReport, IpReport, RedirectHop, SubnetInfo, TlsCertInfo,
};
pub use tools::network_more::{
    constant_time_eq, format_bench_report, hmac_sha256, run_bench, run_hmac_sha256_hex, run_lookup,
    run_mac_format, run_mac_generate, run_password_strength, run_pbkdf2_sha256_hex, run_probe,
    run_ws_send, BenchReport,
};
pub use tools::network_roadmap::{
    evaluate_mail_issues, format_mail_check_report, format_scan_report, format_speedtest_report,
    format_traceroute_report, parse_traceroute_output, run_cidr_scan, run_graphql, run_http_proxy,
    run_mail_check, run_speedtest, run_traceroute, GraphqlResponse, MailCheckReport, ProxyLogEntry,
    ScanHostResult, ScanReport, SpeedtestReport, TracerouteHop, TracerouteReport,
    GRAPHQL_INTROSPECTION_QUERY,
};
pub use tools::pipeline::{
    load_workflow_file, run_pipeline, run_workflow_file, PipelineReport, PipelineStepTrace,
    WorkflowSpec,
};
pub use tools::plugins::{
    check_plugin_requirements, create_sample_plugin, default_plugins_dir, discover_plugins,
    discover_plugins_in_dir, find_plugin, format_plugins_list, load_plugin_manifest,
    plugin_search_dirs, run_plugin, LoadedPlugin, PluginEnvStatus, PluginManifest, PluginParam,
    PluginRunResult,
};
pub use tools::plugins_extra::{
    check_plugin_permissions, clear_wasm_module_cache, create_sample_wasm_plugin,
    install_plugin_from_git, run_wasm_plugin, validate_plugin_manifest, wasm_module_cache_len,
    ManifestValidationReport, WasmRunResult, DEFAULT_WASM_MODULE_CACHE_CAPACITY, KNOWN_PERMISSIONS,
};
pub use tools::settings::{
    all_commands, default_keybindings_map, diff_keybindings_from_defaults,
    find_keybinding_conflicts, format_keybindings_json, format_keystroke_display,
    format_user_settings_json, load_user_keybindings, load_user_keybindings_from,
    load_user_settings, load_user_settings_from, matches_keystroke, normalize_keystroke_string,
    parse_keybindings_json, parse_keystroke, parse_user_settings_json, resolve_keybindings,
    save_user_keybindings, save_user_keybindings_to, save_user_settings, save_user_settings_to,
    zez_keybindings_path, zez_settings_path, CommandDescriptor, KeybindingEntry, ParsedKeystroke,
    UserSettings,
};
pub use tools::vector::{
    build_source_filter, chat_complete, chat_complete_stream, chunk_text, chunk_text_structured,
    cosine_similarity, deterministic_uuid_from_seed, embed_texts, estimate_chunk_stats,
    extract_rag_hits, format_chunks_jsonl, format_vector_json, format_vector_pretty, is_valid_uuid,
    list_openai_models, normalize_chat_url, normalize_embeddings_url, normalize_markdown_display,
    normalize_models_url, normalize_qdrant_url, parse_float_vector, parse_points_input,
    parse_single_vector_id, parse_sse_chat_delta, parse_vector_ids, qdrant_collection_exists,
    qdrant_collection_info, qdrant_create_collection, qdrant_delete_by_source,
    qdrant_delete_collection, qdrant_delete_points, qdrant_get_points, qdrant_ingest_dir,
    qdrant_ingest_text, qdrant_ingest_text_ex, qdrant_list_collection_names,
    qdrant_list_collections, qdrant_list_sources, qdrant_scroll_points, qdrant_search,
    qdrant_search_text, qdrant_upsert_points, rag_ask, rag_ask_stream, rag_build_context,
    rag_build_prompt, ChatConfig, ChatMessage, ChunkStats, DirIngestReport, EmbeddingConfig,
    IngestReport, QdrantConfig, RagAnswer, RagSourceHit, SourceSummary, TextChunk, VectorDistance,
    VectorId, VectorPoint, DEFAULT_CHAT_MODEL, DEFAULT_CHAT_URL, DEFAULT_EMBEDDING_MODEL,
    DEFAULT_EMBEDDING_URL, DEFAULT_INGEST_EXTENSIONS, DEFAULT_QDRANT_URL,
};
pub use tools::vector_roadmap::{
    bm25_scores, cosine_similarity_le_bytes, extract_document_text, extract_docx_text,
    hybrid_rrf_fuse, local_rag_ask, local_rag_ingest_dir, local_rag_ingest_file,
    parse_chat_history, rerank_hits, strip_html_to_text, LocalDirIngestSummary, LocalIngestSummary,
    LocalVectorDb,
};

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(prefix: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("zez_{}_{}", prefix, nanos))
    }

    #[test]
    fn copy_single_file_creates_destination() -> Result<()> {
        let temp_root = unique_temp_dir("copy");
        let src_file = temp_root.join("ornek.txt");
        let dest_dir = temp_root.join("hedef");

        fs::create_dir_all(&temp_root)?;
        fs::write(&src_file, "merhaba")?;

        let msg = run_copy(
            src_file.to_str().unwrap_or_default(),
            dest_dir.to_str().unwrap_or_default(),
            false,
        )?;
        assert!(msg.contains("Kopyalandı"));
        assert_eq!(fs::read_to_string(dest_dir.join("ornek.txt"))?, "merhaba");

        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn copy_dir_requires_recursive_flag() -> Result<()> {
        let temp_root = unique_temp_dir("copy_dir");
        let src_dir = temp_root.join("kaynak");
        let dest_dir = temp_root.join("hedef");

        fs::create_dir_all(&src_dir)?;
        let err = run_copy(
            src_dir.to_str().unwrap_or_default(),
            dest_dir.to_str().unwrap_or_default(),
            false,
        );
        assert!(err.is_err());

        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn parse_ports_handles_lists_and_ranges() -> Result<()> {
        assert_eq!(
            parse_ports("443, 80, 8000-8002, 80")?,
            vec![80, 443, 8000, 8001, 8002]
        );
        assert!(parse_ports("").is_err());
        assert!(parse_ports("0").is_err());
        assert!(parse_ports("90-80").is_err());
        assert!(parse_ports("abc").is_err());
        Ok(())
    }

    #[test]
    fn hash_text_and_file_match_known_vectors() -> Result<()> {
        let sha = run_hash_text(
            "abc",
            HashAlgorithm::Sha256,
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        );
        assert_eq!(sha.digest.len(), 64);
        assert_eq!(sha.matches, Some(true));

        let md5_empty = run_hash_text(
            "",
            HashAlgorithm::Md5,
            Some("d41d8cd98f00b204e9800998ecf8427e"),
        );
        assert_eq!(md5_empty.matches, Some(true));

        let temp_root = unique_temp_dir("hash");
        fs::create_dir_all(&temp_root)?;
        let f = temp_root.join("data.txt");
        fs::write(&f, "abc")?;
        let file_hash = run_hash_file(
            f.to_str().unwrap_or_default(),
            HashAlgorithm::Sha256,
            Some(&sha.digest),
        )?;
        assert_eq!(file_hash.matches, Some(true));
        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn search_finds_name_and_content_matches() -> Result<()> {
        let temp_root = unique_temp_dir("search");
        fs::create_dir_all(temp_root.join("alt"))?;
        fs::write(
            temp_root.join("notlar.txt"),
            "birinci satır\nRust çok hızlı\n",
        )?;
        fs::write(temp_root.join("alt/kod.rs"), "fn main() {}\n")?;

        let by_name = run_search(&SearchOptions {
            root: temp_root.to_string_lossy().into_owned(),
            name_query: Some("kod".into()),
            content_query: None,
            case_sensitive: false,
            max_results: 10,
        })?;
        assert_eq!(by_name.len(), 1);

        let by_content = run_search(&SearchOptions {
            root: temp_root.to_string_lossy().into_owned(),
            name_query: None,
            content_query: Some("rust".into()),
            case_sensitive: false,
            max_results: 10,
        })?;
        assert_eq!(by_content.len(), 1);
        assert_eq!(by_content[0].line_number, Some(2));

        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn du_calculates_sorted_sizes() -> Result<()> {
        let temp_root = unique_temp_dir("du");
        fs::create_dir_all(&temp_root)?;
        fs::write(temp_root.join("kucuk.bin"), vec![1u8; 10])?;
        fs::write(temp_root.join("buyuk.bin"), vec![2u8; 100])?;

        let report = run_du(temp_root.to_str().unwrap_or_default(), 10)?;
        assert_eq!(report.total_bytes, 110);
        assert_eq!(report.entries[0].name, "buyuk.bin");
        assert_eq!(report.entries[1].name, "kucuk.bin");
        assert_eq!(format_bytes(1024), "1.00 KB");

        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn json_format_minify_and_validate() -> Result<()> {
        let raw = r#"{"a":1,"b":[2,3]}"#;
        let pretty = run_json(raw, JsonAction::Format)?;
        assert!(pretty.contains('\n'));
        assert_eq!(run_json(&pretty, JsonAction::Minify)?, raw);
        let check = run_json(raw, JsonAction::Validate)?;
        assert!(check.contains("Geçerli JSON"));
        assert!(run_json("{bozuk", JsonAction::Validate).is_err());
        Ok(())
    }

    #[test]
    fn encode_roundtrip_base64_and_url() -> Result<()> {
        let text = "Merhaba Dünya! ?a=1&b=2";
        let b64 = run_encode(text, EncodeKind::Base64, EncodeAction::Encode)?;
        assert_eq!(
            run_encode(&b64, EncodeKind::Base64, EncodeAction::Decode)?,
            text
        );

        let b64u = run_encode(text, EncodeKind::Base64Url, EncodeAction::Encode)?;
        assert!(!b64u.contains('+'));
        assert!(!b64u.contains('/'));
        assert_eq!(
            run_encode(&b64u, EncodeKind::Base64Url, EncodeAction::Decode)?,
            text
        );

        let encoded = run_encode(text, EncodeKind::Url, EncodeAction::Encode)?;
        assert_eq!(
            run_encode(&encoded, EncodeKind::Url, EncodeAction::Decode)?,
            text
        );
        Ok(())
    }

    #[test]
    fn jwt_decode_parses_header_payload_and_exp() -> Result<()> {
        let header = base64_encode(br#"{"alg":"HS256","typ":"JWT"}"#, true);
        let payload = base64_encode(br#"{"sub":"123","name":"Ali","exp":2000000000}"#, true);
        let token = format!("Bearer {}.{}.imza", header, payload);
        let decoded = run_jwt_decode(&token)?;
        assert!(decoded.header_pretty.contains("HS256"));
        assert!(decoded.payload_pretty.contains("Ali"));
        assert_eq!(decoded.signature, "imza");
        assert!(!decoded.time_notes.is_empty());
        assert!(run_jwt_decode("tek-parca").is_err());
        Ok(())
    }

    #[test]
    fn generators_produce_expected_shapes() -> Result<()> {
        let uuids = run_gen_uuid(3)?;
        assert_eq!(uuids.len(), 3);
        for u in &uuids {
            assert_eq!(u.len(), 36);
            assert_eq!(u.as_bytes()[14], b'4');
        }
        let pws = run_gen_password(&PasswordOptions {
            length: 20,
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: false,
            count: 2,
        })?;
        assert_eq!(pws.len(), 2);
        assert_eq!(pws[0].len(), 20);
        Ok(())
    }

    #[test]
    fn time_conversions_are_consistent() -> Result<()> {
        let epoch = run_time_from_timestamp("0")?;
        assert_eq!(epoch.utc_readable, "1970-01-01 00:00:00");
        assert_eq!(epoch.utc_iso, "1970-01-01T00:00:00Z");

        let millis = run_time_from_timestamp("1700000000000")?;
        assert_eq!(millis.unix_seconds, 1_700_000_000);

        let back = run_time_from_datetime(&millis.utc_iso)?;
        assert_eq!(back.unix_seconds, 1_700_000_000);
        Ok(())
    }

    #[test]
    fn subnet_calculates_ipv4_cidr() -> Result<()> {
        let info = run_subnet("192.168.1.42/24")?;
        assert_eq!(info.network.to_string(), "192.168.1.0");
        assert_eq!(info.broadcast.to_string(), "192.168.1.255");
        assert_eq!(info.netmask.to_string(), "255.255.255.0");
        assert_eq!(info.usable_hosts, 254);

        let host = run_subnet("10.0.0.5/32")?;
        assert_eq!(host.usable_hosts, 1);
        assert!(run_subnet("999.0.0.1/24").is_err());
        Ok(())
    }

    #[test]
    fn regex_and_diff_work_on_text() -> Result<()> {
        let rx = run_regex_test(r"(\w+)=(\d+)", "a=10\nb=20", false)?;
        assert!(rx.contains("Toplam 2 eşleşme"));
        assert!(rx.contains("grup 1: \"a\""));

        let d = run_diff_texts("satir1\nsatir2\n", "satir1\nsatir3\n");
        assert!(d.contains("- satir2"));
        assert!(d.contains("+ satir3"));
        assert!(run_diff_texts("ayni", "ayni").contains("fark yok"));
        Ok(())
    }

    #[test]
    fn convert_number_and_color() -> Result<()> {
        let num = run_convert_number("0xff")?;
        assert!(num.contains("DEC (10) : 255"));
        assert!(num.contains("BIN (2)  : 0b11111111"));

        let col = run_convert_color("#ff0000")?;
        assert!(col.contains("RGB : rgb(255, 0, 0)"));
        assert!(col.contains("HSL : hsl(0, 100%, 50%)"));

        let from_rgb = run_convert_color("rgb(0, 255, 0)")?;
        assert!(from_rgb.contains("#00FF00"));
        Ok(())
    }

    #[test]
    fn cron_and_format_converters() -> Result<()> {
        let cron_out = run_cron_explain("*/15 9-17 * * 1-5", 3)?;
        assert!(cron_out.contains("Sonraki 3 çalışma zamanı"));
        assert!(run_cron_explain("hatali cron", 2).is_err());

        let json_in = r#"[{"ad":"Ali","yas":30},{"ad":"Ece","yas":25}]"#;
        let csv = run_format_convert(json_in, DataFormat::Json, DataFormat::Csv)?;
        assert!(csv.contains("ad,yas"));
        let back_json = run_format_convert(&csv, DataFormat::Csv, DataFormat::Json)?;
        assert!(back_json.contains("Ali"));

        let yaml = run_format_convert(
            r#"{"a":1,"b":"merhaba"}"#,
            DataFormat::Json,
            DataFormat::Yaml,
        )?;
        let toml_out = run_format_convert(&yaml, DataFormat::Yaml, DataFormat::Toml)?;
        assert!(toml_out.contains("a = 1"));
        Ok(())
    }

    #[test]
    fn qr_and_mock_generate_output() -> Result<()> {
        let qr = run_qr("https://example.com", None)?;
        assert!(qr.contains('█'));

        let mock_users = run_mock(MockKind::UsersJson, 2)?;
        let parsed: serde_json::Value = serde_json::from_str(&mock_users)?;
        assert_eq!(parsed.as_array().map(|a| a.len()), Some(2));
        Ok(())
    }

    #[test]
    fn archive_dedup_and_rename_roundtrip() -> Result<()> {
        let temp_root = unique_temp_dir("files_extra");
        let src_dir = temp_root.join("src");
        let zip_path = temp_root.join("paket.zip");
        let out_dir = temp_root.join("out");
        fs::create_dir_all(&src_dir)?;
        fs::write(src_dir.join("a.txt"), "ayni-icerik")?;
        fs::write(src_dir.join("b.txt"), "ayni-icerik")?;

        let dedup = run_dedup(src_dir.to_str().unwrap_or_default())?;
        assert_eq!(dedup.groups.len(), 1);
        assert_eq!(dedup.reclaimable_bytes, 11);

        let _ = run_archive(
            ArchiveAction::Create,
            src_dir.to_str().unwrap_or_default(),
            zip_path.to_str().unwrap_or_default(),
        )?;
        let _ = run_archive(
            ArchiveAction::Extract,
            zip_path.to_str().unwrap_or_default(),
            out_dir.to_str().unwrap_or_default(),
        )?;
        assert_eq!(fs::read_to_string(out_dir.join("a.txt"))?, "ayni-icerik");

        let preview = run_batch_rename(&RenameOptions {
            dir: out_dir.to_string_lossy().into_owned(),
            prefix: "pre_".into(),
            suffix: String::new(),
            find: String::new(),
            replace: String::new(),
            numbered: true,
            apply: false,
        })?;
        assert_eq!(preview.len(), 2);
        assert!(out_dir.join("a.txt").exists());

        let _ = run_batch_rename(&RenameOptions {
            dir: out_dir.to_string_lossy().into_owned(),
            prefix: "pre_".into(),
            suffix: String::new(),
            find: String::new(),
            replace: String::new(),
            numbered: true,
            apply: true,
        })?;
        assert!(out_dir.join("pre_001_a.txt").exists());

        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn jq_sql_curl_and_escape_work() -> Result<()> {
        let json = r#"{"users":[{"email":"ali@ornek.com"},{"email":"ece@ornek.com"}]}"#;
        assert!(run_jq(json, "users[0].email")?.contains("ali@ornek.com"));
        assert!(run_jq(json, "users.*.email")?.contains("ece@ornek.com"));

        let sql = run_sql_format(
            "select id, name from users where id = 1 and active = 1",
            false,
        );
        assert!(sql.contains("SELECT"));
        assert!(sql.contains("\nFROM"));
        assert!(sql.contains("\nWHERE"));

        let parsed = run_curl_parse("curl -X POST -H 'Content-Type: application/json' -d '{\"a\":1}' https://example.com/api")?;
        assert!(parsed.contains("--method post"));
        assert!(parsed.contains("https://example.com/api"));

        let esc = run_escape("<a & b>", EscapeKind::Html, false)?;
        assert_eq!(esc, "&lt;a &amp; b&gt;");
        assert_eq!(run_escape(&esc, EscapeKind::Html, true)?, "<a & b>");
        let uesc = run_escape("ğüş", EscapeKind::Unicode, false)?;
        assert_eq!(run_escape(&uesc, EscapeKind::Unicode, true)?, "ğüş");
        Ok(())
    }

    #[test]
    fn text_md_chmod_semver_and_hexdump() -> Result<()> {
        assert_eq!(
            run_text_tool("merhaba dunya", TextAction::Snake),
            "merhaba_dunya"
        );
        assert_eq!(
            run_text_tool("merhaba dunya", TextAction::Camel),
            "merhabaDunya"
        );
        assert_eq!(
            run_text_tool("merhaba dunya", TextAction::Kebab),
            "merhaba-dunya"
        );
        assert!(run_text_tool("b\na\nb", TextAction::Uniq).lines().count() == 2);

        let html = run_markdown_to_html("# Başlık\n\nMerhaba **dünya**");
        assert!(html.contains("<h1>Başlık</h1>"));
        assert!(html.contains("<strong>dünya</strong>"));

        let ch = run_chmod("755")?;
        assert!(ch.contains("rwxr-xr-x"));
        assert!(run_chmod("rwxr-x---")?.contains("750"));

        assert!(run_semver_compare("1.5.3", "^1.2.0")?.contains("Uyumlu"));
        assert!(run_semver_compare("2.0.0", "^1.2.0")?.contains("Uyumsuz"));
        assert!(run_semver_compare("1.2.0", "1.1.9")?.contains("daha yeni"));

        let dump = run_hexdump_bytes(b"Hello, Rust!", 64);
        assert!(dump.contains("48 65 6c 6c"));
        assert!(dump.contains("|Hello, Rust!|"));
        Ok(())
    }

    #[test]
    fn jwt_sign_verify_crypto_lookup_and_mac() -> Result<()> {
        let tok = run_jwt_sign(r#"{"sub":"42","role":"admin"}"#, "gizli")?;
        assert!(run_jwt_verify(&tok, "gizli")?);
        assert!(!run_jwt_verify(&tok, "yanlis")?);

        // RFC 4231 Test Case 2 (HMAC-SHA256)
        assert_eq!(
            run_hmac_sha256_hex("Jefe", "what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert!(run_password_strength("Tr0ub4dor&3!xyz").contains("bit"));
        assert!(run_lookup("404")?.contains("Not Found"));
        assert!(run_lookup("5432")?.contains("PostgreSQL"));

        let mac = run_mac_format("aa-bb-cc-dd-ee-ff")?;
        assert!(mac.contains("AA:BB:CC:DD:EE:FF"));
        assert!(mac.contains("aabb.ccdd.eeff"));
        assert_eq!(run_mac_generate(1)?.len(), 17);
        Ok(())
    }

    #[test]
    fn env_eol_split_join_and_clean() -> Result<()> {
        let temp_root = unique_temp_dir("files_more");
        fs::create_dir_all(temp_root.join("node_modules"))?;
        fs::write(temp_root.join(".env"), "A=1\nB=\nA=2\n")?;
        fs::write(temp_root.join(".env.example"), "A=x\nB=y\nC=z\n")?;
        fs::write(temp_root.join("line.txt"), "bir\r\niki\r\n")?;
        fs::write(temp_root.join("big.bin"), vec![7u8; 3000])?;

        let env_out = run_env_check(
            temp_root.join(".env").to_str().unwrap_or_default(),
            Some(temp_root.join(".env.example").to_str().unwrap_or_default()),
        )?;
        assert!(env_out.contains("C"));
        assert!(env_out.contains("Tekrarlanan"));

        assert!(run_eol(
            temp_root.join("line.txt").to_str().unwrap_or_default(),
            EolMode::Detect
        )?
        .contains("CRLF"));
        let _ = run_eol(
            temp_root.join("line.txt").to_str().unwrap_or_default(),
            EolMode::Lf,
        )?;
        assert!(run_eol(
            temp_root.join("line.txt").to_str().unwrap_or_default(),
            EolMode::Detect
        )?
        .contains("LF"));

        let parts_dir = temp_root.join("parts");
        let _ = run_split_file(
            temp_root.join("big.bin").to_str().unwrap_or_default(),
            1,
            parts_dir.to_str().unwrap_or_default(),
        )?;
        let joined = temp_root.join("joined.bin");
        let _ = run_join_files(
            parts_dir
                .join("big.bin.part001")
                .to_str()
                .unwrap_or_default(),
            joined.to_str().unwrap_or_default(),
        )?;
        assert_eq!(fs::read(&joined)?.len(), 3000);

        let clean_preview = run_clean_scan(temp_root.to_str().unwrap_or_default(), false)?;
        assert!(clean_preview.contains("node_modules"));

        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn url_unit_gitignore_and_config_roundtrip() -> Result<()> {
        let u = run_url_parse("https://example.com:8443/api/v1?a=1&b=hello#top")?;
        assert!(u.contains("Scheme   : https"));
        assert!(u.contains("Port     : 8443"));
        assert!(u.contains("a = 1"));
        assert!(u.contains("b = hello"));

        assert!(run_unit_convert(1.0, "KiB", "B")?.contains("1024 B"));
        assert!(run_unit_convert(0.0, "c", "f")?.contains("32 F"));
        assert!(run_unit_convert(2.0, "h", "m")?.contains("120 m"));
        assert!(run_unit_convert(1.0, "km", "m")?.contains("1000 m"));

        let gi = run_gitignore("rust,node")?;
        assert!(gi.contains("/target/"));
        assert!(gi.contains("node_modules/"));

        let temp_root = unique_temp_dir("config");
        let cfg_path = temp_root.join("state.json");
        let cfg = GuiConfig {
            dark_mode: true,
            language: "en".to_string(),
            favorites: vec!["Json".to_string(), "Subnet".to_string()],
            history: vec![SavedHistoryEntry {
                tool_id: "Json".to_string(),
                tool_label: "JSON".to_string(),
                time: "12:00:00".to_string(),
                status: "Formatla".to_string(),
                is_error: false,
                output: "{}".to_string(),
            }],
            vector: SavedVectorSettings::default(),
            presets: Vec::new(),
            open_tabs: Vec::new(),
            recent_editor_dirs: vec!["/tmp/demo".to_string()],
            last_editor_dir: Some("/tmp/demo".to_string()),
            last_editor_files: vec!["/tmp/demo/main.rs".to_string()],
            editor_font_size: Some(14.0),
            ..Default::default()
        };
        save_gui_config_to(&cfg_path, &cfg)?;
        let loaded = load_gui_config_from(&cfg_path)?;
        assert!(loaded.dark_mode);
        assert_eq!(loaded.favorites.len(), 2);
        assert_eq!(loaded.history.len(), 1);
        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn resolve_text_or_file_handles_both_modes() -> Result<()> {
        assert_eq!(
            resolve_text_or_file(Some("merhaba".into()), None, "test")?,
            "merhaba"
        );
        assert!(resolve_text_or_file(None, None, "test").is_err());

        let temp_root = unique_temp_dir("resolve_input");
        fs::create_dir_all(&temp_root)?;
        let f = temp_root.join("girdi.txt");
        fs::write(&f, "dosyadan okundu")?;
        let loaded = resolve_text_or_file(
            Some("yoksayilacak".into()),
            Some(f.to_str().unwrap_or_default()),
            "test",
        )?;
        assert_eq!(loaded, "dosyadan okundu");
        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn vector_url_normalization_and_ids() -> Result<()> {
        assert_eq!(normalize_qdrant_url(""), DEFAULT_QDRANT_URL);
        assert_eq!(
            normalize_qdrant_url("http://127.0.0.1:6333///"),
            "http://127.0.0.1:6333"
        );
        assert_eq!(
            normalize_embeddings_url("http://localhost:11434"),
            "http://localhost:11434/v1/embeddings"
        );
        assert_eq!(
            normalize_embeddings_url("https://api.openai.com/v1/"),
            "https://api.openai.com/v1/embeddings"
        );
        assert_eq!(
            normalize_embeddings_url("http://localhost:11434/v1/embeddings"),
            "http://localhost:11434/v1/embeddings"
        );

        let uuid1 = deterministic_uuid_from_seed("doc-1");
        let uuid2 = deterministic_uuid_from_seed("doc-1");
        assert_eq!(uuid1, uuid2);
        assert!(is_valid_uuid(&uuid1));
        assert!(!is_valid_uuid("not-a-uuid"));

        let ids = parse_vector_ids("42, ozel-id, 550e8400-e29b-41d4-a716-446655440000")?;
        assert_eq!(ids.len(), 3);
        assert_eq!(ids[0], VectorId::Number(42));
        match &ids[1] {
            VectorId::String(s) => assert!(is_valid_uuid(s)),
            VectorId::Number(_) => anyhow::bail!("ozel-id UUID string olmalıydı"),
        }
        assert_eq!(
            ids[2],
            VectorId::String("550e8400-e29b-41d4-a716-446655440000".to_string())
        );
        Ok(())
    }

    #[test]
    fn vector_chunking_handles_turkish_utf8_and_overlap() -> Result<()> {
        let sample = "Türkçe metin parçalama testi: ğüşiöç karakterleri güvenli bölünmeli ve örtüşme düzgün çalışmalı.";
        let chunks = chunk_text(sample, 32, 8, Some("not.md"))?;
        assert!(chunks.len() >= 3);
        for (i, c) in chunks.iter().enumerate() {
            assert_eq!(c.index, i);
            assert!(is_valid_uuid(&c.id));
            assert_eq!(c.source.as_deref(), Some("not.md"));
            assert!(!c.text.is_empty());
        }
        let jsonl = format_chunks_jsonl(&chunks)?;
        assert_eq!(jsonl.lines().count(), chunks.len());
        assert!(chunk_text("deneme", 0, 0, None).is_err());
        assert!(chunk_text("deneme", 10, 10, None).is_err());
        assert!(chunk_text("   ", 10, 2, None)?.is_empty());
        Ok(())
    }

    #[test]
    fn vector_points_parsing_and_cosine() -> Result<()> {
        let wrapped = r#"{"points":[{"id":1,"vector":[1.0,0.0],"payload":{"a":1}},{"id":"dok-2","vector":[0.0,1.0]}]}"#;
        let pts = parse_points_input(wrapped)?;
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[0].id, VectorId::Number(1));
        assert!(matches!(pts[1].id, VectorId::String(ref s) if is_valid_uuid(s)));

        let jsonl = r#"{"id":10,"vector":[0.5,0.5]}
{"id":11,"vector":[0.1,0.9],"payload":{"tag":"test"}}"#;
        assert_eq!(parse_points_input(jsonl)?.len(), 2);

        // Windows PowerShell / Notepad UTF-8 BOM desteği
        let with_bom = "\u{feff}[{\"id\":7,\"vector\":[0.2,0.8]}]";
        assert_eq!(parse_points_input(with_bom)?[0].id, VectorId::Number(7));

        // Vektör boyut uyuşmazlığı
        let mismatch = r#"[{"id":1,"vector":[1.0,0.0]},{"id":2,"vector":[1.0,0.0,0.0]}]"#;
        assert!(parse_points_input(mismatch).is_err());

        let v = parse_float_vector("[1, 0, -1.5]")?;
        assert_eq!(v, vec![1.0, 0.0, -1.5]);
        assert_eq!(parse_float_vector("0.5, 0.25")?, vec![0.5, 0.25]);
        assert!(parse_float_vector("abc").is_err());

        let sim_same = cosine_similarity(&[1.0, 2.0, 3.0], &[1.0, 2.0, 3.0])?;
        assert!((sim_same - 1.0).abs() < 1e-6);
        let sim_orth = cosine_similarity(&[1.0, 0.0], &[0.0, 1.0])?;
        assert!(sim_orth.abs() < 1e-6);
        assert!(cosine_similarity(&[1.0], &[1.0, 2.0]).is_err());
        Ok(())
    }

    #[test]
    fn rag_structured_chunking_urls_and_context_builder() -> Result<()> {
        assert_eq!(
            normalize_chat_url("http://localhost:11434"),
            "http://localhost:11434/v1/chat/completions"
        );
        assert_eq!(
            normalize_chat_url("http://localhost:11434/v1/embeddings"),
            "http://localhost:11434/v1/chat/completions"
        );
        assert_eq!(
            normalize_models_url("http://localhost:11434/v1/chat/completions"),
            "http://localhost:11434/v1/models"
        );

        let md = "# Kurulum\nRust kurulur.\n\n## Çalıştırma\nCargo run kullanılır.";
        let chunks = chunk_text_structured(md, 200, 20, Some("rehber.md"))?;
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].heading.as_deref(), Some("Kurulum"));
        assert_eq!(chunks[1].heading.as_deref(), Some("Çalıştırma"));

        let stats = estimate_chunk_stats(&chunks);
        assert_eq!(stats.chunk_count, 2);
        assert!(stats.estimated_tokens > 0);

        let search_resp = serde_json::json!({
            "result": [
                {
                    "id": "a",
                    "score": 0.85,
                    "payload": {
                        "source": "rehber.md",
                        "chunk_index": 0,
                        "heading": "Kurulum",
                        "text": "Rust kurulur."
                    }
                },
                {
                    "id": "b",
                    "score": 0.12,
                    "payload": {
                        "source": "diger.md",
                        "text": "Alakasız."
                    }
                }
            ]
        });
        let hits = extract_rag_hits(&search_resp, 0.3);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rank, 1);

        let ctx = rag_build_context(&hits);
        assert!(ctx.contains("#### [Kaynak 1] `rehber.md`"));
        assert!(ctx.contains("bölüm: Kurulum"));

        // Açık kalan kod bloğu (chunk ortasından bölünmüş) otomatik kapatılmalı
        let unclosed_hits = vec![RagSourceHit {
            rank: 1,
            id: "x".into(),
            score: 0.9,
            source: "not.md".into(),
            chunk_index: Some(0),
            heading: None,
            text: "```sql\nSELECT 1;".into(),
        }];
        let fixed_ctx = rag_build_context(&unclosed_hits);
        assert_eq!(
            fixed_ctx
                .lines()
                .filter(|l| l.trim() == "```" || l.trim() == "```sql")
                .count(),
            2
        );

        // Önceki parçadan devralınan yetim kapanış ``` varsa başa ``` eklenmeli
        let orphan_hits = vec![RagSourceHit {
            rank: 2,
            id: "y".into(),
            score: 0.8,
            source: "mysql_restart.md".into(),
            chunk_index: Some(2),
            heading: None,
            text: "STOP GROUP_REPLICATION;\n\n```\n\n*Verification:* OK\n\n```sql\nSTART GROUP_REPLICATION;\n```".into(),
        }];
        let orphan_ctx = rag_build_context(&orphan_hits);
        assert!(orphan_ctx.contains("```\nSTOP GROUP_REPLICATION;"));
        assert_eq!(
            orphan_ctx
                .lines()
                .filter(|l| l.trim_start().starts_with("```"))
                .count(),
            4
        );

        // Kaçışlı Markdown (Notion / Docs kopyala-yapıştır) temizlenmeli, Windows yolları korunmalı
        let escaped =
            "2\\. \\*\\*Başlık:\\*\\*\r\n\r\n\r\n\r\nSET group\\_replication=ON;\nC:\\Users\\med\\not.md";
        let cleaned = normalize_markdown_display(escaped);
        assert!(cleaned.contains("2. **Başlık:**"));
        assert!(cleaned.contains("SET group_replication=ON;"));
        assert!(cleaned.contains(r"C:\Users\med\not.md"));
        assert!(!cleaned.contains("\n\n\n"));

        let prompt = rag_build_prompt("Rust nasıl kurulur?", &hits);
        assert!(prompt.contains("### Kaynaklar"));
        assert!(prompt.contains("### Soru"));

        let filter = build_source_filter("rehber.md");
        assert_eq!(filter["must"][0]["key"], "source");

        // Eski GuiConfig JSON'unda `vector` alanı yokken sorunsuz yüklenmeli
        let legacy: GuiConfig =
            serde_json::from_str(r#"{"dark_mode":true,"favorites":[],"history":[]}"#)?;
        assert!(legacy.dark_mode);
        assert!(legacy.vector.qdrant_url.is_empty());
        Ok(())
    }

    #[test]
    fn sse_delta_parsing_works() {
        assert_eq!(parse_sse_chat_delta(""), None);
        assert_eq!(parse_sse_chat_delta(": keep-alive"), None);
        assert_eq!(parse_sse_chat_delta("data: [DONE]"), None);
        assert_eq!(
            parse_sse_chat_delta(r#"data: {"choices":[{"delta":{"content":"Merhaba"}}]}"#),
            Some("Merhaba".to_string())
        );
        assert_eq!(
            parse_sse_chat_delta(r#"data: {"choices":[{"delta":{}}]}"#),
            None
        );
        assert_eq!(
            parse_sse_chat_delta(r#"data: {"choices":[{"message":{"content":"Tam yanıt"}}]}"#),
            Some("Tam yanıt".to_string())
        );
    }

    #[test]
    fn secrets_scan_detects_and_masks() -> Result<()> {
        let temp_root = unique_temp_dir("secrets");
        fs::create_dir_all(&temp_root)?;
        let f = temp_root.join("sample.env");
        fs::write(
            &f,
            "AWS_KEY=AKIAIOSFODNN7EXAMPLE\nPASSWORD=\"your_placeholder_here\"\nREAL_TOKEN=\"super_secret_prod_987654\"\n",
        )?;
        let report = run_secrets_scan(&temp_root, 50)?;
        assert_eq!(report.scanned_files, 1);
        assert!(report.findings.iter().any(|x| x.rule == "AWS Access Key"));
        assert!(report
            .findings
            .iter()
            .all(|x| !x.masked_match.contains("super_secret_prod_987654")));
        let formatted = format_secrets_report(&report);
        assert!(formatted.contains("AWS Access Key"));
        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn tail_snapshot_reads_last_lines_and_filters() -> Result<()> {
        let temp_root = unique_temp_dir("tail");
        fs::create_dir_all(&temp_root)?;
        let log_file = temp_root.join("app.log");
        fs::write(
            &log_file,
            "INFO start\nWARN slow query\nERROR disk full\nINFO ok\nerror timeout\n",
        )?;
        let out = run_tail_snapshot(&TailOptions {
            path: log_file,
            lines: 10,
            filter: Some("error".to_string()),
            ignore_case: true,
        })?;
        assert!(out.contains("[L3] ERROR disk full"));
        assert!(out.contains("[L5] error timeout"));
        assert!(!out.contains("INFO start"));
        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }

    #[test]
    fn plugin_manifest_discovery_and_sample() -> Result<()> {
        let temp_root = unique_temp_dir("plugins");
        fs::create_dir_all(&temp_root)?;
        let sample_dir = create_sample_plugin(&temp_root)?;
        assert!(sample_dir.join("plugin.json").is_file());

        let mut map = std::collections::BTreeMap::new();
        discover_plugins_in_dir(&temp_root, &mut map);
        assert!(map.contains_key("hello-plugin"));
        let p = &map["hello-plugin"];
        assert_eq!(p.manifest.version, "1.0.0");
        assert!(!p.manifest.params.is_empty());
        assert_eq!(p.manifest.params[0].effective_kind(), "text");

        let file_param = PluginParam {
            name: "csv_in".to_string(),
            label: "Veri Dosyası".to_string(),
            label_en: String::new(),
            flag: "--in".to_string(),
            default: String::new(),
            required: false,
            placeholder: "veri.csv".to_string(),
            kind: String::new(),
        };
        assert_eq!(file_param.effective_kind(), "file");

        let dir_param = PluginParam {
            name: "repo".to_string(),
            label: "Repo Klasörü".to_string(),
            label_en: String::new(),
            flag: "--repo".to_string(),
            default: ".".to_string(),
            required: false,
            placeholder: ".".to_string(),
            kind: String::new(),
        };
        assert_eq!(dir_param.effective_kind(), "dir");

        let save_param = PluginParam {
            name: "output".to_string(),
            label: "Çıktı Görseli".to_string(),
            label_en: String::new(),
            flag: "--output".to_string(),
            default: String::new(),
            required: false,
            placeholder: "out.webp".to_string(),
            kind: String::new(),
        };
        assert_eq!(save_param.effective_kind(), "save_file");

        let explicit_text = PluginParam {
            name: "db".to_string(),
            label: "Veritabanı Adı".to_string(),
            label_en: String::new(),
            flag: "--db".to_string(),
            default: "mydb".to_string(),
            required: false,
            placeholder: "mydb".to_string(),
            kind: "text".to_string(),
        };
        assert_eq!(explicit_text.effective_kind(), "text");

        let env_status = check_plugin_requirements(p);
        assert!(env_status.platform_ok);
        assert!(!env_status.supported_platforms.is_empty());

        let mut missing_plugin = p.clone();
        missing_plugin.manifest.requires = vec!["__med_cli_nonexistent_tool__".to_string()];
        let missing_status = check_plugin_requirements(&missing_plugin);
        assert!(!missing_status.ready);
        assert!(missing_status
            .missing_deps
            .contains(&"__med_cli_nonexistent_tool__".to_string()));

        fs::remove_dir_all(&temp_root)?;
        Ok(())
    }
}
