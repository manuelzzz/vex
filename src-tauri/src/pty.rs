use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PtyQuotaEvent {
    hit_limit: bool,
    resets_at_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParsedAgentStatus {
    Running,
    WaitingInput,
    Idle,
}

impl ParsedAgentStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::WaitingInput => "waiting_input",
            Self::Idle => "idle",
        }
    }
}

struct StatusTracker {
    status: ParsedAgentStatus,
    last_output_at: Instant,
    tail_buf: String,
    alive: Arc<AtomicBool>,
}

impl StatusTracker {
    fn new() -> Self {
        Self {
            status: ParsedAgentStatus::Running,
            last_output_at: Instant::now(),
            tail_buf: String::new(),
            alive: Arc::new(AtomicBool::new(true)),
        }
    }
}

/// Represents an active PTY session bound to a repository working directory.
struct PtySession {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    tracker: Arc<Mutex<StatusTracker>>,
}

/// Thread-safe manager for all concurrent agent PTY sessions.
#[derive(Default)]
pub struct PtyManager {
    sessions: Arc<Mutex<HashMap<String, PtySession>>>,
}

impl PtyManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Spawns a new PTY session in `cwd` and streams its output to `pty-output-{session_id}`.
    pub fn spawn_session(
        &self,
        app: AppHandle,
        session_id: String,
        cwd: String,
        shell_cmd: Option<String>,
    ) -> Result<(), String> {
        let cwd_path = Path::new(&cwd);
        if !cwd_path.exists() || !cwd_path.is_dir() {
            return Err(format!("Working directory does not exist: {cwd}"));
        }

        // Clean up any stale session with the same ID before spawning.
        {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|e| format!("Failed to lock PTY sessions: {e}"))?;
            if let Some(mut old) = guard.remove(&session_id) {
                let _ = old.child.kill();
            }
        }

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Failed to open PTY: {e}"))?;

        let mut cmd = build_shell_command(&cwd);
        let child = pair
            .slave
            .spawn_command(cmd.take())
            .map_err(|e| format!("Failed to spawn shell in {cwd}: {e}"))?;

        // Drop the slave handle in the parent process so EOF is detected when child exits.
        drop(pair.slave);

        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("Failed to clone PTY reader: {e}"))?;
        let mut writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("Failed to take PTY writer: {e}"))?;

        if let Some(initial_cmd) = shell_cmd.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let line = format!("{initial_cmd}\n");
            writer
                .write_all(line.as_bytes())
                .map_err(|e| format!("Failed to write initial command: {e}"))?;
            let _ = writer.flush();
        }

        let tracker = Arc::new(Mutex::new(StatusTracker::new()));

        let session = PtySession {
            master: pair.master,
            writer,
            child,
            tracker: Arc::clone(&tracker),
        };

        {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|e| format!("Failed to lock PTY sessions: {e}"))?;
            guard.insert(session_id.clone(), session);
        }

        spawn_idle_monitor(app.clone(), session_id.clone(), Arc::clone(&tracker));
        spawn_reader_thread(app, Arc::clone(&self.sessions), session_id, reader, tracker);
        Ok(())
    }

    /// Writes raw input bytes (keystrokes or commands) to an active PTY session.
    pub fn write(&self, session_id: &str, data: &str) -> Result<(), String> {
        let mut guard = self
            .sessions
            .lock()
            .map_err(|e| format!("Failed to lock PTY sessions: {e}"))?;
        let session = guard
            .get_mut(session_id)
            .ok_or_else(|| format!("Session not found: {session_id}"))?;

        session
            .writer
            .write_all(data.as_bytes())
            .map_err(|e| format!("Failed to write to PTY {session_id}: {e}"))?;
        session
            .writer
            .flush()
            .map_err(|e| format!("Failed to flush PTY {session_id}: {e}"))?;

        if let Ok(mut tracker) = session.tracker.lock() {
            tracker.last_output_at = Instant::now();
            if tracker.status == ParsedAgentStatus::WaitingInput {
                tracker.status = ParsedAgentStatus::Running;
                tracker.tail_buf.clear();
            }
        }
        Ok(())
    }

    /// Resizes the PTY dimensions to stay in sync with xterm.js FitAddon.
    pub fn resize(&self, session_id: &str, rows: u16, cols: u16) -> Result<(), String> {
        let guard = self
            .sessions
            .lock()
            .map_err(|e| format!("Failed to lock PTY sessions: {e}"))?;
        let session = guard
            .get(session_id)
            .ok_or_else(|| format!("Session not found: {session_id}"))?;

        session
            .master
            .resize(PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Failed to resize PTY {session_id}: {e}"))?;
        Ok(())
    }

    /// Terminates the child process and removes the session cleanly.
    pub fn kill(&self, session_id: &str) -> Result<(), String> {
        let mut guard = self
            .sessions
            .lock()
            .map_err(|e| format!("Failed to lock PTY sessions: {e}"))?;
        if let Some(mut session) = guard.remove(session_id) {
            if let Ok(tracker) = session.tracker.lock() {
                tracker.alive.store(false, Ordering::Relaxed);
            }
            let _ = session.child.kill();
            let _ = session.child.wait();
        }
        Ok(())
    }

    /// Terminates all active PTY sessions cleanly during application shutdown.
    pub fn kill_all(&self) {
        if let Ok(mut guard) = self.sessions.lock() {
            for (_, mut session) in guard.drain() {
                if let Ok(tracker) = session.tracker.lock() {
                    tracker.alive.store(false, Ordering::Relaxed);
                }
                let _ = session.child.kill();
                let _ = session.child.wait();
            }
        }
    }
}

