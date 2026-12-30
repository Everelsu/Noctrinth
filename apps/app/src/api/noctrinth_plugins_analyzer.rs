//! Static security analyzer for local Noctrinth plugin & theme packages.
//!
//! Scans `.zip` archives and single-file `.js` / `.mjs` plugins before
//! installation, surfacing potential risks (dynamic execution, obfuscation,
//! auth/token access, binaries, external hosts, process execution) without
//! blocking power users who explicitly trust a package.

use std::collections::BTreeSet;
use std::io::{Cursor, Read};

use serde::Serialize;

use super::{PluginManifest, sanitize_relative_path};

const MAX_SCAN_FILE_BYTES: usize = 512 * 1024;
const MAX_FINDINGS: usize = 60;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum FindingSeverity {
    Info,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSecurityFinding {
    pub severity: FindingSeverity,
    pub code: String,
    pub message: String,
    pub file: String,
    pub line: Option<usize>,
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSecurityReport {
    pub risk_level: String,
    pub findings: Vec<PluginSecurityFinding>,
    pub domains: Vec<String>,
    pub files_scanned: usize,
    pub has_binaries: bool,
    pub has_host: bool,
}

struct AnalyzerState {
    findings: Vec<PluginSecurityFinding>,
    domains: BTreeSet<String>,
    files_scanned: usize,
    has_binaries: bool,
    has_host: bool,
}

impl AnalyzerState {
    fn new(manifest: &PluginManifest) -> Self {
        let mut state = Self {
            findings: Vec::new(),
            domains: BTreeSet::new(),
            files_scanned: 0,
            has_binaries: false,
            has_host: manifest.host.is_some(),
        };
        if state.has_host {
            state.push(
                FindingSeverity::High,
                "external_host",
                "Declares an external host process that runs natively on your OS",
                "plugin.json",
                None,
                None,
            );
        }
        state
    }

    fn push(
        &mut self,
        severity: FindingSeverity,
        code: &str,
        message: &str,
        file: &str,
        line: Option<usize>,
        snippet: Option<&str>,
    ) {
        if self.findings.len() >= MAX_FINDINGS {
            return;
        }
        let cleaned_snippet = snippet.map(|s| {
            let trimmed = s.trim();
            if trimmed.len() > 140 {
                format!("{}...", &trimmed[..140])
            } else {
                trimmed.to_string()
            }
        });
        self.findings.push(PluginSecurityFinding {
            severity,
            code: code.to_string(),
            message: message.to_string(),
            file: file.to_string(),
            line,
            snippet: cleaned_snippet,
        });
    }

    fn scan_file(&mut self, rel_path: &str, bytes: &[u8]) {
        self.files_scanned += 1;
        let lower = rel_path.to_ascii_lowercase();
        if is_binary_or_script_exec(&lower) {
            self.has_binaries = true;
            self.push(
                FindingSeverity::High,
                "executable_file",
                "Package contains an executable, shared library, or shell script",
                rel_path,
                None,
                None,
            );
            return;
        }

        if !is_scannable_text(&lower) {
            return;
        }

        let slice = if bytes.len() > MAX_SCAN_FILE_BYTES {
            &bytes[..MAX_SCAN_FILE_BYTES]
        } else {
            bytes
        };
        let Ok(text) = std::str::from_utf8(slice) else {
            return;
        };

        let mut reported_codes: BTreeSet<&'static str> = BTreeSet::new();

        for (idx, raw_line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line_lc = raw_line.to_ascii_lowercase();

            extract_urls(raw_line, &mut self.domains);

            if !reported_codes.contains("dynamic_eval")
                && (contains_word_call(raw_line, "eval")
                    || raw_line.contains("new Function(")
                    || raw_line.contains("new Function ("))
            {
                reported_codes.insert("dynamic_eval");
                self.push(
                    FindingSeverity::High,
                    "dynamic_eval",
                    "Uses dynamic code execution (eval / new Function)",
                    rel_path,
                    Some(line_no),
                    Some(raw_line),
                );
            }

            if !reported_codes.contains("obfuscation")
                && (count_hex_escapes(raw_line) >= 12
                    || (raw_line.len() > 2000 && !lower.ends_with(".css") && !lower.ends_with(".svg") && !lower.ends_with(".json"))
                    || (raw_line.contains("atob(") && has_long_base64_literal(raw_line)))
            {
                reported_codes.insert("obfuscation");
                self.push(
                    FindingSeverity::High,
                    "obfuscation",
                    "Contains obfuscated, heavily hex-escaped, or encoded script payload",
                    rel_path,
                    Some(line_no),
                    Some(raw_line),
                );
            }

            if !reported_codes.contains("auth_access")
                && (line_lc.contains("mr_auth")
                    || line_lc.contains("modrinth_login")
                    || line_lc.contains("ely_login")
                    || line_lc.contains("access_token")
                    || line_lc.contains("refresh_token")
                    || line_lc.contains("tauri_signing"))
            {
                reported_codes.insert("auth_access");
                self.push(
                    FindingSeverity::High,
                    "auth_access",
                    "References launcher authentication commands or session tokens",
                    rel_path,
                    Some(line_no),
                    Some(raw_line),
                );
            }

            if !reported_codes.contains("process_exec")
                && (line_lc.contains("child_process")
                    || line_lc.contains("subprocess")
                    || line_lc.contains("os.system(")
                    || line_lc.contains("powershell")
                    || line_lc.contains("cmd.exe")
                    || line_lc.contains("/bin/sh"))
            {
                reported_codes.insert("process_exec");
                self.push(
                    FindingSeverity::High,
                    "process_exec",
                    "Spawns external system shell or OS commands",
                    rel_path,
                    Some(line_no),
                    Some(raw_line),
                );
            }

            if !reported_codes.contains("tauri_invoke")
                && (raw_line.contains("__TAURI__")
                    || raw_line.contains("__TAURI_INTERNALS__")
                    || raw_line.contains("plugin:mr-auth")
                    || raw_line.contains("plugin:auth"))
            {
                reported_codes.insert("tauri_invoke");
                self.push(
                    FindingSeverity::Medium,
                    "tauri_invoke",
                    "Calls internal Tauri IPC bridge directly",
                    rel_path,
                    Some(line_no),
                    Some(raw_line),
                );
            }

            if !reported_codes.contains("fs_direct")
                && (line_lc.contains("noctrinth.fs")
                    || line_lc.contains("ctx.fs")
                    || line_lc.contains("plugins_fs_"))
            {
                reported_codes.insert("fs_direct");
                self.push(
                    FindingSeverity::Medium,
                    "fs_direct",
                    "Reads or writes files on disk via plugin filesystem bridge",
                    rel_path,
                    Some(line_no),
                    Some(raw_line),
                );
            }
        }
    }

    fn finish(mut self) -> PluginSecurityReport {
        if !self.domains.is_empty() {
            let domain_list: Vec<String> = self.domains.iter().cloned().collect();
            self.push(
                FindingSeverity::Low,
                "network_domains",
                &format!(
                    "References {} external host(s): {}",
                    domain_list.len(),
                    domain_list
                        .iter()
                        .take(5)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                "package",
                None,
                None,
            );
        }

        self.findings
            .sort_by(|a, b| b.severity.cmp(&a.severity).then_with(|| a.file.cmp(&b.file)));

        let max_severity = self
            .findings
            .iter()
            .map(|f| f.severity)
            .max()
            .unwrap_or(FindingSeverity::Info);

        let risk_level = match max_severity {
            FindingSeverity::High => "high",
            FindingSeverity::Medium => "medium",
            FindingSeverity::Low | FindingSeverity::Info => "low",
        }
        .to_string();

        PluginSecurityReport {
            risk_level,
            findings: self.findings,
            domains: self.domains.into_iter().collect(),
            files_scanned: self.files_scanned,
            has_binaries: self.has_binaries,
            has_host: self.has_host,
        }
    }
}

fn is_binary_or_script_exec(lower: &str) -> bool {
    [
        ".exe", ".dll", ".so", ".dylib", ".bat", ".cmd", ".ps1", ".sh",
        ".msi", ".appimage", ".vbs", ".com", ".scr",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

fn is_scannable_text(lower: &str) -> bool {
    [
        ".js", ".mjs", ".cjs", ".ts", ".jsx", ".tsx", ".css", ".html", ".htm",
        ".py", ".lua", ".json", ".svg",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

fn contains_word_call(line: &str, name: &str) -> bool {
    let needle = format!("{name}(");
    let mut start = 0;
    while let Some(pos) = line[start..].find(&needle) {
        let abs = start + pos;
        let prev = line[..abs].chars().next_back();
        if !prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '$') {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

fn count_hex_escapes(line: &str) -> usize {
    line.matches("\\x").count() + line.matches("\\u00").count()
}

fn has_long_base64_literal(line: &str) -> bool {
    let mut run = 0usize;
    for ch in line.chars() {
        if ch.is_ascii_alphanumeric() || ch == '+' || ch == '/' || ch == '=' {
            run += 1;
            if run >= 180 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

fn extract_urls(line: &str, domains: &mut BTreeSet<String>) {
    for scheme in ["https://", "http://"] {
        let mut cursor = 0;
        while let Some(pos) = line[cursor..].find(scheme) {
            let start = cursor + pos;
            let rest = &line[start..];
            let end = rest
                .find(|c: char| {
                    c.is_whitespace()
                        || matches!(
                            c,
                            '"' | '\'' | '`' | ')' | ']' | '>' | '<' | ',' | ';'
                        )
                })
                .unwrap_or(rest.len());
            if let Ok(parsed) = url::Url::parse(&rest[..end])
                && let Some(host) = parsed.host_str()
            {
                let host_lc = host.to_ascii_lowercase();
                if !host_lc.is_empty() && host_lc != "localhost" && host_lc != "127.0.0.1" {
                    domains.insert(host_lc);
                }
            }
            cursor = start + scheme.len();
        }
    }
}

pub fn analyze_zip_bytes(
    manifest: &PluginManifest,
    manifest_prefix: &str,
    bytes: &[u8],
) -> PluginSecurityReport {
    let mut state = AnalyzerState::new(manifest);
    let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) else {
        return state.finish();
    };

    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            continue;
        };
        let Ok(raw_name) = entry.name() else {
            continue;
        };
        let normalized = raw_name.replace('\\', "/");
        let stripped = if !manifest_prefix.is_empty() {
            match normalized.strip_prefix(manifest_prefix) {
                Some(rest) => rest,
                None => continue,
            }
        } else {
            normalized.as_str()
        };
        if stripped.is_empty() || stripped.ends_with('/') {
            continue;
        }
        if sanitize_relative_path(stripped).is_none() {
            continue;
        }
        let mut buf = Vec::new();
        let _ = entry.take(MAX_SCAN_FILE_BYTES as u64 + 1).read_to_end(&mut buf);
        state.scan_file(stripped, &buf);
    }

    state.finish()
}

pub fn analyze_single_script(
    manifest: &PluginManifest,
    file_name: &str,
    bytes: &[u8],
) -> PluginSecurityReport {
    let mut state = AnalyzerState::new(manifest);
    state.scan_file(file_name, bytes);
    state.finish()
}
