mod config;
mod export;
mod extract;
mod parse;
mod scan;

use clap::{Args, Parser, Subcommand};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Parser, Debug)]
#[command(
    name = "pdfocr",
    version,
    about = "Fast PDF text + OCR extractor that writes Excel, CSV and JSON"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Extract text and structured fields from PDFs and write the output files
    Extract(ExtractArgs),
    /// List the PDFs that match the prefix and filter, without extracting
    Scan(ScanArgs),
    /// Print the text and structured fields of a single PDF
    Preview(PreviewArgs),
    /// Read or create the settings file
    Config(ConfigArgs),
}

#[derive(Args, Debug)]
struct CommonArgs {
    /// Settings file (default: %APPDATA%\pdfocr\config.json or ~/.config/pdfocr/config.json)
    #[arg(long)]
    config: Option<PathBuf>,
    /// Path to pdfium.dll / libpdfium.so (or the folder holding it)
    #[arg(long)]
    pdfium: Option<String>,
    /// Path to the tesseract executable (default: on PATH)
    #[arg(long)]
    tesseract: Option<String>,
    /// Folder holding the .traineddata files
    #[arg(long)]
    tessdata: Option<String>,
}

#[derive(Args, Debug)]
struct ExtractArgs {
    #[command(flatten)]
    common: CommonArgs,
    /// Folder to scan, or a single PDF file
    #[arg(long, short = 'i')]
    input: PathBuf,
    /// Output .xlsx file or output folder
    #[arg(long, short = 'o')]
    output: Option<PathBuf>,
    /// File name prefix to match (case-insensitive), empty for any
    #[arg(long)]
    prefix: Option<String>,
    /// Wildcard filter on the file name, e.g. *.pdf
    #[arg(long)]
    filter: Option<String>,
    /// Search subfolders
    #[arg(long)]
    recursive: bool,
    /// Never search subfolders
    #[arg(long)]
    no_recursive: bool,
    /// OCR language(s), e.g. eng or eng+ara
    #[arg(long)]
    lang: Option<String>,
    /// Output formats: xlsx,csv,json
    #[arg(long, value_delimiter = ',')]
    formats: Option<Vec<String>>,
    /// Maximum pages per PDF (0 = all)
    #[arg(long)]
    max_pages: Option<u32>,
    /// Force OCR on every page, ignoring the PDF text layer
    #[arg(long)]
    force_ocr: bool,
    /// DPI hint passed to tesseract
    #[arg(long)]
    dpi: Option<u32>,
    /// Only list the matching files, extract nothing
    #[arg(long)]
    list_only: bool,
    /// Print only the summary lines
    #[arg(long)]
    quiet: bool,
}

#[derive(Args, Debug)]
struct ScanArgs {
    #[command(flatten)]
    common: CommonArgs,
    /// Folder to scan
    #[arg(long, short = 'i')]
    input: PathBuf,
    #[arg(long)]
    prefix: Option<String>,
    #[arg(long)]
    filter: Option<String>,
    #[arg(long)]
    recursive: bool,
    #[arg(long)]
    no_recursive: bool,
}

#[derive(Args, Debug)]
struct PreviewArgs {
    #[command(flatten)]
    common: CommonArgs,
    /// PDF file to preview
    #[arg(long, short = 'i')]
    input: PathBuf,
    #[arg(long)]
    lang: Option<String>,
    #[arg(long)]
    force_ocr: bool,
    /// Characters of each page to print
    #[arg(long, default_value_t = 2000)]
    chars: usize,
}

