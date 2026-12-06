//! Reads recent Windows Application Event Log entries for crashed Java
//! processes, mirroring Crash-Assistant's `TerminatedProcessesFinder`.
//!
//! When the JVM dies hard in native code (for example `0xc0000409` or a GPU
//! driver / overlay hook fault) it often exits without writing an `hs_err`
//! file. Windows still records the faulting DLL and exception code under
//! Event ID 1000 (`Application Error`) and freezes under Event ID 1002
//! (`Application Hang`).

use std::collections::BTreeMap;

use crate::api::crash_analysis::{
    CrashFinding, CrashSeverity, CrashSourceKind,
};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How recent a Windows Event Log entry must be relative to the run's end.
const MAX_EVENT_AGE_SECONDS: u64 = 120;

/// Queries Windows `Application` log for critical/error events belonging to
/// the exact exited JVM `expected_pid` near `anchor_epoch` (Unix seconds).
///
/// Without a known PID, returns nothing so an event from another running Java
/// process can never be attributed to this instance.
#[cfg(target_os = "windows")]
pub async fn findings_for_run(
    anchor_epoch: Option<u64>,
    expected_pid: Option<u32>,
) -> Vec<CrashFinding> {
    use tokio::process::Command;

    let Some(expected_pid) = expected_pid else {
        return Vec::new();
    };

    // Only query when the run ended recently; old logs cannot match a 2-minute
    // event window.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Some(anchor) = anchor_epoch
        && anchor > 0
        && now.abs_diff(anchor) > MAX_EVENT_AGE_SECONDS
    {
        return Vec::new();
    }

    let query = "*[System[(EventID=1000 or EventID=1002) and TimeCreated[timediff(@SystemTime) <= 120000]]]";
    let mut cmd = Command::new("wevtutil.exe");
    cmd.args([
        "qe",
        "Application",
        &format!("/q:{query}"),
        "/f:xml",
        "/rd:true",
        "/c:20",
    ])
    .creation_flags(CREATE_NO_WINDOW)
    .kill_on_drop(true);

    let output = match tokio::time::timeout(
        std::time::Duration::from_secs(3),
        cmd.output(),
    )
    .await
    {
        Ok(Ok(output)) if output.status.success() => output,
        _ => return Vec::new(),
    };

    let xml = String::from_utf8_lossy(&output.stdout);
    parse_events_xml(&xml, anchor_epoch, expected_pid)
}

#[cfg(not(target_os = "windows"))]
pub async fn findings_for_run(
    _anchor_epoch: Option<u64>,
    _expected_pid: Option<u32>,
) -> Vec<CrashFinding> {
    Vec::new()
}

struct ParsedEvent {
    provider: String,
    event_id: u32,
    timestamp_epoch: Option<u64>,
    data: Vec<(String, String)>,
}

/// Parses concatenated `<Event ...>...</Event>` XML blocks returned by
/// `wevtutil qe Application /f:xml`, accepting only events whose process ID
/// matches `expected_pid`.
pub fn parse_events_xml(
    xml: &str,
    anchor_epoch: Option<u64>,
    expected_pid: u32,
) -> Vec<CrashFinding> {
    let mut findings = Vec::new();
    let mut rest = xml;

    while let Some(start) = rest.find("<Event") {
        let after_start = &rest[start..];
        let Some(end) = after_start.find("</Event>") else {
            break;
        };
        let block = &after_start[..end + "</Event>".len()];
        rest = &after_start[end + "</Event>".len()..];

        let Some(event) = parse_single_event(block) else {
            continue;
        };
        if let (Some(anchor), Some(ts)) = (anchor_epoch, event.timestamp_epoch)
            && anchor > 0
            && ts.abs_diff(anchor) > MAX_EVENT_AGE_SECONDS
        {
            continue;
        }
        if let Some(finding) = classify_event(&event, expected_pid) {
            findings.push(finding);
        }
    }

    findings
}

fn parse_single_event(block: &str) -> Option<ParsedEvent> {
    let provider = extract_attr(block, "<Provider", "Name").unwrap_or_default();
    let event_id = extract_tag_text(block, "EventID")
        .and_then(|s| s.trim().parse::<u32>().ok())?;
    let timestamp_epoch = extract_attr(block, "<TimeCreated", "SystemTime")
        .and_then(|iso| chrono::DateTime::parse_from_rfc3339(&iso).ok())
        .and_then(|dt| dt.timestamp().try_into().ok());

    let mut data = Vec::new();
    let mut cursor = block;
    while let Some(pos) = cursor.find("<Data") {
        let slice = &cursor[pos..];
        let Some(open_end) = slice.find('>') else {
            break;
        };
        let open_tag = &slice[..open_end + 1];
        if open_tag.ends_with("/>") {
            cursor = &slice[open_end + 1..];
            continue;
        }
        let name = extract_attr_in_tag(open_tag, "Name").unwrap_or_default();
        let after_open = &slice[open_end + 1..];
        let Some(close_pos) = after_open.find("</Data>") else {
            break;
        };
        let value = after_open[..close_pos].trim().to_string();
        data.push((name, value));
        cursor = &after_open[close_pos + "</Data>".len()..];
    }

    Some(ParsedEvent {
        provider,
        event_id,
        timestamp_epoch,
        data,
    })
}