/// Builds a login interactive shell command with full 256-color/truecolor support.
struct ShellCommandWrapper(CommandBuilder);

impl ShellCommandWrapper {
    fn take(&mut self) -> CommandBuilder {
        std::mem::replace(&mut self.0, CommandBuilder::new(""))
    }
}

fn build_shell_command(cwd: &str) -> ShellCommandWrapper {
    #[cfg(target_os = "windows")]
    let mut cmd = CommandBuilder::new("powershell.exe");

    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string());
        let mut builder = CommandBuilder::new(shell);
        builder.arg("-l");
        builder
    };

    cmd.cwd(cwd);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    ShellCommandWrapper(cmd)
}

/// Periodically checks whether an active PTY has been silent long enough to be considered `idle`.
fn spawn_idle_monitor(
    app: AppHandle,
    session_id: String,
    tracker: Arc<Mutex<StatusTracker>>,
) {
    let status_event = format!("pty-status-{session_id}");
    let alive = match tracker.lock() {
        Ok(t) => Arc::clone(&t.alive),
        Err(_) => return,
    };

    std::thread::spawn(move || {
        while alive.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_secs(1));
            if !alive.load(Ordering::Relaxed) {
                break;
            }
            if let Ok(mut guard) = tracker.lock() {
                if guard.status == ParsedAgentStatus::Running
                    && guard.last_output_at.elapsed() >= Duration::from_secs(4)
                {
                    guard.status = ParsedAgentStatus::Idle;
                    let _ = app.emit(&status_event, ParsedAgentStatus::Idle.as_str());
                }
            }
        }
    });
}

