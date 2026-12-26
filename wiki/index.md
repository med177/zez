# zez LLM Wiki — İndeks

Bu dizin, `zez` projesinde çalışan geliştiriciler ve AI agent'lar için **tek bilgi ve ilerleyiş merkezidir** (Karpathy LLM Wiki deseni).

> **Agent kuralı:** Bir göreve başlamadan önce bu dosyayı oku; ardından yalnızca görevin gerektirdiği sayfalara git. İş bitince [log.md](log.md) ve ilgili sayfaları güncelle.

## Temel Sayfalar
- [architecture.md](architecture.md) — Ortak çekirdek (`src/tools/`), modüler CLI (`src/cli/`) ve GUI (`crates/zez-gui/src/`) mimari sınırları ile modül haritası.
- [lessons-learned.md](lessons-learned.md) — Yaşanıp çözülen gerçek hatalar, GPUI odak/kısayol tuzakları ve canlı test dersleri.
- [log.md](log.md) — Kronolojik geliştirme, karar ve plan günlüğü (yalnızca sona eklenir).
- [backlog.md](backlog.md) — Henüz plana dönüşmemiş fikirler, bilinen eksikler ve teknik borçlar.

## Araç Grupları
- [tools/network.md](tools/network.md) — Ağ & Güvenlik araçları (24 araç: HTTP, DNS, TLS, tarama, proxy, GraphQL).
- [tools/files.md](tools/files.md) — Dosya & Sistem araçları (24 araç: hash, sync, şifreleme, görsel/EXIF, PDF, tree, replace).
- [tools/devtools.md](tools/devtools.md) — Geliştirici Araçları & Otomasyon (34 araç: JSON, CSV, bits, fake, snippet, git, docker, pipe).
- [tools/rag.md](tools/rag.md) — Qdrant REST + sunucusuz SQLite vektör DB (`LocalVectorDb`), hibrit BM25+vektör (RRF) ve belge ingest.
- [tools/plugins.md](tools/plugins.md) — Harici eklenti sistemi, JSON Schema doğrulama, izin onayı ve `wasmi` WASM sandbox.

## Mimari Kararlar (ADR)
- [decisions/0001-shared-core-and-modular-interfaces.md](decisions/0001-shared-core-and-modular-interfaces.md) — Tek çekirdek kütüphane, ince ve modüler CLI/GUI arayüz katmanları.
- [decisions/0002-sqlite-local-rag-and-hybrid-rrf.md](decisions/0002-sqlite-local-rag-and-hybrid-rrf.md) — Sunucusuz RAG için `rusqlite` (bundled) + BM25/vektör RRF hibrit arama seçimi.
- [decisions/0003-wasm-sandbox-and-plugin-permissions.md](decisions/0003-wasm-sandbox-and-plugin-permissions.md) — Eklentilerde izin beyanı (`--allow-perms`) ve yakıt sınırlı `wasmi` sandbox.
- [decisions/0004-sqlite-fts5-and-wal.md](decisions/0004-sqlite-fts5-and-wal.md) — Yerel SQLite RAG için WAL, FTS5 aday ön-elemesi ve sıfır-tahsis cosine taraması.
- [decisions/0005-release-gui-profile.md](decisions/0005-release-gui-profile.md) — Root `zez` boyut profili korunarak GUI çalışma zamanı için ayrı `[profile.release-gui]` (`opt-level = 3`, `lto = "thin"`).

