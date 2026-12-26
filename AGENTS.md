# AGENTS.md

Guide for coding agents working in the `zez` repository.

## Project Overview

`zez` is a Rust (Edition 2021) Cargo workspace where the CLI and desktop GUI share a single core library (`src/lib.rs` and `src/tools/*`):

- `zez` (root package): Shared core library (`src/lib.rs`, `src/tools/`) and modular CLI (`src/main.rs`, `src/cli/*`, global `--json` output envelope, streaming NDJSON support, and `completions`). Keep size-focused `[profile.release]` (`strip = true`, `lto = true`, `opt-level = "z"`) for this crate.
- `crates/zez-gui`: Modular `gpui-kit` desktop app (**87 pages**, system tray + global hotkey `Ctrl+Alt+Z`, tabbed workspace, saved presets, running-task cancel/status bar, drag-and-drop, collapsible icon sidebar groups, **TUR/ENG** bilingual UI, persistent favorites/history/theme/language/vector settings/tabs/presets, `Ctrl+K` command palette, table view, Markdown output, live CLI command preview, clipboard copy, and save-to-file).

Current tools (`src/tools/`):
- **Network & Security (`network.rs`, `network_extra.rs`, `network_more.rs`, `extras.rs`, `network_roadmap.rs` — 24 tools):** `request`, `ping`, `port`, `download`, `dns`, `tls`, `headers`, `ip`, `subnet`, `whois`, `serve`, `bench`, `lookup`, `mac`, `probe`, `ws`, `crypto` (`hmac`, `pbkdf2`, `strength`), `port-proc`, `traceroute`, `scan`, `speedtest`, `mail-check`, `proxy`, `graphql`
- **Files & System (`files.rs`, `files_extra.rs`, `files_more.rs`, `extras.rs`, `files_roadmap.rs` — 24 tools):** `copy`, `hash`, `search`, `du`, `archive`, `dedup`, `rename`, `watch`, `sysinfo`, `env`, `eol`, `loc`, `split`, `ps`, `clean`, `clip`, `secrets`, `tail`, `sync`, `encrypt`, `decrypt`, `image`, `pdf`, `tree`, `replace`
- **Developer Tools & Automation (`devtools.rs`, `devtools_extra.rs`, `devtools_more.rs`, `devtools_plus.rs`, `devtools_roadmap.rs`, `pipeline.rs` — 34 tools):** `json`, `encode`, `jwt`, `jwt-sign`, `gen` (`uuid`, `password`), `time`, `regex`, `diff`, `convert` (`number`, `color`), `cron`, `format`, `qr`, `mock`, `jq`, `sql`, `curl`, `escape`, `text`, `md`, `chmod`, `semver`, `hexdump`, `url`, `cert` (local PEM/DER), `unit`, `gitignore`, `csv`, `bits`, `fake`, `snippet`, `git`, `env-diff`, `docker`, `pipe`
- **Vector DB & RAG (`vector.rs`, `vector_roadmap.rs` — 1 CLI group / 4 GUI pages):** Qdrant REST + serverless local SQLite (`LocalVectorDb`) backend, hybrid BM25 + vector search (RRF), reranker, PDF/DOCX/HTML text extraction, chat history, and streaming (`collections`, `info`, `create`, `delete-collection`, `upsert`, `get`, `scroll`, `delete-points`, `chunk`, `embed`, `ingest`, `ingest-dir`, `sources`, `delete-source`, `models`, `search`, `ask`, `local-ingest`, `local-ingest-dir`, `local-ask`, `local-sources`, `local-delete-source`)
- **Plugin System (`plugins.rs`, `plugins_extra.rs`, `schemas/plugin.schema.json`):** `plugin` (`list`, `dir`, `info`, `init-sample`, `install`, `validate`, `run`, `run-wasm`), permission declaration/approval (`--allow-perms`), and fuel-limited `wasmi` WASM sandbox runner
- **Persistent GUI Config (`config.rs`):** `GuiConfig` (`dark_mode`, `language`, `favorites`, `history`, `vector`, `presets`, `open_tabs` — API keys are never written to disk)

## Directory Layout

