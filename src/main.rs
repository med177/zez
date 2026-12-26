#[macro_use]
mod cli;

use anyhow::Result;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use clap_complete::{generate, Shell};
use std::path::PathBuf;
use tokio::sync::watch;
use zez::*;

#[derive(Parser)]
#[command(name = "zez", version, about)]
struct Cli {
    /// Çıktıyı makinece okunabilir JSON zarfı olarak yazdır (betikler ve jq için)
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    // Ağ & Güvenlik
    Request {
        #[clap(short, long)]
        url: String,
        #[clap(short, long, value_enum, default_value = "get")]
        method: HttpMethod,
        #[clap(long)]
        body: Option<String>,
        #[clap(long)]
        body_file: Option<String>,
        #[clap(short = 'H', long)]
        header: Vec<String>,
    },
    Ping {
        host: String,
        #[clap(short, long, default_value = "4")]
        count: u32,
    },
    Port {
        host: String,
        #[clap(short, long)]
        ports: String,
        #[clap(short, long, default_value = "500")]
        timeout_ms: u64,
    },
    Download {
        #[clap(short, long)]
        url: String,
        #[clap(short, long)]
        output: String,
    },
    Dns {
        domain: String,
        #[clap(short = 't', long = "type", value_enum, default_value = "a")]
        record_type: DnsRecordType,
        #[clap(short, long)]
        server: Option<String>,
    },
    Tls {
        host: String,
        #[clap(short, long, default_value = "443")]
        port: u16,
    },
    Headers {
        url: String,
        #[clap(short, long, default_value = "10")]
        max_redirects: usize,
    },
    Ip {
        #[clap(long)]
        public: bool,
    },
    Subnet {
        cidr: String,
    },
    Whois {
        query: String,
        #[clap(short, long)]
        server: Option<String>,
    },
    Serve {
        #[clap(short, long, default_value = ".")]
        dir: String,
        #[clap(short, long, default_value = "127.0.0.1")]
        bind: String,
        #[clap(short, long, default_value = "8080")]
        port: u16,
    },
    Bench {
        url: String,
        #[clap(short = 'n', long, default_value = "20")]
        requests: usize,
        #[clap(short, long, default_value = "5")]
        concurrency: usize,
    },
    Lookup {
        code: String,
    },
    Mac {
        input: Option<String>,
        #[clap(short, long, default_value = "1")]
        count: usize,
    },
    Probe {
        urls: Vec<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    Ws {
        url: String,
        #[clap(short, long)]
        message: Option<String>,
        #[clap(long)]
        message_file: Option<String>,
        #[clap(short, long, default_value = "5")]
        wait_secs: u64,
    },
    Crypto {
        #[clap(subcommand)]
        target: CryptoTarget,
    },
    // Dosya & Sistem
    Copy {
        #[clap(short, long)]
        source: String,
        #[clap(short, long)]
        destination: String,
        #[clap(short, long)]
        recursive: bool,
    },
    Hash {
        #[clap(short, long, value_enum, default_value = "sha256")]
        algorithm: HashAlgorithm,
        #[clap(short, long, conflicts_with = "text")]
        file: Option<String>,
        #[clap(short, long, conflicts_with = "file")]
        text: Option<String>,
        #[clap(short, long)]
        expected: Option<String>,
    },
    Search {
        #[clap(short, long, default_value = ".")]
        root: String,
        #[clap(short, long)]
        name: Option<String>,
        #[clap(short, long)]
        content: Option<String>,
        #[clap(short = 'i', long)]
        case_sensitive: bool,
        #[clap(short, long, default_value = "100")]
        max_results: usize,
    },
    Du {
        #[clap(default_value = ".")]
        path: String,
        #[clap(short, long, default_value = "25")]
        max_items: usize,
    },
    Archive {
        #[clap(value_enum)]
        action: ArchiveAction,
        #[clap(short, long)]
        source: String,
        #[clap(short, long)]
        destination: String,
    },
    Dedup {
        #[clap(default_value = ".")]
        dir: String,
    },
    Rename {
        #[clap(short, long, default_value = ".")]
        dir: String,
        #[clap(long, default_value = "")]
        prefix: String,
        #[clap(long, default_value = "")]
        suffix: String,
        #[clap(long, default_value = "")]
        find: String,
        #[clap(long, default_value = "")]
        replace: String,
        #[clap(long)]
        numbered: bool,
        #[clap(long)]
        apply: bool,
    },
    Watch {
        #[clap(default_value = ".")]
        path: String,
        #[clap(short, long, default_value = "1000")]
        interval_ms: u64,
        #[clap(short, long, default_value = "0")]
        max_events: usize,
    },
    Sysinfo,
    Env {
        #[clap(default_value = ".env")]
        file: String,
        #[clap(short, long)]
        example: Option<String>,
    },
    Eol {
        file: String,
        #[clap(short, long, value_enum, default_value = "detect")]
        mode: EolMode,
    },
    Loc {
        #[clap(default_value = ".")]
        dir: String,
    },
    Split {
        #[clap(subcommand)]
        target: SplitTarget,
    },
    Ps {
        #[clap(short, long)]
        filter: Option<String>,
        #[clap(short, long, default_value = "30")]
        limit: usize,
    },
    Clean {
        #[clap(default_value = ".")]
        dir: String,
        #[clap(long)]
        apply: bool,
    },
    Clip {
        /// Yazılacak metin; boş bırakılırsa pano okunur
        text: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    // Geliştirici Araçları
    Json {
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum, default_value = "format")]
        action: JsonAction,
    },
    Encode {
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum, default_value = "base64")]
        kind: EncodeKind,
        #[clap(short, long, value_enum, default_value = "encode")]
        action: EncodeAction,
    },
    Jwt {
        token: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    JwtSign {
        #[clap(subcommand)]
        target: JwtSignTarget,
    },
    Gen {
        #[clap(subcommand)]
        target: GenTarget,
    },
    Time {
        input: Option<String>,
    },
    Regex {
        pattern: String,
        text: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short = 'i', long)]
        ignore_case: bool,
    },
    Diff {
        left: String,
        right: String,
        #[clap(short, long)]
        files: bool,
    },
    Convert {
        #[clap(subcommand)]
        target: ConvertTarget,
    },
    Cron {
        expression: String,
        #[clap(short, long, default_value = "5")]
        next: usize,
    },
    Format {
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum)]
        from: DataFormat,
        #[clap(short, long, value_enum)]
        to: DataFormat,
    },
    Qr {
        content: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long)]
        svg: Option<String>,
    },
    Mock {
        #[clap(short, long, value_enum, default_value = "lorem")]
        kind: MockKind,
        #[clap(short, long, default_value = "3")]
        count: usize,
    },
    Jq {
        /// JSON metni (veya --file kullanıldığında doğrudan sorgu)
        json_or_query: String,
        /// Sorgu (JSON doğrudan argüman olarak verildiğinde)
        query: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    Sql {
        query: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(long)]
        minify: bool,
    },
    Curl {
        command: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    Escape {
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum, default_value = "json")]
        kind: EscapeKind,
        #[clap(short, long)]
        unescape: bool,
    },
    Text {
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum, default_value = "stats")]
        action: TextAction,
    },
    Md {
        markdown: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    Chmod {
        value: String,
    },
    Semver {
        version: String,
        other_or_range: String,
    },
    Hexdump {
        file: String,
        #[clap(short, long, default_value = "512")]
        max_bytes: usize,
    },
    Url {
        url: String,
    },
    Cert {
        file: String,
    },
    Unit {
        value: f64,
        from: String,
        to: String,
    },
    Gitignore {
        templates: String,
    },
    /// Qdrant vektör DB ve OpenAI uyumlu embedding işlemleri
    Vector(cli::vector::VectorArgs),
    Secrets {
        #[clap(default_value = ".")]
        path: String,
        #[clap(short, long, default_value = "100")]
        max_findings: usize,
    },
    PortProc {
        port: u16,
        #[clap(long)]
        kill_pid: Option<u32>,
        #[clap(long)]
        apply: bool,
    },
    Tail {
        file: String,
        #[clap(short = 'n', long, default_value = "50")]
        lines: usize,
        #[clap(short, long)]
        filter: Option<String>,
        #[clap(short = 'i', long)]
        ignore_case: bool,
        #[clap(short = 'f', long)]
        follow: bool,
        #[clap(long, default_value = "500")]
        interval_ms: u64,
        #[clap(long, default_value = "0")]
        max_events: usize,
    },
    /// Dosya Yöneticisi işlemleri ve GUI başlatıcı
    Fm {
        #[command(subcommand)]
        action: cli::fm::FmAction,
    },
    Plugin {
        #[command(subcommand)]
        action: cli::plugin::PluginAction,
    },
    #[command(flatten)]
    Net(cli::net::NetCommands),
    #[command(flatten)]
    Files(cli::files::FileCommands),
    #[command(flatten)]
    Dev(cli::dev::DevCommands),
    #[command(flatten)]
    Pipe(cli::pipe::PipeCommands),
    Completions {
        shell: Shell,
    },
}