/// Streams PTY output in a dedicated blocking thread, emits UTF-8 safe chunks,
/// and parses ANSI-stripped output for `running` / `waiting_input` transitions.
fn spawn_reader_thread(
    app: AppHandle,
    sessions: Arc<Mutex<HashMap<String, PtySession>>>,
    session_id: String,
    mut reader: Box<dyn Read + Send>,
    tracker: Arc<Mutex<StatusTracker>>,
) {
    let output_event = format!("pty-output-{session_id}");
    let status_event = format!("pty-status-{session_id}");
    let quota_event = format!("pty-quota-{session_id}");
    let exit_event = format!("pty-exit-{session_id}");

    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        let mut pending: Vec<u8> = Vec::new();

        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    pending.extend_from_slice(&buf[..n]);
                    let text = drain_valid_utf8(&mut pending);
                    if !text.is_empty() {
                        let _ = app.emit(&output_event, &text);
                        if let Some((next_status, quota_hit)) =
                            update_status_from_output(&tracker, &text)
                        {
                            if let Some(status) = next_status {
                                let _ = app.emit(&status_event, status.as_str());
                            }
                            if let Some(q) = quota_hit {
                                let _ = app.emit(&quota_event, q);
                            }
                        }
                    }
                }
                Err(_) => break,
            }
        }

        if !pending.is_empty() {
            let remaining = String::from_utf8_lossy(&pending).into_owned();
            let _ = app.emit(&output_event, remaining);
        }

        if let Ok(guard) = tracker.lock() {
            guard.alive.store(false, Ordering::Relaxed);
        }

        if let Ok(mut guard) = sessions.lock() {
            if let Some(mut session) = guard.remove(&session_id) {
                let _ = session.child.wait();
            }
        }
        let _ = app.emit(&exit_event, ());
    });
}

fn update_status_from_output(
    tracker: &Arc<Mutex<StatusTracker>>,
    raw_chunk: &str,
) -> Option<(Option<ParsedAgentStatus>, Option<PtyQuotaEvent>)> {
    let stripped = strip_ansi(raw_chunk);
    if stripped.trim().is_empty() {
        return None;
    }

    let mut guard = tracker.lock().ok()?;
    guard.last_output_at = Instant::now();
    guard.tail_buf.push_str(&stripped);

    // Keep only the last 512 chars of stripped output for prompt matching.
    if guard.tail_buf.len() > 512 {
        let mut start = guard.tail_buf.len() - 512;
        while !guard.tail_buf.is_char_boundary(start) && start < guard.tail_buf.len() {
            start += 1;
        }
        guard.tail_buf.drain(..start);
    }

    let quota_hit = detect_quota_limit(&stripped);

    let next_status = if looks_like_waiting_for_input(&guard.tail_buf) {
        ParsedAgentStatus::WaitingInput
    } else {
        ParsedAgentStatus::Running
    };

    let emitted_status = if guard.status != next_status {
        guard.status = next_status;
        Some(next_status)
    } else {
        None
    };

    if emitted_status.is_some() || quota_hit.is_some() {
        Some((emitted_status, quota_hit))
    } else {
        None
    }
}

fn detect_quota_limit(stripped: &str) -> Option<PtyQuotaEvent> {
    let lower = stripped.to_lowercase();
    const QUOTA_PHRASES: &[&str] = &[
        "5-hour limit reached",
        "usage limit reached",
        "quota exceeded",
        "rate limit exceeded",
        "too many requests",
        "hit your limit",
    ];

    if !QUOTA_PHRASES.iter().any(|p| lower.contains(p)) {
        return None;
    }

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis() as u64;

    let resets_at_ms = parse_relative_reset_duration(&lower).map(|d| now_ms + d.as_millis() as u64);
    Some(PtyQuotaEvent {
        hit_limit: true,
        resets_at_ms,
    })
}

/// Parses relative durations like `"resets in 2h 14m"`, `"in 45m"`, or `"in 30s"`.
fn parse_relative_reset_duration(lower: &str) -> Option<Duration> {
    let marker = lower
        .find("resets in ")
        .map(|i| i + "resets in ".len())
        .or_else(|| lower.find("try again in ").map(|i| i + "try again in ".len()))?;

    let slice = &lower[marker..];
    let mut total_secs = 0u64;
    let mut num_buf = String::new();

    for ch in slice.chars().take(24) {
        if ch.is_ascii_digit() {
            num_buf.push(ch);
        } else if !num_buf.is_empty() {
            let val: u64 = num_buf.parse().unwrap_or(0);
            num_buf.clear();
            match ch {
                'h' => total_secs += val * 3600,
                'm' => total_secs += val * 60,
                's' => total_secs += val,
                _ => {}
            }
        } else if ch == '\n' {
            break;
        }
    }

    if total_secs > 0 {
        Some(Duration::from_secs(total_secs))
    } else {
        None
    }
}

