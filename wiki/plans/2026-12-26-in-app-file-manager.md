# Plan: Kod Editörü İçi Dosya Yöneticisi (Explorer)

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-26
- **Dal / Commit:** `main`
- **Etkilenen Alanlar:** `src/tools/file_manager.rs`, `src/tools/mod.rs`, `src/lib.rs`, `crates/zez-gui/src/editor_file_manager_ui.rs`, `crates/zez-gui/src/editor_git_ui.rs`, `crates/zez-gui/src/editor_view.rs`, `crates/zez-gui/src/editor_actions.rs`, `crates/zez-gui/src/main.rs`

## Amaç
Kod editörünün sol dikey Activity Bar'ında Ayarlar (`ed-act-settings`) ikonunun hemen üzerine bir buton ekleyerek, orta alanda Windows Explorer benzeri uygulama içi bir dosya yöneticisi açmak. Kullanıcı bu görünümde dizinleri ve sürücüleri gezebilir, ada/tarihe/türe/boyuta göre sıralayabilir, filtreleyebilir, temel dosya işlemlerini (kopyala, kes, yapıştır, yeni klasör/dosya, yeniden adlandır, sil) yapabilir ve dosyaları editörde veya sistem varsayılan uygulamasıyla açabilir.

## Kapsam
- **Dahil:**
  - `src/tools/file_manager.rs`: Çekirdek dosya yöneticisi mantığı (sürücüler, hızlı erişim, dizin listeleme, sıralama, filtreleme, yinelemeli kopyala/kes/yapıştır, benzersiz ad üretimi, sistemde aç / Explorer'da göster).
  - `crates/zez-gui/src/editor_file_manager_ui.rs`: Bağımsız GPUI Explorer orta alan bileşeni.
  - Activity Bar'da Ayarlar ikonunun üzerinde `ed-act-file-manager` butonu.
  - Birim testleri.
- **Hariç:**
  - CLI alt komutu eklenmesi (mevcut `files` araçları yeterli).
  - Sürükle-bırak ile dosya taşıma (sonraki iterasyona bırakıldı).

## Adımlar
- [x] 1. Mimari inceleme ve plan oluşturma.
- [x] 2. `src/tools/file_manager.rs` çekirdek modülü ve `src/lib.rs` re-export.
- [x] 3. `crates/zez-gui/src/editor_file_manager_ui.rs` modülü.
- [x] 4. Activity Bar butonu ve `CodeEditorView` entegrasyonu.
- [x] 5. `cargo fmt --check`, `cargo check --workspace`, `cargo test -p zez`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo build -p zez-gui`.
- [x] 6. Wiki kapanışı.

## Kararlar & Notlar
- Çekirdek iş mantığı `AGENTS.md` kuralına uygun olarak `src/tools/file_manager.rs` altında tutuldu ve `src/lib.rs` üzerinden dışa aktarıldı.
- Dosya yöneticisi `CodeEditorView` içinde orta alanı (`render_editor_body`) `active_diff` desenine benzer şekilde devralır; bir dosya editörde açıldığında otomatik olarak dosya sekmesine geçer.

## Doğrulama
- [x] `cargo check --workspace` (0 uyarı)
- [x] `cargo test -p zez file_manager` (2/2 geçti)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo build -p zez-gui` (0 uyarı)
- [x] `cargo fmt --check` (0 fark)

## Sonuç
Activity Bar'da Ayarlar ikonunun hemen üzerine `ed-act-file-manager` butonu eklendi; orta alanda Windows Explorer benzeri uygulama içi dosya yöneticisi (`src/tools/file_manager.rs` + `crates/zez-gui/src/editor_file_manager_ui.rs`) devreye alındı. Özet `wiki/log.md` dosyasına işlendi.
