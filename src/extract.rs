use crate::config::{sanitize, Config};
use crate::parse;
use pdfium_render::prelude::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageText {
    pub page: u32,
    pub text: String,
    pub confidence: f32,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocResult {
    pub file: String,
    pub size_bytes: u64,
    pub relative: String,
    pub ok: bool,
    pub error: Option<String>,
    pub pages: Vec<PageText>,
    pub document_name: String,
    pub subject: String,
    pub reached_signature: bool,
    pub subject_lines: usize,
    pub source_page: u32,
    pub confidence: f32,
    pub duration_ms: u64,
}

pub fn pdfium_library_file_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "pdfium.dll"
    } else if cfg!(target_os = "macos") {
        "libpdfium.dylib"
    } else {
        "libpdfium.so"
    }
}

/// Find and load the pdfium library (next to the exe, in the working folder,
/// via settings, or from the system).
pub fn bind_pdfium(cfg: &Config) -> Result<Pdfium, String> {
    if let Some(explicit) = &cfg.pdfium_path {
        let target = if Path::new(explicit).is_dir() {
            Path::new(explicit)
                .join(pdfium_library_file_name())
                .to_string_lossy()
                .to_string()
        } else {
            explicit.clone()
        };
        return match Pdfium::bind_to_library(target.as_str()) {
            Ok(bindings) => Ok(Pdfium::new(bindings)),
            Err(e) => Err(format!("could not load pdfium from {target}: {e}")),
        };
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(pdfium_library_file_name());
            if candidate.exists() {
                let s = candidate.to_string_lossy().to_string();
                if let Ok(bindings) = Pdfium::bind_to_library(s.as_str()) {
                    return Ok(Pdfium::new(bindings));
                }
            }
        }
    }

    let cwd_candidate = Path::new(".").join(pdfium_library_file_name());
    if cwd_candidate.exists() {
        let s = cwd_candidate.to_string_lossy().to_string();
        if let Ok(bindings) = Pdfium::bind_to_library(s.as_str()) {
            return Ok(Pdfium::new(bindings));
        }
    }

    match Pdfium::bind_to_system_library() {
        Ok(bindings) => Ok(Pdfium::new(bindings)),
        Err(e) => Err(format!(
            "could not load {} (put it next to the exe, pass --pdfium, or install pdfium): {e}",
            pdfium_library_file_name()
        )),
    }
}

struct PendingOcr {
    index: usize,
    image: PathBuf,
}

/// Tesseract next to the exe (bundled release), else on PATH.
fn resolve_tesseract(cfg: &Config) -> String {
    if let Some(path) = &cfg.tesseract_path {
        return path.clone();
    }
    let exe_name = if cfg!(target_os = "windows") {
        "tesseract.exe"
    } else {
        "tesseract"
    };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [dir.join("tesseract").join(exe_name), dir.join(exe_name)] {
                if candidate.exists() {
                    return candidate.to_string_lossy().to_string();
                }
            }
        }
    }
    "tesseract".to_string()
}

/// Tessdata folder: settings, then the folders this tool and the Windows build use
/// (C:\tessdata first on Windows), then tesseract's own default.
fn resolve_tessdata(cfg: &Config) -> Option<String> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(dir) = &cfg.tessdata_dir {
        candidates.push(PathBuf::from(dir));
    }

    if cfg!(target_os = "windows") {
        candidates.push(PathBuf::from(r"C:\tessdata"));
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("tesseract").join("tessdata"));
            candidates.push(dir.join("tessdata"));
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("tessdata"));
    }

    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .map(|p| p.to_string_lossy().to_string())
}

