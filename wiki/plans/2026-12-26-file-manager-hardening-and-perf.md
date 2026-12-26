# Plan: Dosya Yöneticisi Hata Düzeltmeleri, Güvenlik ve Performans İyileştirmeleri

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-26
- **Dal / Commit:** `main`
- **Etkilenen Alanlar:** `src/tools/file_manager.rs`, `crates/zez-gui/src/editor_file_manager_ui.rs` (bölünürse `crates/zez-gui/src/fm_*.rs`)

## Amaç
Dosya yöneticisi denetiminde tespit edilen doğruluk/güvenlik risklerini, UI thread'ini bloke eden senkron dosya/süreç işlemlerini ve büyük dizinlerde oluşan sıralama/render darboğazlarını iki temiz pakette gidermek.

## Kapsam
- **Dahil:**
  - **Paket A — Doğruluk, Güvenlik ve UI Kilitlememe:**
    1. `is_same_or_descendant` içinde Windows `\\?\` verbatim önek uyumsuzluğunu ve henüz var olmayan hedef yol kontrolünü düzeltmek (ata dizinleri canonicalize edip karşılaştırmak).
    2. `copy_entry_recursive` ve `inspect_file_manager_entry` içinde `fs::symlink_metadata` ile symlink / Windows junction sonsuz döngü koruması eklemek.
    3. `open_with_system_default` Windows yolunda `cmd /C start` yerine kabuk karakterlerinden (`&`, `%`, `^`, `(`, `)`) etkilenmeyen güvenli başlatma (`explorer.exe` / Win32 `ShellExecuteW`) kullanmak.
    4. `schedule_grid_previews` içinde PDF #25+ öğelerin `thumb_loading` içinde kilitli kalmasını ve çift `rx.try_recv()` çağrısını düzeltmek.
    5. `confirm_new_item`, `confirm_rename`, `confirm_delete`, `duplicate_selected`, `archive_selected`, `extract_selected`, `create_shortcut_for_target` ve sağ tık menüsü yapıştır yollarına `bump_shared_fm_fs_epoch()` eklemek.
    6. `render_inspector` SHA-256 önizleme dilimlemesine uzunluk koruması eklemek.
    7. Senkron `paste`, `handle_internal_drop`, `handle_external_drop`, sağ tık yapıştır, `duplicate_selected`, `confirm_delete` ve `create_shortcut_for_target` (`powershell.exe`) çağrılarını arka plan thread'ine taşımak.
  - **Paket B — Hız, Ölçeklenebilirlik ve Kod Sağlığı:**
    1. `list_file_manager_dir` içinde `fs::metadata(&path)` yerine `entry.metadata()` kullanmak.
    2. `sort_file_manager_entries` içinde karşılaştırıcıdaki tekrarlı `.to_lowercase()` tahsislerini önceden hesaplanmış anahtar (`sort_by_cached_key`) ile kaldırmak.
    3. `render` içinde `Vec::contains` (O(N×M)) yerine `HashSet<&Path>` (O(N)) seçim ve kesilen öğe araması kullanmak.
    4. `SHARED_FM_FS_EPOCH` ile birlikte etkilenen dizin yolunu tutarak yalnızca ilgili pencerelerin yenilenmesini sağlamak.
    5. Detaylar görünümünü (`fm-row`) `uniform_list` ile sanallaştırmak ve büyük görseller için arka planda küçültülmüş thumbnail önbelleğini değerlendirmek.
    6. 4.479 satırlık `editor_file_manager_ui.rs` dosyasını okunabilir modüllere ayırmak (`fm_ops`, `fm_modals`, `fm_render` vb.).
- **Hariç:**
  - Windows Masaüstü / Explorer'a dışarı sürükleme (COM `DoDragDrop`) — kullanıcı kapsam dışı bıraktı.

## Adımlar
- [x] A1. `src/tools/file_manager.rs`: `is_same_or_descendant` (`\\?\` + ata canonicalize), symlink/junction koruması ve güvenli `open_with_system_default`.
- [x] A2. `src/tools/file_manager.rs`: yeni kenar durumlar için birim testleri (`\\?\` alt klasör kopyalama engeli, symlink döngü koruması).
- [x] A3. `editor_file_manager_ui.rs`: PDF #25+ `thumb_loading` düzeltmesi, çift `try_recv` temizliği ve SHA-256 slice koruması.
- [x] A4. `editor_file_manager_ui.rs`: eksik `bump_shared_fm_fs_epoch()` çağrılarını tamamlama.
- [x] A5. `editor_file_manager_ui.rs`: `paste`, `drop`, `duplicate`, `delete` ve `shortcut` işlemlerini arka plan thread'ine taşıma.
- [x] B1. `src/tools/file_manager.rs`: `entry.metadata()` ve cached lowercase sıralama.
- [x] B2. `editor_file_manager_ui.rs`: `HashSet<&Path>` seçim/kesim kontrolü ve dizin hedefli pencere yenileme.
- [x] B3. `editor_file_manager_ui.rs`: Detaylar görünümü `uniform_list` sanallaştırması ve büyük görsel thumbnail değerlendirmesi.
- [x] B4. `editor_file_manager_ui.rs`: Modüler parçalara bölme.

## Kararlar & Notlar
- Çekirdek düzeltmeler (A1–A2) ve UI blokaj kaldırma (A5) önceliklidir; B3–B4 performans ve bakım iyileştirmesi olarak sıralı uygulanacaktır.
- `crates/zez-gui/src/` değişiklikleri sonrası `.agents/skills/zez-gui-test/SKILL.md` uyarınca canlı Windows GUI doğrulaması yapılacaktır.

## Doğrulama
- [x] `cargo fmt --check` (Paket A sonrası `cargo fmt --all` uygulandı)
- [x] `cargo check --workspace` (0 uyarı)
- [x] `cargo test -p zez` (68 birim + 8 CLI + 8 editor_core + 12 roadmap_core = 96 geçti)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo build -p zez-gui` (0 uyarı)
- [x] Canlı GUI duman testi (`zez-gui.exe --fm <temp_dir>`, `EXITED=False`, `ERR_LEN=0`, geçici PNG temizlendi)

## Sonuç
- **Paket A (2026-12-26):** Doğruluk, güvenlik ve UI blokaj kaldırma iyileştirmeleri (A1–A5) tamamlandı ve doğrulandı.
- **Paket B (2026-12-26):** `entry.metadata()`, `sort_by_cached_key`, `HashSet<&Path>` seçim/kesim araması, dizin hedefli pencere yenileme (`SHARED_FM_FS_EVENT`), Detaylar görünümü `uniform_list` sanallaştırması, büyük görseller (> 512 KB) için arka plan thumbnail önbelleği (`render_image_thumbnail_rgba`) ve `editor_file_manager_ui.rs` modüler bölünmesi (`fm_ops.rs`, `fm_modals.rs`, `fm_preview.rs`) tamamlandı ve canlı `PrintWindow` ekran görüntülü testle doğrulandı.