- `Cargo.toml` / `Cargo.lock`: Workspace and root package (`zez`) manifest (`reqwest 0.12`, `aes-gcm`, `argon2`, `csv`, `ignore`, `image`, `kamadak-exif`, `lopdf`, `rusqlite` bundled, `wasmi`)
- `src/lib.rs`: Public re-exports (`pub use tools::...`) and unit tests
- `src/tools/{mod,config,network,network_extra,network_more,network_roadmap,files,files_extra,files_more,files_roadmap,devtools,devtools_extra,devtools_more,devtools_plus,devtools_roadmap,extras,pipeline,plugins,plugins_extra,vector,vector_roadmap}.rs`
- `src/main.rs` and `src/cli/{mod,output,prelude,net,files,dev,pipe,plugin,vector}.rs`: Modular CLI layer and global `--json` output envelope
- `crates/zez-gui/src/{main,prelude,startup,app,app_actions,presets,tray,ui_fields,ui_header,ui_output,ui_palette,ui_root,ui_sidebar,i18n,page,cli_preview,table_view,theme,forms_*}.rs`: Modular GPUI Kit UI
- `schemas/plugin.schema.json`: Plugin manifest JSON Schema
- `tests/{cli_integration,roadmap_core}.rs`: Offline end-to-end CLI integration and core tests
- `.github/workflows/{ci,release}.yml`: CI checks and Windows/Linux/macOS CLI+GUI release workflows
- `wiki/`: Project LLM Wiki (single entry point for context, plans, ADRs, and changelog)

## Build & Verification Commands

This environment runs Windows (PowerShell 5.1). Chain commands with `;` instead of `&&` and check `$LASTEXITCODE`.

```powershell
cargo check --workspace
cargo build -p zez
cargo build -p zez --release
cargo build -p zez-gui
cargo test -p zez
cargo clippy -p zez --all-targets -- -D warnings
cargo fmt --check
```

For live Windows GUI smoke-testing (UI Automation/AccessKit clicks, DPI-aware screenshots, and stderr/backtrace capture) after changing `crates/zez-gui/src/`, follow [.agents/skills/zez-gui-test/SKILL.md](.agents/skills/zez-gui-test/SKILL.md).

## LLM Wiki Workflow (`wiki/`)

This repository uses the `wiki/` directory (Karpathy LLM Wiki pattern) so AI agents can track context and progress in one place:

1. **Start:** Instead of scanning the entire repo, read [wiki/index.md](wiki/index.md) and [wiki/lessons-learned.md](wiki/lessons-learned.md) first; then open only the relevant `wiki/tools/*`, `wiki/decisions/*`, `wiki/plans/*`, or `wiki/architecture.md` pages.
2. **Request → Plan:** For any new feature or multi-step change, copy [wiki/plans/_template.md](wiki/plans/_template.md) into `wiki/plans/YYYY-MM-DD-topic.md` and link it from `wiki/index.md`.
3. **Decisions (ADR):** Record non-trivial technical choices as short ADRs under `wiki/decisions/` (why X over Y?).
4. **Lessons learned:** Whenever you hit and resolve a non-obvious bug, API pitfall, focus/shortcut issue, or failed assumption (especially caught during live testing), append a concise **English** bullet (symptom + rule only, keep the file short and prune obsolete entries) to [wiki/lessons-learned.md](wiki/lessons-learned.md) so future sessions never repeat it.
5. **Close:** When finished, mark the plan `tamamlandı`, record verification results, append a single summary entry to the bottom of [wiki/log.md](wiki/log.md), and update affected `wiki/tools/*`, `wiki/backlog.md`, `wiki/lessons-learned.md`, and `wiki/index.md` pages.
6. **No bloat:** Never paste code line-by-line into the wiki; keep boundaries, decisions, active plans, and verification summaries concise.

## Coding Rules

- **User-facing language:** CLI/GUI outputs, error messages, new user docs, and code comments must be in **Turkish**.
- **Shared core:** Put all business logic in `src/tools/` and re-export from `src/lib.rs`; keep `src/main.rs`, `src/cli/`, and `crates/zez-gui/src/` as thin interface layers.
- **Error handling:** Use `anyhow::Result`, `anyhow::bail!`, and `anyhow::anyhow!`; avoid `unwrap()`/`expect()` in production paths.
- **CLI conventions:** Use `clap` derive macros and the global `--json`-compatible `out!` / `outp!` / `emit_data` helpers.
- **Release profile:** Preserve `[profile.release]` (`strip = true`, `lto = true`, `opt-level = "z"`) in `Cargo.toml`.
- **Network tests:** Never hit the external network in automated tests; use the local `run_serve` server.
- **Formatting:** Always run `cargo fmt --check` before closing a task (`cargo fmt --all` if needed).
