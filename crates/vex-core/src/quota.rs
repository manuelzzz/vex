use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FIVE_HOURS_MS: u64 = 5 * 3600 * 1000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RealProviderWindow {
    pub provider: String,
    pub tokens_used: u64,
    pub cache_read_tokens: u64,
    pub requests_count: u64,
    pub window_start_ms: Option<u64>,
    pub resets_at_ms: Option<u64>,
    pub source: String,
}

#[derive(Deserialize)]
struct ClaudeJsonlLine {
    timestamp: Option<String>,
    #[serde(rename = "requestId")]
    request_id: Option<String>,
    message: Option<ClaudeMessage>,
}

#[derive(Deserialize)]
struct ClaudeMessage {
    usage: Option<ClaudeUsage>,
}

#[derive(Deserialize)]
struct ClaudeUsage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis() as u64
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parses an ISO-8601 UTC timestamp like `2026-12-01T16:10:05.123Z` into epoch milliseconds.
pub fn parse_iso8601_utc_ms(ts: &str) -> Option<u64> {
    let ts = ts.trim();
    if ts.len() < 19 {
        return None;
    }
    let y: i64 = ts.get(0..4)?.parse().ok()?;
    let m: i64 = ts.get(5..7)?.parse().ok()?;
    let d: i64 = ts.get(8..10)?.parse().ok()?;
    let hh: i64 = ts.get(11..13)?.parse().ok()?;
    let mm: i64 = ts.get(14..16)?.parse().ok()?;
    let ss: i64 = ts.get(17..19)?.parse().ok()?;

    let days = days_from_civil(y, m, d);
    let total_secs = days * 86_400 + hh * 3600 + mm * 60 + ss;
    if total_secs < 0 {
        return None;
    }
    Some((total_secs as u64) * 1000)
}

fn collect_recent_jsonl_files(dir: &Path, cutoff: SystemTime, out: &mut Vec<PathBuf>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_recent_jsonl_files(&path, cutoff, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified >= cutoff {
                        out.push(path);
                    }
                }
            }
        }
    }
}

pub fn read_claude_5h_usage(home: &Path, now: u64) -> RealProviderWindow {
    let projects_dir = home.join(".claude").join("projects");
    if !projects_dir.exists() {
        return RealProviderWindow {
            provider: "claude".to_string(),
            tokens_used: 0,
            cache_read_tokens: 0,
            requests_count: 0,
            window_start_ms: None,
            resets_at_ms: None,
            source: "none".to_string(),
        };
    }

    let window_cutoff_ms = now.saturating_sub(FIVE_HOURS_MS);
    let file_cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(6 * 3600))
        .unwrap_or(UNIX_EPOCH);

    let mut files = Vec::new();
    collect_recent_jsonl_files(&projects_dir, file_cutoff, &mut files);

    let mut seen_requests = HashSet::new();
    let mut tokens_used = 0u64;
    let mut cache_read_tokens = 0u64;
    let mut requests_count = 0u64;
    let mut min_ts: Option<u64> = None;

    for file_path in files {
        let file = match File::open(&file_path) {
            Ok(f) => f,
            Err(_) => continue,
        };
        let reader = BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            if !line.contains("\"usage\"") {
                continue;
            }
            let parsed: ClaudeJsonlLine = match serde_json::from_str(&line) {
                Ok(p) => p,
                Err(_) => continue,
            };
            let ts_ms = match parsed.timestamp.as_deref().and_then(parse_iso8601_utc_ms) {
                Some(t) if t >= window_cutoff_ms && t <= now + 60_000 => t,
                _ => continue,
            };
            let usage = match parsed.message.and_then(|m| m.usage) {
                Some(u) => u,
                None => continue,
            };

            if let Some(req_id) = parsed.request_id {
                if !seen_requests.insert(req_id) {
                    continue;
                }
            }

            let input = usage.input_tokens.unwrap_or(0);
            let output = usage.output_tokens.unwrap_or(0);
            let cache_create = usage.cache_creation_input_tokens.unwrap_or(0);
            let cache_read = usage.cache_read_input_tokens.unwrap_or(0);

            tokens_used += input + output + cache_create;
            cache_read_tokens += cache_read;
            requests_count += 1;
            min_ts = Some(match min_ts {
                Some(prev) => prev.min(ts_ms),
                None => ts_ms,
            });
        }
    }

    RealProviderWindow {
        provider: "claude".to_string(),
        tokens_used,
        cache_read_tokens,
        requests_count,
        window_start_ms: min_ts,
        resets_at_ms: min_ts.map(|t| t + FIVE_HOURS_MS),
        source: "local_logs".to_string(),
    }
}

pub fn read_dir_activity_5h(provider: &str, dir: &Path, now: u64) -> RealProviderWindow {
    if !dir.exists() {
        return RealProviderWindow {
            provider: provider.to_string(),
            tokens_used: 0,
            cache_read_tokens: 0,
            requests_count: 0,
            window_start_ms: None,
            resets_at_ms: None,
            source: "none".to_string(),
        };
    }

    let window_cutoff_ms = now.saturating_sub(FIVE_HOURS_MS);
    let mut requests_count = 0u64;
    let mut min_ts: Option<u64> = None;

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                        let ts_ms = dur.as_millis() as u64;
                        if ts_ms >= window_cutoff_ms && ts_ms <= now + 60_000 {
                            requests_count += 1;
                            min_ts = Some(match min_ts {
                                Some(prev) => prev.min(ts_ms),
                                None => ts_ms,
                            });
                        }
                    }
                }
            }
        }
    }

    RealProviderWindow {
        provider: provider.to_string(),
        tokens_used: 0,
        cache_read_tokens: 0,
        requests_count,
        window_start_ms: min_ts,
        resets_at_ms: min_ts.map(|t| t + FIVE_HOURS_MS),
        source: "local_logs".to_string(),
    }
}

/// Reads local CLI session logs (`~/.claude/projects`, `~/.gemini/antigravity-cli`, etc.)
/// to compute real 5-hour sliding window usage and reset timestamps.
pub fn get_provider_real_usage() -> Result<Vec<RealProviderWindow>, String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .ok_or_else(|| "Could not resolve home directory".to_string())?;

    let now = now_ms();
    let claude = read_claude_5h_usage(&home, now);
    let agy_dir = home.join(".gemini").join("antigravity-cli").join("conversations");
    let agy = read_dir_activity_5h("agy", &agy_dir, now);
    let gemini_dir = home.join(".gemini").join("tmp");
    let gemini = read_dir_activity_5h("gemini", &gemini_dir, now);

    Ok(vec![claude, agy, gemini])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_iso8601_utc_ms_parses_known_timestamp() {
        assert_eq!(parse_iso8601_utc_ms("1970-01-01T00:01:00.000Z"), Some(60_000));
        assert!(parse_iso8601_utc_ms("2026-12-01T16:10:05.123Z").is_some());
        assert_eq!(parse_iso8601_utc_ms("invalid"), None);
    }
}
