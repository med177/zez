# Plan: Dosya Yöneticisi Kalıcı Görünüm ve Sıralama Ayarları

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-26
- **Dal / Commit:** mevcut çalışma ağacı
- **Etkilenen Alanlar:** `src/tools/config.rs`, `src/tools/file_manager.rs`, `crates/zez-gui/src/editor_file_manager_ui.rs`, `crates/zez-gui/src/fm_preview.rs`

## Amaç
Bağımsız Dosya Yöneticisi penceresi her açıldığında kullanıcının en son seçtiği görsel ayarlarla (liste/ızgara görünüm modu, sıralama sütunu, sıralama yönü, gizli dosya gösterimi ve özellikler paneli açık/kapalı durumu) açılmalıdır.

## Kapsam
- **Dahil:**
  - `GuiConfig` içine geriye dönük uyumlu `Option<...>` alanları (`fm_view_mode`, `fm_sort_col`, `fm_sort_order`, `fm_show_hidden`, `fm_info_open`).
  - `FileManagerSortColumn` ve `FileManagerSortOrder` için `as_str` / `from_config_str` yardımcıları.
  - `FileManagerWindowView` açılışında ayarların yüklenmesi ve ilgili buton/başlık etkileşimlerinde arka planda atomik olarak kaydedilmesi.
- **Hariç:**
  - Pano geçmişi veya son açılan dosya klasörü (bu görev yalnızca görsel gösterim ve sıralama tercihlerini kapsar).

## Adımlar
- [x] 1. Mevcut `GuiConfig` ve `FileManagerWindowView` yapısını incele.
- [x] 2. `GuiConfig` ve `file_manager.rs` yardımcılarıyla birim testlerini ekle.
- [x] 3. `FileManagerWindowView` içinde ayarları yükle ve her değişiklikte arka planda kaydet.
- [x] 4. `cargo check --workspace`, `cargo test -p zez`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo fmt --check` ve gerekirse canlı GUI doğrulaması çalıştır.
- [x] 5. Planı `tamamlandı` yap ve `wiki/index.md` + `wiki/log.md` güncelle.

## Kararlar & Notlar
- `GuiConfig` mevcut `Option<...>` düz alan kuralını korur (`#[serde(default)]` sayesinde eski `gui_state.json` dosyaları bozulmaz).
- Kayıt işlemi UI iş parçacığını bloklamamak için arka planda yapılır ve sıralama sayacı (`AtomicU64`) ile hızlı tıklamalarda en son durumun yazılması garanti edilir.

## Doğrulama
- [x] `cargo check --workspace`
- [x] `cargo test -p zez --lib` (`68 passed; 0 failed`)
- [x] `cargo clippy -p zez --all-targets -- -D warnings`
- [x] `cargo fmt --check`

## Sonuç
Dosya Yöneticisi penceresi artık görünüm modu (`Details`/`Grid`), sıralama sütunu ve yönü (`Name`/`Modified`/`Type`/`Size`, `Asc`/`Desc`), gizli dosya gösterimi ve Özellikler (Inspector) paneli açıklık durumunu `gui_state.json` içinde saklar ve yeniden açılışta aynı ayarlarla başlatır. `wiki/log.md` dosyasına özet eklendi.