#[derive(Subcommand)]
enum GenTarget {
    Uuid {
        #[clap(short, long, default_value = "1")]
        count: usize,
    },
    Password {
        #[clap(short, long, default_value = "20")]
        length: usize,
        #[clap(short, long, default_value = "1")]
        count: usize,
        #[clap(long)]
        no_symbols: bool,
    },
}

#[derive(Subcommand)]
enum ConvertTarget {
    Number { value: String },
    Color { value: String },
}

#[derive(Subcommand)]
enum CryptoTarget {
    Hmac {
        secret: String,
        message: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    Pbkdf2 {
        password: String,
        salt: String,
        #[clap(short, long, default_value = "10000")]
        iterations: u32,
    },
    Strength {
        password: String,
    },
}

#[derive(Subcommand)]
enum SplitTarget {
    Split {
        file: String,
        #[clap(short, long, default_value = "1024")]
        chunk_kb: u64,
        #[clap(short, long, default_value = ".")]
        output_dir: String,
    },
    Join {
        first_part: String,
        output_file: String,
    },
}

#[derive(Subcommand)]
enum JwtSignTarget {
    Sign {
        secret: String,
        payload_json: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    Verify {
        secret: String,
        token: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
}

fn main() -> Result<()> {
    // Windows debug derlemelerinde 60 alt komutlu clap derive ağacı varsayılan 1 MB stack'i aşabiliyor.
    #[cfg(all(debug_assertions, windows))]
    let (cli, command_name) = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(parse_cli)
        .map_err(|e| anyhow::anyhow!("Argüman ayrıştırma thread'i başlatılamadı: {}", e))?
        .join()
        .map_err(|_| anyhow::anyhow!("Argüman ayrıştırma sırasında beklenmeyen hata oluştu."))?;
    #[cfg(not(all(debug_assertions, windows)))]
    let (cli, command_name) = parse_cli();

    cli::output::set_json_mode(cli.json);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(dispatch_cli(cli));
    let code = cli::output::finish(&command_name, result);
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

/// Argümanları ayrıştırır ve `--json` zarfı için alt komut adını da döndürür.
fn parse_cli() -> (Cli, String) {
    let matches = Cli::command().get_matches();
    let name = matches.subcommand_name().unwrap_or_default().to_string();
    match Cli::from_arg_matches(&matches) {
        Ok(cli) => (cli, name),
        Err(e) => e.exit(),
    }
}

async fn dispatch_cli(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Copy {
            source,
            destination,
            recursive,
        } => {
            out!("{}", run_copy(&source, &destination, recursive)?);
        }
        Commands::Request {
            url,
            method,
            body,
            body_file,
            header,
        } => {
            let final_body = if body_file.is_some() || body.is_some() {
                Some(resolve_text_or_file(body, body_file.as_deref(), "body")?)
            } else {
                None
            };
            let response = run_request(&url, method, final_body, header).await?;
            out!("Status: {}", response.status_display);
            out!("Body:\n{}", response.body);
        }
        Commands::Ping { host, count } => {
            run_ping_with_callback(&host, count, |line| out!("{}", line))?;
        }
        Commands::Port {
            host,
            ports,
            timeout_ms,
        } => {
            for item in run_port_check(&host, &ports, timeout_ms)? {
                out!(
                    "{}:{} -> {}",
                    host,
                    item.port,
                    if item.open { "AÇIK" } else { "KAPALI" }
                );
            }
        }
        Commands::Download { url, output } => {
            let res = run_download(&url, &output).await?;
            out!(
                "✓ İndirildi (HTTP {}): {} ({})",
                res.status_display,
                res.path.display(),
                format_bytes(res.bytes)
            );
        }
        Commands::Dns {
            domain,
            record_type,
            server,
        } => {
            for r in run_dns(&domain, record_type, server.as_deref())? {
                if let Some(ttl) = r.ttl {
                    out!("{}\tTTL={}s\t{}", r.record_type, ttl, r.value);
                } else {
                    out!("{}\t{}", r.record_type, r.value);
                }
            }
        }
        Commands::Tls { host, port } => out!("{}", format_tls_report(&run_tls_check(&host, port)?)),
        Commands::Headers { url, max_redirects } => {
            out!(
                "{}",
                format_headers_report(&run_headers_inspect(&url, max_redirects).await?)
            );
        }
        Commands::Ip { public } => out!("{}", format_ip_report(&run_ip_info(public).await?)),
        Commands::Subnet { cidr } => out!("{}", format_subnet_report(&run_subnet(&cidr)?)),
        Commands::Whois { query, server } => out!("{}", run_whois(&query, server.as_deref())?),
        Commands::Serve { dir, bind, port } => {
            let (_tx, rx) = watch::channel(false);
            run_serve(PathBuf::from(dir), &bind, port, rx, |line| out!("{}", line)).await?;
        }
        Commands::Bench {
            url,
            requests,
            concurrency,
        } => {
            out!(
                "{}",
                format_bench_report(&run_bench(&url, requests, concurrency).await?)
            );
        }
        Commands::Lookup { code } => out!("{}", run_lookup(&code)?),
        Commands::Mac { input, count } => match input {
            Some(raw) => out!("{}", run_mac_format(&raw)?),
            None => out!("{}", run_mac_generate(count)?),
        },
        Commands::Probe { urls, file } => {
            let raw = if let Some(path) = file.as_deref() {
                resolve_text_or_file(None, Some(path), "URL listesi")?
            } else {
                urls.join("\n")
            };
            out!("{}", run_probe(&raw).await?);
        }
        Commands::Ws {
            url,
            message,
            message_file,
            wait_secs,
        } => {
            let msg = if message_file.is_some() || message.is_some() {
                resolve_text_or_file(message, message_file.as_deref(), "mesaj")?
            } else {
                String::new()
            };
            out!("{}", run_ws_send(&url, &msg, wait_secs).await?);
        }
        Commands::Crypto { target } => match target {
            CryptoTarget::Hmac {
                secret,
                message,
                file,
            } => {
                let msg = resolve_text_or_file(message, file.as_deref(), "mesaj")?;
                out!("HMAC-SHA256: {}", run_hmac_sha256_hex(&secret, &msg));
            }
            CryptoTarget::Pbkdf2 {
                password,
                salt,
                iterations,
            } => {
                out!(
                    "PBKDF2-HMAC-SHA256: {}",
                    run_pbkdf2_sha256_hex(&password, &salt, iterations)
                );
            }
            CryptoTarget::Strength { password } => out!("{}", run_password_strength(&password)),
        },
        Commands::Hash {
            algorithm,
            file,
            text,
            expected,
        } => {
            let res = if let Some(path) = file {
                run_hash_file(&path, algorithm, expected.as_deref())?
            } else if let Some(t) = text {
                run_hash_text(&t, algorithm, expected.as_deref())
            } else {
                anyhow::bail!("--file veya --text argümanlarından birini belirtin.");
            };
            out!("{}: {}", res.algorithm.as_str(), res.digest);
            if let Some(ok) = res.matches {
                out!(
                    "Doğrulama: {}",
                    if ok {
                        "✓ Eşleşiyor"
                    } else {
                        "✗ Eşleşmiyor"
                    }
                );
            }
        }
        Commands::Search {
            root,
            name,
            content,
            case_sensitive,
            max_results,
        } => {
            let matches = run_search(&SearchOptions {
                root,
                name_query: name,
                content_query: content,
                case_sensitive,
                max_results,
            })?;
            if matches.is_empty() {
                out!("Eşleşen sonuç bulunamadı.");
            } else {
                for m in matches {
                    if let (Some(line_no), Some(line_txt)) = (m.line_number, m.line_text) {
                        out!("{}:{}: {}", m.path.display(), line_no, line_txt);
                    } else {
                        out!("{}", m.path.display());
                    }
                }
            }
        }
        Commands::Du { path, max_items } => {
            let report = run_du(&path, max_items)?;
            out!(
                "Toplam ({}): {}",
                report.root.display(),
                format_bytes(report.total_bytes)
            );
            for entry in report.entries {
                out!(
                    "{:>10}  {}  {}",
                    format_bytes(entry.bytes),
                    if entry.is_dir { "[DIR]" } else { "     " },
                    entry.name
                );
            }
        }
        Commands::Archive {
            action,
            source,
            destination,
        } => out!("{}", run_archive(action, &source, &destination)?),
        Commands::Dedup { dir } => out!("{}", format_dedup_report(&run_dedup(&dir)?)),
        Commands::Rename {
            dir,
            prefix,
            suffix,
            find,
            replace,
            numbered,
            apply,
        } => {
            let plan = run_batch_rename(&RenameOptions {
                dir,
                prefix,
                suffix,
                find,
                replace,
                numbered,
                apply,
            })?;
            out!("{}", format_rename_plan(&plan, apply));
        }
        Commands::Watch {
            path,
            interval_ms,
            max_events,
        } => {
            run_watch_polling(&path, interval_ms, max_events, |line| out!("{}", line))?;
        }
        Commands::Sysinfo => out!("{}", run_sysinfo()),
        Commands::Env { file, example } => out!("{}", run_env_check(&file, example.as_deref())?),
        Commands::Eol { file, mode } => out!("{}", run_eol(&file, mode)?),
        Commands::Loc { dir } => out!("{}", run_loc(&dir)?),
        Commands::Split { target } => match target {
            SplitTarget::Split {
                file,
                chunk_kb,
                output_dir,
            } => out!("{}", run_split_file(&file, chunk_kb, &output_dir)?),
            SplitTarget::Join {
                first_part,
                output_file,
            } => out!("{}", run_join_files(&first_part, &output_file)?),
        },
        Commands::Ps { filter, limit } => out!("{}", run_ps(filter.as_deref(), limit)),
        Commands::Clean { dir, apply } => out!("{}", run_clean_scan(&dir, apply)?),
        Commands::Clip { text, file } => {
            if file.is_some() || text.is_some() {
                let data = resolve_text_or_file(text, file.as_deref(), "pano metni")?;
                out!("{}", run_clip_write(&data)?);
            } else {
                out!("{}", run_clip_read()?);
            }
        }
        Commands::Json {
            input,
            file,
            action,
        } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "JSON")?;
            out!("{}", run_json(&raw, action)?);
        }
        Commands::Encode {
            input,
            file,
            kind,
            action,
        } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "metin")?;
            out!("{}", run_encode(&raw, kind, action)?);
        }
        Commands::Jwt { token, file } => {
            let raw = resolve_text_or_file(token, file.as_deref(), "JWT token")?;
            let decoded = run_jwt_decode(&raw)?;
            out!(
                "Header:\n{}\n\nPayload:\n{}",
                decoded.header_pretty,
                decoded.payload_pretty
            );
            if !decoded.time_notes.is_empty() {
                out!("\nZaman Bilgisi:");
                for note in decoded.time_notes {
                    out!("- {}", note);
                }
            }
            out!("\nSignature:\n{}", decoded.signature);
        }
        Commands::JwtSign { target } => match target {
            JwtSignTarget::Sign {
                secret,
                payload_json,
                file,
            } => {
                let raw = resolve_text_or_file(payload_json, file.as_deref(), "payload JSON")?;
                out!("{}", run_jwt_sign(&raw, &secret)?);
            }
            JwtSignTarget::Verify {
                secret,
                token,
                file,
            } => {
                let raw = resolve_text_or_file(token, file.as_deref(), "JWT token")?;
                out!(
                    "İmza: {}",
                    if run_jwt_verify(&raw, &secret)? {
                        "✓ Geçerli"
                    } else {
                        "✗ Geçersiz"
                    }
                );
            }
        },
        Commands::Gen { target } => match target {
            GenTarget::Uuid { count } => {
                for id in run_gen_uuid(count)? {
                    out!("{}", id);
                }
            }
            GenTarget::Password {
                length,
                count,
                no_symbols,
            } => {
                for pw in run_gen_password(&PasswordOptions {
                    length,
                    uppercase: true,
                    lowercase: true,
                    digits: true,
                    symbols: !no_symbols,
                    count,
                })? {
                    out!("{}", pw);
                }
            }
        },
        Commands::Time { input } => {
            let res = match input.as_deref() {
                None => run_time_now(),
                Some(raw) if raw.trim().parse::<i64>().is_ok() => run_time_from_timestamp(raw)?,
                Some(raw) => run_time_from_datetime(raw)?,
            };
            out!(
                "Unix (sn): {}\nUnix (ms): {}\nUTC ISO  : {}\nUTC      : {}",
                res.unix_seconds,
                res.unix_millis,
                res.utc_iso,
                res.utc_readable
            );
        }
        Commands::Regex {
            pattern,
            text,
            file,
            ignore_case,
        } => {
            let raw = resolve_text_or_file(text, file.as_deref(), "test metni")?;
            out!("{}", run_regex_test(&pattern, &raw, ignore_case)?);
        }
        Commands::Diff { left, right, files } => {
            if files {
                out!("{}", run_diff_files(&left, &right)?);
            } else {
                out!("{}", run_diff_texts(&left, &right));
            }
        }
        Commands::Convert { target } => match target {
            ConvertTarget::Number { value } => out!("{}", run_convert_number(&value)?),
            ConvertTarget::Color { value } => out!("{}", run_convert_color(&value)?),
        },
        Commands::Cron { expression, next } => out!("{}", run_cron_explain(&expression, next)?),
        Commands::Format {
            input,
            file,
            from,
            to,
        } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "veri")?;
            out!("{}", run_format_convert(&raw, from, to)?);
        }
        Commands::Qr { content, file, svg } => {
            let raw = resolve_text_or_file(content, file.as_deref(), "QR içeriği")?;
            out!("{}", run_qr(&raw, svg.as_deref())?);
        }
        Commands::Mock { kind, count } => out!("{}", run_mock(kind, count)?),
        Commands::Jq {
            json_or_query,
            query,
            file,
        } => {
            let (json_raw, jq_query) = if let Some(path) = file.as_deref() {
                (
                    resolve_text_or_file(None, Some(path), "JSON")?,
                    json_or_query,
                )
            } else {
                let q = query.ok_or_else(|| {
                    anyhow::anyhow!("JSON doğrudan verildiğinde sorgu argümanı da gereklidir (ör. jq '<json>' 'users[0].email' veya jq 'users[0].email' --file veri.json).")
                })?;
                (json_or_query, q)
            };
            out!("{}", run_jq(&json_raw, &jq_query)?);
        }
        Commands::Sql {
            query,
            file,
            minify,
        } => {
            let raw = resolve_text_or_file(query, file.as_deref(), "SQL sorgusu")?;
            out!("{}", run_sql_format(&raw, minify));
        }
        Commands::Curl { command, file } => {
            let raw = resolve_text_or_file(command, file.as_deref(), "cURL komutu")?;
            out!("{}", run_curl_parse(&raw)?);
        }
        Commands::Escape {
            input,
            file,
            kind,
            unescape,
        } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "metin")?;
            out!("{}", run_escape(&raw, kind, unescape)?);
        }
        Commands::Text {
            input,
            file,
            action,
        } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "metin")?;
            out!("{}", run_text_tool(&raw, action));
        }
        Commands::Md { markdown, file } => {
            let raw = resolve_text_or_file(markdown, file.as_deref(), "Markdown")?;
            out!("{}", run_markdown_to_html(&raw));
        }
        Commands::Chmod { value } => out!("{}", run_chmod(&value)?),
        Commands::Semver {
            version,
            other_or_range,
        } => out!("{}", run_semver_compare(&version, &other_or_range)?),
        Commands::Hexdump { file, max_bytes } => out!("{}", run_hexdump_file(&file, max_bytes)?),
        Commands::Url { url } => out!("{}", run_url_parse(&url)?),
        Commands::Cert { file } => out!("{}", run_cert_inspect(&file)?),
        Commands::Unit { value, from, to } => out!("{}", run_unit_convert(value, &from, &to)?),
        Commands::Gitignore { templates } => out!("{}", run_gitignore(&templates)?),
        Commands::Vector(args) => Box::pin(cli::vector::run(args)).await?,
        Commands::Secrets { path, max_findings } => {
            let report = run_secrets_scan(std::path::Path::new(&path), max_findings)?;
            cli::output::emit_data(&report);
            out!("{}", format_secrets_report(&report));
        }
        Commands::PortProc {
            port,
            kill_pid,
            apply,
        } => {
            if let Some(pid) = kill_pid {
                out!("{}", run_kill_pid(pid, apply)?);
            } else {
                let entries = run_port_proc_find(port)?;
                cli::output::emit_data(&entries);
                out!("{}", format_port_proc_report(port, &entries));
            }
        }
        Commands::Tail {
            file,
            lines,
            filter,
            ignore_case,
            follow,
            interval_ms,
            max_events,
        } => {
            let opts = TailOptions {
                path: PathBuf::from(file),
                lines,
                filter,
                ignore_case,
            };
            outp!("{}", run_tail_snapshot(&opts)?);
            if follow {
                run_tail_follow(&opts, interval_ms, max_events, |line| {
                    out!("{}", line);
                })?;
            }
        }
        Commands::Fm { action } => cli::fm::run(action).await?,
        Commands::Plugin { action } => cli::plugin::run(action).await?,
        Commands::Net(cmd) => cli::net::run(cmd).await?,
        Commands::Files(cmd) => cli::files::run(cmd).await?,
        Commands::Dev(cmd) => cli::dev::run(cmd).await?,
        Commands::Pipe(cmd) => cli::pipe::run(cmd).await?,
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            generate(shell, &mut cmd, "zez", &mut std::io::stdout());
        }
    }
    Ok(())
}