fn parse_event_pid(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else if trimmed.chars().any(|c| matches!(c, 'a'..='f' | 'A'..='F')) {
        u32::from_str_radix(trimmed, 16).ok()
    } else {
        trimmed.parse::<u32>().ok()
    }
}

fn classify_event(
    event: &ParsedEvent,
    expected_pid: u32,
) -> Option<CrashFinding> {
    let mentions_java = event.data.iter().any(|(_, v)| {
        let lower = v.to_ascii_lowercase();
        lower == "java.exe"
            || lower == "javaw.exe"
            || lower.ends_with("\\java.exe")
            || lower.ends_with("\\javaw.exe")
    });
    if !mentions_java {
        return None;
    }

    // Event ID 1002: Application Hang ("stopped interacting with Windows").
    if event.event_id == 1002
        || event.provider.eq_ignore_ascii_case("Application Hang")
    {
        let pid_raw = find_field(&event.data, &["ProcessId", "PID"], 2)?;
        if parse_event_pid(pid_raw) != Some(expected_pid) {
            return None;
        }
        let app = event
            .data
            .first()
            .map(|(_, v)| v.as_str())
            .unwrap_or("javaw.exe");
        return Some(CrashFinding {
            rule: "exit_not_responding".to_string(),
            severity: CrashSeverity::Critical,
            source: CrashSourceKind::WinEvent,
            source_name: "Windows Event Log".to_string(),
            evidence: format!(
                "Application Hang (Event ID 1002, PID {expected_pid}): {app} stopped interacting with Windows"
            ),
            values: BTreeMap::new(),
        });
    }

    // Event ID 1000: Application Error (faulting module + exception code).
    if event.event_id == 1000
        || event.provider.eq_ignore_ascii_case("Application Error")
    {
        let pid_raw = find_field(
            &event.data,
            &["FaultingProcessId", "ProcessId", "PID"],
            8,
        )?;
        if parse_event_pid(pid_raw) != Some(expected_pid) {
            return None;
        }
        let module =
            find_field(&event.data, &["ModuleName", "FaultingModuleName"], 3)?;
        let module_trimmed = module.trim();
        let module_lower = module_trimmed.to_ascii_lowercase();
        if module_trimmed.is_empty()
            || module_lower == "unknown"
            || module_lower == "java.exe"
            || module_lower == "javaw.exe"
        {
            return None;
        }

        let code = find_field(&event.data, &["ExceptionCode"], 6)
            .unwrap_or_default()
            .trim()
            .to_string();
        let evidence = if code.is_empty() {
            format!(
                "Application Error (Event ID 1000): Faulting module {module_trimmed}"
            )
        } else {
            format!(
                "Application Error (Event ID 1000): Faulting module {module_trimmed}, Exception code {code}"
            )
        };

        let mut values = BTreeMap::new();
        values.insert("library".to_string(), module_trimmed.to_string());
        if !code.is_empty() {
            values.insert("code".to_string(), code);
        }

        let rule = if module_lower.starts_with("nvoglv")
            || module_lower.starts_with("nvd3dum")
        {
            "gpu_driver_nvidia"
        } else if module_lower.starts_with("ati")
            || module_lower.starts_with("amdvlk")
            || module_lower.starts_with("amdxx")
        {
            "gpu_driver_amd"
        } else if (module_lower.starts_with("ig")
            && module_lower.contains("icd"))
            || module_lower.starts_with("igd")
        {
            "gpu_driver_intel"
        } else if module_lower == "physx_64.dll" {
            "win_event_physx"
        } else if module_lower.starts_with("jemalloc") {
            "native_allocator"
        } else if module_lower.contains("openal")
            || module_lower.contains("oal")
        {
            "native_audio"
        } else if module_lower == "jvm.dll" {
            "jvm_itself_failed"
        } else {
            "win_event_faulting_module"
        };

        let severity = if rule == "jvm_itself_failed" {
            CrashSeverity::Warning
        } else {
            CrashSeverity::Critical
        };

        return Some(CrashFinding {
            rule: rule.to_string(),
            severity,
            source: CrashSourceKind::WinEvent,
            source_name: "Windows Event Log".to_string(),
            evidence,
            values,
        });
    }

    None
}

