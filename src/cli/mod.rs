//! CLI arayüz katmanı: alt komut grupları ve ortak çıktı yardımcıları.
//!
//! İş mantığı `zez` kütüphanesinde (`src/tools/`) bulunur; bu modüller yalnızca
//! argüman ayrıştırma ve çıktı biçimlendirme yapar.

/// `println!` yerine kullanılır: düz metin modunda doğrudan yazar,
/// `--json` modunda çıktıyı JSON zarfı için biriktirir.
macro_rules! out {
    () => {
        $crate::cli::output::emit_line(String::new())
    };
    ($($arg:tt)*) => {
        $crate::cli::output::emit_line(format!($($arg)*))
    };
}

/// `print!` karşılığı (satır sonu eklemez).
macro_rules! outp {
    ($($arg:tt)*) => {
        $crate::cli::output::emit_text(format!($($arg)*))
    };
}

pub mod dev;
pub mod files;
pub mod fm;
pub mod net;
pub mod output;
pub mod pipe;
pub mod plugin;
pub mod prelude;
pub mod vector;