pub fn extract_file(
    pdfium: &Pdfium,
    cfg: &Config,
    path: &Path,
    relative: &str,
    work_dir: &Path,
) -> DocResult {
    let start = Instant::now();
    let size_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.clone());

    let mut result = DocResult {
        file: file_name,
        size_bytes,
        relative: relative.to_string(),
        ok: false,
        error: None,
        pages: Vec::new(),
        document_name: stem.clone(),
        subject: String::new(),
        reached_signature: false,
        subject_lines: 0,
        source_page: 1,
        confidence: 0.0,
        duration_ms: 0,
    };

    let document = match pdfium.load_pdf_from_file(path, None) {
        Ok(d) => d,
        Err(e) => {
            result.error = Some(format!("could not open PDF: {e}"));
            result.duration_ms = start.elapsed().as_millis() as u64;
            return result;
        }
    };

    let pages = document.pages();
    let total = pages.len();
    if total == 0 {
        result.error = Some("PDF has no pages".to_string());
        result.duration_ms = start.elapsed().as_millis() as u64;
        return result;
    }

    let limit: u16 = if cfg.max_pages == 0 {
        total
    } else {
        total.min(cfg.max_pages.min(u16::MAX as u32) as u16)
    };

    let mut pending: Vec<PendingOcr> = Vec::new();

    for index in 0u16..limit {
        let page_no = index as u32 + 1;
        let page = match pages.get(index) {
            Ok(p) => p,
            Err(e) => {
                result.pages.push(PageText {
                    page: page_no,
                    text: format!("[Error: {e}]"),
                    confidence: 0.0,
                    source: "Error".to_string(),
                });
                continue;
            }
        };

        let mut text = String::new();
        let mut source = "No text".to_string();
        let mut confidence = 0.0f32;

        if cfg.use_text_layer && !cfg.force_ocr {
            if let Ok(page_text) = page.text() {
                text = page_text.all();
            }
            if text.trim().chars().count() >= cfg.min_text_chars {
                source = "Text Layer".to_string();
                confidence = 1.0;
            } else {
                text.clear();
            }
        }

        if text.is_empty() {
            let image_path = work_dir.join(format!("{}_{}.png", sanitize(&result.file), page_no));
            let render_config = PdfRenderConfig::new().set_target_width(cfg.render_width as i32);
            match page.render_with_config(&render_config) {
                Ok(bitmap) => {
                    let image = bitmap.as_image();
                    if let Err(e) = image.save(&image_path) {
                        result.pages.push(PageText {
                            page: page_no,
                            text: format!("[Render error: {e}]"),
                            confidence: 0.0,
                            source: "Error".to_string(),
                        });
                        continue;
                    }
                    result.pages.push(PageText {
                        page: page_no,
                        text: String::new(),
                        confidence: 0.0,
                        source: "OCR".to_string(),
                    });
                    pending.push(PendingOcr {
                        index: result.pages.len() - 1,
                        image: image_path,
                    });
                }
                Err(e) => {
                    result.pages.push(PageText {
                        page: page_no,
                        text: format!("[Render error: {e}]"),
                        confidence: 0.0,
                        source: "Error".to_string(),
                    });
                }
            }
            continue;
        }

        result.pages.push(PageText {
            page: page_no,
            text: text.trim().to_string(),
            confidence,
            source,
        });
    }

    if !pending.is_empty() {
        let tesseract = resolve_tesseract(cfg);
        let language = cfg.ocr_language.clone();
        let dpi = cfg.ocr_dpi;
        let tessdata = resolve_tessdata(cfg);

        // OCR runs in parallel across pages; pdfium work stayed on this thread.
        let ocr_results: Vec<Result<(String, f32), String>> = pending
            .par_iter()
            .map(|p| run_tesseract(&tesseract, &p.image, &language, dpi, tessdata.as_deref()))
            .collect();

        for (item, outcome) in pending.iter().zip(ocr_results.into_iter()) {
            match outcome {
                Ok((text, conf)) => {
                    result.pages[item.index].text = text.trim().to_string();
                    result.pages[item.index].confidence = conf;
                    result.pages[item.index].source = "OCR".to_string();
                }
                Err(e) => {
                    result.pages[item.index].text = format!("[OCR error: {e}]");
                    result.pages[item.index].source = "Error".to_string();
                }
            }
            let _ = std::fs::remove_file(&item.image);
        }
    }

    if let Some(first) = result.pages.first() {
        let parsed = parse::parse_structured(&first.text, &stem, cfg);
        result.document_name = parsed.document_name;
        result.subject = parsed.subject;
        result.reached_signature = parsed.reached_signature;
        result.subject_lines = parsed.subject_lines;
        result.source_page = first.page;
        result.confidence = parsed.confidence;
    }

    result.ok = true;
    result.duration_ms = start.elapsed().as_millis() as u64;
    result
}

fn run_tesseract(
    tesseract: &str,
    image: &Path,
    language: &str,
    dpi: u32,
    tessdata: Option<&str>,
) -> Result<(String, f32), String> {
    let mut cmd = Command::new(tesseract);
    cmd.arg(image)
        .arg("stdout")
        .arg("-l")
        .arg(language)
        .arg("--dpi")
        .arg(dpi.to_string())
        .arg("tsv");

    if let Some(dir) = tessdata {
        cmd.env("TESSDATA_PREFIX", dir);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("could not run tesseract '{tesseract}': {e}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_tsv(&stdout))
}

/// Turn tesseract's TSV output into text lines plus a mean confidence (0..1).
pub fn parse_tsv(tsv: &str) -> (String, f32) {
    let mut lines_out: Vec<String> = Vec::new();
    let mut current_line: Vec<String> = Vec::new();
    let mut current_key: Option<(String, String, String)> = None;
    let mut conf_sum = 0.0f64;
    let mut conf_count = 0usize;

    for (idx, raw) in tsv.lines().enumerate() {
        if idx == 0 {
            continue;
        }
        let fields: Vec<&str> = raw.split('\t').collect();
        if fields.len() < 12 {
            continue;
        }
        if fields[0] != "5" {
            continue;
        }
        let word = fields[11].trim();
        if word.is_empty() {
            continue;
        }
        if let Ok(c) = fields[10].trim().parse::<f32>() {
            if c >= 0.0 {
                conf_sum += c as f64;
                conf_count += 1;
            }
        }

        let key = (
            fields[2].to_string(),
            fields[3].to_string(),
            fields[4].to_string(),
        );
        if let Some(previous) = &current_key {
            if *previous != key && !current_line.is_empty() {
                lines_out.push(current_line.join(" "));
                current_line.clear();
            }
        }
        current_key = Some(key);
        current_line.push(word.to_string());
    }

    if !current_line.is_empty() {
        lines_out.push(current_line.join(" "));
    }

    let confidence = if conf_count > 0 {
        (conf_sum / conf_count as f64) as f32 / 100.0
    } else {
        0.0
    };

    (lines_out.join("\n"), confidence)
}

#[cfg(test)]
mod tests {
    use super::parse_tsv;

    #[test]
    fn reads_words_and_confidence() {
        let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
5\t1\t1\t1\t1\t1\t0\t0\t10\t10\t90\tHello\n\
5\t1\t1\t1\t1\t2\t0\t0\t10\t10\t80\tworld\n\
5\t1\t1\t1\t2\t1\t0\t0\t10\t10\t70\tnext\n";
        let (text, conf) = parse_tsv(tsv);
        assert_eq!(text, "Hello world\nnext");
        assert!((conf - 0.8).abs() < 0.001);
    }
}