/// Strips ANSI CSI, OSC, and 2-byte escape sequences from PTY output.
fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else if ch == '\r' {
            continue;
        } else if !ch.is_control() || ch == '\n' || ch == '\t' {
            out.push(ch);
        }
    }

    out
}

fn looks_like_waiting_for_input(tail: &str) -> bool {
    let recent: String = tail
        .lines()
        .rev()
        .filter(|l| !l.trim().is_empty())
        .take(2)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();

    if recent.is_empty() {
        return false;
    }

    const PATTERNS: &[&str] = &[
        "[y/n]",
        "(y/n)",
        "(yes/no)",
        "[yes/no]",
        "allow?",
        "allow once",
        "allow always",
        "approve?",
        "continue?",
        "proceed?",
        "confirm?",
        "overwrite?",
        "press enter",
        "press any key",
        "enter to continue",
        "do you want to",
        "would you like to",
        "waiting for input",
        "waiting for your",
    ];

    PATTERNS.iter().any(|p| recent.contains(p))
}

/// Extracts the longest valid UTF-8 prefix (plus any invalid bytes before the end)
/// while preserving up to 3 trailing incomplete multi-byte sequence bytes for the next read.
fn drain_valid_utf8(pending: &mut Vec<u8>) -> String {
    match std::str::from_utf8(pending) {
        Ok(valid) => {
            let out = valid.to_owned();
            pending.clear();
            out
        }
        Err(err) => {
            let valid_up_to = err.valid_up_to();
            if err.error_len().is_none() {
                // Incomplete UTF-8 sequence at the end of the buffer; keep it for the next chunk.
                let out = String::from_utf8_lossy(&pending[..valid_up_to]).into_owned();
                pending.drain(..valid_up_to);
                out
            } else {
                // Truly invalid byte sequence; emit lossily up to error + replacement char.
                let err_len = err.error_len().unwrap_or(1);
                let consume = valid_up_to + err_len;
                let out = String::from_utf8_lossy(&pending[..consume]).into_owned();
                pending.drain(..consume);
                let rest = drain_valid_utf8(pending);
                format!("{out}{rest}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drain_valid_utf8_preserves_split_multibyte_chars() {
        // "🚀" is 4 bytes: F0 9F 9A 80
        let mut pending = vec![b'h', b'i', 0xF0, 0x9F];
        let first = drain_valid_utf8(&mut pending);
        assert_eq!(first, "hi");
        assert_eq!(pending, vec![0xF0, 0x9F]);

        pending.extend_from_slice(&[0x9A, 0x80, b'!']);
        let second = drain_valid_utf8(&mut pending);
        assert_eq!(second, "🚀!");
        assert!(pending.is_empty());
    }

    #[test]
    fn strip_ansi_removes_csi_and_osc_sequences() {
        let raw = "\x1b[32mhello\x1b[0m \x1b]0;window title\x07world\r\n";
        assert_eq!(strip_ansi(raw), "hello world\n");
    }

    #[test]
    fn detects_waiting_for_input_prompts() {
        assert!(looks_like_waiting_for_input("Running tests...\nAllow tool execution? [y/N]"));
        assert!(looks_like_waiting_for_input("Press Enter to continue"));
        assert!(!looks_like_waiting_for_input("Compiling vex v0.1.0\nFinished dev target"));
    }

    #[test]
    fn detects_quota_limit_and_reset_duration() {
        let evt = detect_quota_limit("Error: 5-hour limit reached · resets in 2h 15m")
            .expect("should detect quota limit");
        assert!(evt.hit_limit);
        assert!(evt.resets_at_ms.is_some());

        let dur = parse_relative_reset_duration("resets in 2h 15m").unwrap();
        assert_eq!(dur, Duration::from_secs(2 * 3600 + 15 * 60));

        assert!(detect_quota_limit("Normal build output").is_none());
    }
}