#[derive(Args, Debug)]
struct ConfigArgs {
    #[command(subcommand)]
    action: ConfigAction,
    /// Settings file to use
    #[arg(long)]
    config: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
enum ConfigAction {
    /// Write a settings file with the default values
    Init {
        /// Overwrite an existing file
        #[arg(long)]
        force: bool,
    },
    /// Print the current settings
    Show,
    /// Print the path of the settings file
    Path,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    match cli.command {
        Commands::Extract(args) => run_extract(args),
        Commands::Scan(args) => run_scan(args),
        Commands::Preview(args) => run_preview(args),
        Commands::Config(args) => run_config(args),
    }
}

fn load_config(common: &CommonArgs) -> config::Config {
    let mut cfg = config::load(common.config.as_ref());
    if let Some(v) = &common.pdfium {
        cfg.pdfium_path = Some(v.clone());
    }
    if let Some(v) = &common.tesseract {
        cfg.tesseract_path = Some(v.clone());
    }
    if let Some(v) = &common.tessdata {
        cfg.tessdata_dir = Some(v.clone());
    }
    cfg
}

fn run_config(args: ConfigArgs) -> Result<ExitCode, String> {
    match args.action {
        ConfigAction::Init { force } => {
            let path = match &args.config {
                Some(p) => p.clone(),
                None => config::config_path(),
            };
            if path.exists() && !force {
                return Err(format!(
                    "{} already exists; pass --force to overwrite",
                    path.display()
                ));
            }
            let written = config::save(args.config.as_ref(), &config::Config::default())?;
            println!("wrote {}", written.display());
        }
        ConfigAction::Show => {
            let cfg = config::load(args.config.as_ref());
            let text = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
            println!("{text}");
        }
        ConfigAction::Path => {
            let path = match &args.config {
                Some(p) => p.clone(),
                None => config::config_path(),
            };
            println!("{}", path.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn run_scan(args: ScanArgs) -> Result<ExitCode, String> {
    let mut cfg = load_config(&args.common);
    if let Some(v) = &args.prefix {
        cfg.prefix = v.clone();
    }
    if let Some(v) = &args.filter {
        cfg.file_filter = v.clone();
    }
    if args.recursive {
        cfg.recursive = true;
    }
    if args.no_recursive {
        cfg.recursive = false;
    }

    let files = scan::collect_files(&args.input, &cfg.prefix, &cfg.file_filter, cfg.recursive)
        .map_err(|e| e.to_string())?;
    for file in &files {
        println!("{}", file.display());
    }
    println!("{} file(s)", files.len());
    Ok(ExitCode::SUCCESS)
}

fn run_preview(args: PreviewArgs) -> Result<ExitCode, String> {
    let mut cfg = load_config(&args.common);
    if let Some(v) = &args.lang {
        cfg.ocr_language = v.clone();
    }
    if args.force_ocr {
        cfg.force_ocr = true;
    }

    let pdfium = extract::bind_pdfium(&cfg)?;
    let work_dir = std::env::temp_dir().join(format!("pdfocr-preview-{}", std::process::id()));
    std::fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;

    let name = args
        .input
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let doc = extract::extract_file(&pdfium, &cfg, &args.input, &name, &work_dir);

    let _ = std::fs::remove_dir_all(&work_dir);

    if let Some(err) = &doc.error {
        return Err(err.clone());
    }

    println!("File: {}", doc.file);
    println!("Document name: {}", doc.document_name);
    println!("Signature reached: {}", doc.reached_signature);
    println!("Subject lines: {}", doc.subject_lines);
    println!("--- Subject ---");
    println!("{}", doc.subject);
    for page in &doc.pages {
        println!(
            "--- Page {} [{}] confidence {:.2} ---",
            page.page, page.source, page.confidence
        );
        println!("{}", truncate(&page.text, args.chars));
    }

    Ok(ExitCode::SUCCESS)
}

fn run_extract(args: ExtractArgs) -> Result<ExitCode, String> {
    let mut cfg = load_config(&args.common);
    if let Some(v) = &args.prefix {
        cfg.prefix = v.clone();
    }
    if let Some(v) = &args.filter {
        cfg.file_filter = v.clone();
    }
    if args.recursive {
        cfg.recursive = true;
    }
    if args.no_recursive {
        cfg.recursive = false;
    }
    if let Some(v) = &args.lang {
        cfg.ocr_language = v.clone();
    }
    if let Some(v) = args.dpi {
        cfg.ocr_dpi = v;
    }
    if let Some(v) = args.max_pages {
        cfg.max_pages = v;
    }
    if args.force_ocr {
        cfg.force_ocr = true;
    }

    let (files, root) = if args.input.is_file() {
        let parent = args
            .input
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        (vec![args.input.clone()], parent)
    } else {
        let found =
            scan::collect_files(&args.input, &cfg.prefix, &cfg.file_filter, cfg.recursive)
                .map_err(|e| e.to_string())?;
        (found, args.input.clone())
    };

    if files.is_empty() {
        return Err(format!(
            "no files matched prefix '{}' and filter '{}' in {}",
            cfg.prefix,
            cfg.file_filter,
            args.input.display()
        ));
    }

    if args.list_only {
        for file in &files {
            println!("{}", file.display());
        }
        println!("{} file(s)", files.len());
        return Ok(ExitCode::SUCCESS);
    }

    let pdfium = extract::bind_pdfium(&cfg)?;
    let work_dir = std::env::temp_dir().join(format!("pdfocr-{}", std::process::id()));
    std::fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;

    let total = files.len();
    let mut docs = Vec::with_capacity(total);

    for (index, file) in files.iter().enumerate() {
        let relative = match file.strip_prefix(&root) {
            Ok(r) => r.to_string_lossy().to_string(),
            Err(_) => file.to_string_lossy().to_string(),
        };
        if !args.quiet {
            eprintln!("[{}/{}] {}", index + 1, total, file.display());
        }
        let doc = extract::extract_file(&pdfium, &cfg, file, &relative, &work_dir);
        if !args.quiet {
            match &doc.error {
                Some(e) => eprintln!("    error: {e}"),
                None => eprintln!("    {} page(s) in {} ms", doc.pages.len(), doc.duration_ms),
            }
        }
        docs.push(doc);
    }

    let _ = std::fs::remove_dir_all(&work_dir);

    let out_path = resolve_output(args.output.as_deref(), &root, &cfg);
    let formats: Vec<String> = args.formats.clone().unwrap_or_else(|| {
        vec![
            "xlsx".to_string(),
            "csv".to_string(),
            "json".to_string(),
        ]
    });
    let stem = out_path.with_extension("");

    for format in &formats {
        match format.to_lowercase().as_str() {
            "xlsx" => {
                export::write_xlsx(&out_path, &docs)?;
                println!("xlsx: {}", out_path.display());
            }
            "csv" => {
                let pages_csv = with_suffix(&stem, "_pages.csv");
                let structured_csv = with_suffix(&stem, "_structured.csv");
                export::write_csv_pages(&pages_csv, &docs)?;
                export::write_csv_structured(&structured_csv, &docs)?;
                println!("csv: {}", pages_csv.display());
                println!("csv: {}", structured_csv.display());
            }
            "json" => {
                let json_path = with_suffix(&stem, ".json");
                export::write_json(&json_path, &docs)?;
                println!("json: {}", json_path.display());
            }
            other => eprintln!("unknown format ignored: {other}"),
        }
    }

    let ok = docs.iter().filter(|d| d.ok).count();
    let failed = total - ok;
    let pages: usize = docs.iter().map(|d| d.pages.len()).sum();
    println!(
        "{} file(s), {} ok, {} failed, {} page(s)",
        total, ok, failed, pages
    );

    Ok(ExitCode::SUCCESS)
}

fn resolve_output(output: Option<&Path>, root: &Path, cfg: &config::Config) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let folder_name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".to_string());
    let default_name = format!(
        "{}_PDF_Extraction_{}_{}.xlsx",
        config::sanitize(&cfg.prefix),
        config::sanitize(&folder_name),
        stamp
    );

    match output {
        None => root.join(default_name),
        Some(path) if path.is_dir() => path.join(default_name),
        Some(path) if path.extension().is_some() => path.to_path_buf(),
        Some(path) => {
            let _ = std::fs::create_dir_all(path);
            path.join(default_name)
        }
    }
}

fn with_suffix(stem: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{}", stem.to_string_lossy(), suffix))
}

fn truncate(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut out = String::new();
    for (i, ch) in text.chars().enumerate() {
        if i >= max_chars {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}