fn find_field<'a>(
    data: &'a [(String, String)],
    names: &[&str],
    fallback_index: usize,
) -> Option<&'a str> {
    for (k, v) in data {
        if names.iter().any(|n| k.eq_ignore_ascii_case(n)) && !v.is_empty() {
            return Some(v.as_str());
        }
    }
    data.get(fallback_index)
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty())
}

fn extract_tag_text<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let after_open = &xml[start..];
    let gt = after_open.find('>')?;
    let body = &after_open[gt + 1..];
    let close = format!("</{tag}>");
    let end = body.find(&close)?;
    Some(&body[..end])
}

fn extract_attr(xml: &str, tag_prefix: &str, attr: &str) -> Option<String> {
    let start = xml.find(tag_prefix)?;
    let slice = &xml[start..];
    let gt = slice.find('>')?;
    extract_attr_in_tag(&slice[..gt + 1], attr)
}

fn extract_attr_in_tag(tag: &str, attr: &str) -> Option<String> {
    for quote in ['\'', '"'] {
        let needle = format!("{attr}={quote}");
        if let Some(pos) = tag.find(&needle) {
            let after = &tag[pos + needle.len()..];
            if let Some(end) = after.find(quote) {
                return Some(after[..end].to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_nvidia_and_physx_application_errors_for_matching_pid() {
        let xml = r#"
<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='Application Error'/>
    <EventID>1000</EventID>
    <TimeCreated SystemTime='2026-12-06T12:00:00.000Z'/>
  </System>
  <EventData>
    <Data>javaw.exe</Data>
    <Data>21.0.5.0</Data>
    <Data>66e8a123</Data>
    <Data>nvoglv64.dll</Data>
    <Data>32.0.15.6603</Data>
    <Data>66e8a456</Data>
    <Data>c0000409</Data>
    <Data>0000000000123456</Data>
    <Data>0x1a2b</Data>
  </EventData>
</Event>
<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='Application Error'/>
    <EventID>1000</EventID>
    <TimeCreated SystemTime='2026-12-06T12:00:05.000Z'/>
  </System>
  <EventData>
    <Data>java.exe</Data>
    <Data>21.0.5.0</Data>
    <Data>66e8a123</Data>
    <Data>PhysX_64.dll</Data>
    <Data>5.0.0.0</Data>
    <Data>66e8a456</Data>
    <Data>c0000005</Data>
    <Data>0000000000000000</Data>
    <Data>0x1a2b</Data>
  </EventData>
</Event>
<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='Application Error'/>
    <EventID>1000</EventID>
    <TimeCreated SystemTime='2026-12-06T12:00:06.000Z'/>
  </System>
  <EventData>
    <Data>javaw.exe</Data>
    <Data>21.0.5.0</Data>
    <Data>66e8a123</Data>
    <Data>atio6axx.dll</Data>
    <Data>1.0.0.0</Data>
    <Data>66e8a456</Data>
    <Data>c0000005</Data>
    <Data>0000000000000000</Data>
    <Data>0x9999</Data>
  </EventData>
</Event>
"#;
        let findings = parse_events_xml(xml, None, 0x1a2b);
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].rule, "gpu_driver_nvidia");
        assert_eq!(findings[0].values["library"], "nvoglv64.dll");
        assert_eq!(findings[1].rule, "win_event_physx");
        assert_eq!(findings[1].values["library"], "PhysX_64.dll");
    }

    #[test]
    fn classifies_application_hang_and_ignores_non_java_or_wrong_pid() {
        let xml = r#"
<Event>
  <System>
    <Provider Name='Application Error'/>
    <EventID>1000</EventID>
  </System>
  <EventData>
    <Data>chrome.exe</Data>
    <Data>1.0</Data>
    <Data>0</Data>
    <Data>nvoglv64.dll</Data>
    <Data>1.0</Data>
    <Data>0</Data>
    <Data>c0000005</Data>
    <Data>0</Data>
    <Data>0x2222</Data>
  </EventData>
</Event>
<Event>
  <System>
    <Provider Name='Application Hang'/>
    <EventID>1002</EventID>
  </System>
  <EventData>
    <Data>javaw.exe</Data>
    <Data>21.0.5.0</Data>
    <Data>0x2222</Data>
  </EventData>
</Event>
<Event>
  <System>
    <Provider Name='Application Hang'/>
    <EventID>1002</EventID>
  </System>
  <EventData>
    <Data>javaw.exe</Data>
    <Data>21.0.5.0</Data>
    <Data>0x3333</Data>
  </EventData>
</Event>
"#;
        let findings = parse_events_xml(xml, None, 0x2222);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "exit_not_responding");
        assert_eq!(findings[0].source, CrashSourceKind::WinEvent);
    }
}
