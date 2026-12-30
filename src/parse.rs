use crate::config::Config;
use regex::{Regex, RegexBuilder};

#[derive(Debug, Clone, Default)]
pub struct Structured {
    pub document_name: String,
    pub subject: String,
    pub reached_signature: bool,
    pub subject_lines: usize,
    pub confidence: f32,
}

fn ci(pattern: &str) -> Option<Regex> {
    RegexBuilder::new(pattern).case_insensitive(true).build().ok()
}

/// Pull the document reference and the subject block out of the first-page text,
/// using the patterns from the settings file.
pub fn parse_structured(text: &str, file_stem: &str, cfg: &Config) -> Structured {
    let mut out = Structured {
        document_name: file_stem.to_string(),
        subject: String::new(),
        reached_signature: false,
        subject_lines: 0,
        confidence: 0.0,
    };

    if text.trim().is_empty() {
        out.confidence = 0.0;
        return out;
    }

    // 1. Reference: configured pattern, then a looser fallback, then the file name.
    let mut found_ref = false;
    if let Some(re) = ci(&cfg.ur_ref_pattern) {
        if let Some(caps) = re.captures(text) {
            if let Some(m) = caps.get(1) {
                let v = m.as_str().trim();
                if !v.is_empty() {
                    out.document_name = v.to_string();
                    found_ref = true;
                }
            }
        }
    }
    if !found_ref {
        if let Some(re) = ci(r"(?:our|your|ur|ref|reference)\s+(?:ref|reference)?\.?\s*[:=]?\s*([^\r\n]+)") {
            if let Some(caps) = re.captures(text) {
                if let Some(m) = caps.get(1) {
                    let v = m.as_str().trim();
                    if !v.is_empty() {
                        out.document_name = v.to_string();
                    }
                }
            }
        }
    }

    // 2. Subject block: from the subject line until a signature line.
    let lines: Vec<&str> = text.lines().collect();
    let start_re = ci(&cfg.subject_pattern);
    let mut subject_start: Option<usize> = None;

    if let Some(re) = &start_re {
        for (i, line) in lines.iter().enumerate() {
            if re.is_match(line) {
                subject_start = Some(i);
                break;
            }
        }
    }

    if let Some(start) = subject_start {
        let capture_re = ci(&format!("{}(.*)", cfg.subject_pattern));
        let mut subject_lines: Vec<String> = Vec::new();
        let mut reached = false;

        if let Some(re) = &capture_re {
            if let Some(caps) = re.captures(lines[start]) {
                if let Some(m) = caps.get(1) {
                    let v = m.as_str().trim();
                    if !v.is_empty() {
                        subject_lines.push(v.to_string());
                    }
                }
            }
        }

        for line in lines.iter().skip(start + 1) {
            let current = line.trim();
            if matches_signature(current, cfg) {
                reached = true;
                break;
            }

            if current.is_empty() {
                if !subject_lines.is_empty() {
                    subject_lines.push(String::new());
                }
                continue;
            }

            if subject_lines.len() < 5 && is_other_header(current) {
                break;
            }

            subject_lines.push(current.to_string());
        }

        let joined = subject_lines.join("\n");
        out.subject_lines = subject_lines.iter().filter(|l| !l.trim().is_empty()).count();
        out.subject = joined.trim().to_string();
        out.reached_signature = reached;
    } else {
        let fallback = fallback_content(text, cfg);
        if !fallback.is_empty() {
            out.subject = fallback.clone();
            out.subject_lines = fallback.lines().filter(|l| !l.trim().is_empty()).count();
        }
    }

    out.confidence = if out.reached_signature { 0.95 } else { 0.85 };
    out
}

fn matches_signature(line: &str, cfg: &Config) -> bool {
    for pattern in &cfg.signature_patterns {
        if pattern.trim().is_empty() {
            continue;
        }
        if let Some(re) = ci(pattern) {
            if re.is_match(line) {
                return true;
            }
        }
    }
    false
}

fn is_other_header(line: &str) -> bool {
    match ci(r"^\s*(?:Date|To|From|CC|BCC|Attachments|Re|Fwd)\s*[:=]?\s*") {
        Some(re) => re.is_match(line),
        None => false,
    }
}

/// Last resort: text between "Dear"/"Hello"/"To:" and the first signature line, max 20 lines.
fn fallback_content(text: &str, cfg: &Config) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut started = false;

    for line in text.lines() {
        let current = line.trim();
        if !started {
            let lower = current.to_lowercase();
            if lower.starts_with("dear") || lower.starts_with("hello") || lower.starts_with("to:") {
                started = true;
            }
            continue;
        }
        if matches_signature(current, cfg) {
            break;
        }
        if current.is_empty() && out.is_empty() {
            continue;
        }
        out.push(current.to_string());
        if out.len() >= 20 {
            break;
        }
    }

    out.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::parse_structured;
    use crate::config::Config;

    #[test]
    fn pulls_reference_and_subject() {
        let text = "Date: today\nur Ref.: SYS-2024-001\nSubject: Supply of valves\nPlease deliver to site.\nYours faithfully,\nAhmed";
        let cfg = Config::default();
        let s = parse_structured(text, "file", &cfg);
        assert_eq!(s.document_name, "SYS-2024-001");
        assert!(s.subject.contains("Supply of valves"));
        assert!(s.reached_signature);
    }

    #[test]
    fn falls_back_to_file_name() {
        let cfg = Config::default();
        let s = parse_structured("Nothing useful here", "MEMO-12", &cfg);
        assert_eq!(s.document_name, "MEMO-12");
    }
}
