use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// All tunables. Stored as JSON in the settings file and overridden by CLI flags.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// File name prefix to match (case-insensitive). Empty matches every file.
    pub prefix: String,
    /// Wildcard on the file name, e.g. *.pdf
    pub file_filter: String,
    /// Search subfolders
    pub recursive: bool,
    /// Tesseract language(s), e.g. eng or eng+ara
    pub ocr_language: String,
    /// DPI hint passed to tesseract
    pub ocr_dpi: u32,
    /// Width in pixels used when rendering a page for OCR
    pub render_width: u32,
    /// Minimum characters on a page before the text layer is trusted
    pub min_text_chars: usize,
    /// Maximum pages per PDF; 0 = all pages
    pub max_pages: u32,
    /// Try the PDF text layer before OCR
    pub use_text_layer: bool,
    /// Always OCR, ignoring the text layer
    pub force_ocr: bool,
    /// Regex with one capture group for the document reference
    pub ur_ref_pattern: String,
    /// Regex matching the start of the subject line; the rest of the line is the subject
    pub subject_pattern: String,
    /// Regexes that mark the end of the subject text
    pub signature_patterns: Vec<String>,
    /// Path to the tesseract executable; empty = look on PATH
    pub tesseract_path: Option<String>,
    /// Folder with the .traineddata files
    pub tessdata_dir: Option<String>,
    /// Path to pdfium.dll / libpdfium.so if not next to the exe
    pub pdfium_path: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            prefix: "SYS".to_string(),
            file_filter: "*.pdf".to_string(),
            recursive: true,
            ocr_language: "eng".to_string(),
            ocr_dpi: 300,
            render_width: 2000,
            min_text_chars: 10,
            max_pages: 0,
            use_text_layer: true,
            force_ocr: false,
            ur_ref_pattern: r"ur\s+Ref\.?\s*[:=]?\s*([^\r\n]+)".to_string(),
            subject_pattern: r"^\s*Subject\s*[:=]?\s*".to_string(),
            signature_patterns: vec![
                r"^\s*Yours\s+faithfully[,\.]?\s*$".to_string(),
                r"^\s*Yours\s+sincerely[,\.]?\s*$".to_string(),
                r"^\s*Regards[,\.]?\s*$".to_string(),
                r"^\s*Best\s+regards[,\.]?\s*$".to_string(),
                r"^\s*Sincerely[,\.]?\s*$".to_string(),
            ],
            tesseract_path: None,
            tessdata_dir: None,
            pdfium_path: None,
        }
    }
}

/// Default settings file location, per platform.
pub fn config_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("pdfocr").join("config.json");
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("pdfocr").join("config.json");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("pdfocr").join("config.json");
    }
    PathBuf::from("pdfocr-config.json")
}

pub fn load(path: Option<&PathBuf>) -> Config {
    let p = match path {
        Some(p) => p.clone(),
        None => config_path(),
    };
    match fs::read_to_string(&p) {
        Ok(text) => serde_json::from_str::<Config>(&text).unwrap_or_default(),
        Err(_) => Config::default(),
    }
}

pub fn save(path: Option<&PathBuf>, cfg: &Config) -> Result<PathBuf, String> {
    let p = match path {
        Some(p) => p.clone(),
        None => config_path(),
    };
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&p, text).map_err(|e| e.to_string())?;
    Ok(p)
}

/// Keep only letters, digits, '-' and '_' so a value is safe in a file name.
pub fn sanitize(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}