## Planlar
- [plans/_template.md](plans/_template.md) — Yeni geliştirme istekleri için standart plan şablonu.
- [plans/2026-12-24-roadmap-completion.md](plans/2026-12-24-roadmap-completion.md) — `[tamamlandı]` Modüler CLI/GUI, 21 yeni araç sayfası, yerel RAG, WASM eklentileri, tray/kısayol, CI ve testler (`92b0b25`).
- [plans/2026-12-24-local-ingest-dir-and-fmt.md](plans/2026-12-24-local-ingest-dir-and-fmt.md) — `[tamamlandı]` Yerel SQLite RAG `local-ingest-dir` ve workspace `cargo fmt` uyumu.
- [plans/2026-12-24-vector-split-tray-i18n-wiki-ci.md](plans/2026-12-24-vector-split-tray-i18n-wiki-ci.md) — `[tamamlandı]` İngilizce `AGENTS.md`, `forms_vector.rs` 3'lü bölme, tray i18n ve wiki link CI kontrolü.
- [plans/2026-12-24-init-wasm-and-pipe-workflow.md](plans/2026-12-24-init-wasm-and-pipe-workflow.md) — `[tamamlandı]` `plugin init-wasm` şablonu ve `pipe --workflow` dosya desteği.
- [plans/2026-12-24-per-page-roadmap-and-presets.md](plans/2026-12-24-per-page-roadmap-and-presets.md) — `[tamamlandı]` Sayfa bazlı `RoadmapState`, tüm formlara `presets` ve `0.2.0` sürüm hazırlığı.
- [plans/2026-12-24-startup-loader.md](plans/2026-12-24-startup-loader.md) — `[tamamlandı]` İlk açılış yükleme ekranı (`AppShell` loader) ve arka plan başlatma/config yazma.
- [plans/2026-12-24-code-editor-and-launcher.md](plans/2026-12-24-code-editor-and-launcher.md) — `[tamamlandı]` Yerleşik `tree-sitter` Kod Editörü ve açılış Seçim Splash Ekranı (Araç Kutusu / Editör).
- [plans/2026-12-25-vscode-file-icons.md](plans/2026-12-25-vscode-file-icons.md) — `[tamamlandı]` Kod editörü dosya ağacında doğrudan VS Code Material Icon Theme (ve diğer `contributes.iconThemes`) SVG desteği.
- [plans/2026-12-25-persistent-ui-state.md](plans/2026-12-25-persistent-ui-state.md) — `[tamamlandı]` Kalıcı görünüm ayarları, pencere/panel yerleşimi ve Araç Kutusu ağaç menüsü/favori durumu.
- [plans/2026-12-25-editor-productivity-roadmap.md](plans/2026-12-25-editor-productivity-roadmap.md) — `[tamamlandı]` Kod editörü 4 paketlik kullanışlılık ve yetenek yol haritası (Paket 1–4).
- [plans/2026-12-25-vscode-git-panel.md](plans/2026-12-25-vscode-git-panel.md) — `[tamamlandı]` VS Code tarzı Git Kaynak Kontrol paneli (Stage/Unstage/Discard/Commit/Sync) ve editör içi renkli Diff görünümü.
- [plans/2026-12-25-vscode-activity-bar-and-sbs-diff.md](plans/2026-12-25-vscode-activity-bar-and-sbs-diff.md) — `[tamamlandı]` VS Code Activity Bar, alt commit geçmişi ve yan yana renkli Diff görünümü.
- [plans/2026-12-25-git-sync-rules-and-tooltips.md](plans/2026-12-25-git-sync-rules-and-tooltips.md) — `[tamamlandı]` Git Sync kuralları, buton aktif/pasif mantığı ve tooltip ipuçları.
- [plans/2026-12-25-search-sidebar-and-github-actions.md](plans/2026-12-25-search-sidebar-and-github-actions.md) — `[tamamlandı]` VS Code tarzı sol arama paneli ve GitHub Actions paneli.
- [plans/2026-12-25-vscode-github-actions-parity.md](plans/2026-12-25-vscode-github-actions-parity.md) — `[tamamlandı]` VS Code tarzı GitHub Actions ağacı (`Current Branch → job → step`), alt `Workflows` ve `Settings` (`Environments`, `Secrets`, `Variables`).
- [plans/2026-12-26-editor-file-previews.md](plans/2026-12-26-editor-file-previews.md) — `[tamamlandı]` Kod editörü dosya önizleme (Markdown, HTML, SVG, Görsel, PDF) ve üst sağ önizleme kontrolleri.
- [plans/2026-12-26-editor-zoom-and-autoscroll.md](plans/2026-12-26-editor-zoom-and-autoscroll.md) — `[tamamlandı]` Kod editörü orta alanda `Ctrl+MouseScroll` zoom (kod + tüm önizlemeler) ve orta tuş otomatik kaydırma kilidi.
- [plans/2026-12-26-performance-optimization.md](plans/2026-12-26-performance-optimization.md) — `[tamamlandı]` Uygulama geneli performans iyileştirme yol haritası (Faz 1–5 tamamlandı).
- [plans/2026-12-26-vscode-settings-and-keybindings.md](plans/2026-12-26-vscode-settings-and-keybindings.md) — `[tamamlandı]` VS Code tarzı `settings.json`, `keybindings.json`, Preferences UI ve güvenilir kısayol yönlendiricisi.
- [plans/2026-12-26-in-app-file-manager.md](plans/2026-12-26-in-app-file-manager.md) — `[tamamlandı]` Kod editörü Activity Bar butonu ve orta alanda Windows Explorer benzeri uygulama içi dosya yöneticisi.
- [plans/2026-12-26-file-manager-hardening-and-perf.md](plans/2026-12-26-file-manager-hardening-and-perf.md) — `[tamamlandı]` Dosya yöneticisi güvenlik/doğruluk düzeltmeleri, UI blokaj kaldırma, sanallaştırma ve modüler bölme (Paket A + B).
- [plans/2026-12-26-file-manager-persistent-view-state.md](plans/2026-12-26-file-manager-persistent-view-state.md) — `[tamamlandı]` Dosya yöneticisi görünüm modu, sıralama, gizli dosya ve Özellikler paneli ayarlarının kalıcı saklanması.
