use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentRuntimeStatus {
    Starting,
    Running,
    WaitingInput,
    Idle,
    Exited,
    Error,
}

impl AgentRuntimeStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Running => "running",
            Self::WaitingInput => "needs input",
            Self::Idle => "idle",
            Self::Exited => "exited",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaHitInfo {
    pub hit_limit: bool,
    pub resets_at_ms: Option<u64>,
}

struct StatusTracker {
    status: AgentRuntimeStatus,
    last_output_at: Instant,
    tail_buf: String,
    quota_hit: Option<QuotaHitInfo>,
    alive: Arc<AtomicBool>,
    dirty: Arc<AtomicBool>,
}

impl StatusTracker {
    fn new() -> Self {
        Self {
            status: AgentRuntimeStatus::Running,
            last_output_at: Instant::now(),
            tail_buf: String::new(),
            quota_hit: None,
            alive: Arc::new(AtomicBool::new(true)),
            dirty: Arc::new(AtomicBool::new(true)),
        }
    }
}

/// Represents an active PTY session bound to a repository working directory and VT100 screen buffer.
struct PtySession {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    parser: Arc<Mutex<vt100::Parser>>,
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

    /// Spawns a new PTY session in `cwd` with a `vt100::Parser` (5000 lines of scrollback).
    pub fn spawn_session(
        &self,
        session_id: String,
        cwd: &str,
        shell_cmd: Option<&str>,
        rows: u16,
        cols: u16,
    ) -> Result<(), String> {
        let cwd_path = Path::new(cwd);
        if !cwd_path.exists() || !cwd_path.is_dir() {
            return Err(format!("Working directory does not exist: {cwd}"));
        }

        let rows = rows.max(1);
        let cols = cols.max(1);

        {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|e| format!("Failed to lock PTY sessions: {e}"))?;
            if let Some(mut old) = guard.remove(&session_id) {
                if let Ok(t) = old.tracker.lock() {
                    t.alive.store(false, Ordering::Relaxed);
                }
                let _ = old.child.kill();
            }
        }

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Failed to open PTY: {e}"))?;

        let mut cmd = build_shell_command(cwd);
        let child = pair
            .slave
            .spawn_command(cmd.take())
            .map_err(|e| format!("Failed to spawn shell in {cwd}: {e}"))?;

        drop(pair.slave);

        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("Failed to clone PTY reader: {e}"))?;
        let mut writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("Failed to take PTY writer: {e}"))?;

        if let Some(initial_cmd) = shell_cmd.map(str::trim).filter(|s| !s.is_empty()) {
            let line = format!("{initial_cmd}\n");
            writer
                .write_all(line.as_bytes())
                .map_err(|e| format!("Failed to write initial command: {e}"))?;
            let _ = writer.flush();
        }

        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 5000)));
        let tracker = Arc::new(Mutex::new(StatusTracker::new()));

        let session = PtySession {
            master: pair.master,
            writer,
            child,
            parser: Arc::clone(&parser),
            tracker: Arc::clone(&tracker),
        };

        {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|e| format!("Failed to lock PTY sessions: {e}"))?;
            guard.insert(session_id.clone(), session);
        }

        spawn_idle_monitor(Arc::clone(&tracker));
        spawn_reader_thread(
            Arc::clone(&self.sessions),
            session_id,
            reader,
            parser,
            tracker,
        );
        Ok(())
    }

    /// Writes raw input bytes (keystrokes or commands) to an active PTY session.
    pub fn write(&self, session_id: &str, data: &[u8]) -> Result<(), String> {
        let mut guard = self
            .sessions
            .lock()
            .map_err(|e| format!("Failed to lock PTY sessions: {e}"))?;
        let session = guard
            .get_mut(session_id)
            .ok_or_else(|| format!("Session not found: {session_id}"))?;

        session
            .writer
            .write_all(data)
            .map_err(|e| format!("Failed to write to PTY {session_id}: {e}"))?;
        session
            .writer
            .flush()
            .map_err(|e| format!("Failed to flush PTY {session_id}: {e}"))?;

        if let Ok(mut tracker) = session.tracker.lock() {
            tracker.last_output_at = Instant::now();
            if tracker.status == AgentRuntimeStatus::WaitingInput
                || tracker.status == AgentRuntimeStatus::Idle
            {
                tracker.status = AgentRuntimeStatus::Running;
                tracker.tail_buf.clear();
            }
        }
        Ok(())
    }

    /// Resizes both the PTY and the `vt100::Parser` screen.
    pub fn resize(&self, session_id: &str, rows: u16, cols: u16) -> Result<(), String> {
        let rows = rows.max(1);
        let cols = cols.max(1);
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
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Failed to resize PTY {session_id}: {e}"))?;

        if let Ok(mut parser) = session.parser.lock() {
            parser.set_size(rows, cols);
        }
        if let Ok(t) = session.tracker.lock() {
            t.dirty.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    /// Returns the current runtime status for a session (`Exited` if removed).
    pub fn status(&self, session_id: &str) -> AgentRuntimeStatus {
        let Ok(guard) = self.sessions.lock() else {
            return AgentRuntimeStatus::Error;
        };
        let Some(session) = guard.get(session_id) else {
            return AgentRuntimeStatus::Exited;
        };
        session
            .tracker
            .lock()
            .map(|t| t.status)
            .unwrap_or(AgentRuntimeStatus::Error)
    }

    /// Consumes any pending quota-limit event detected in the PTY output.
    pub fn take_quota_hit(&self, session_id: &str) -> Option<QuotaHitInfo> {
        let guard = self.sessions.lock().ok()?;
        let session = guard.get(session_id)?;
        let mut tracker = session.tracker.lock().ok()?;
        tracker.quota_hit.take()
    }

    pub fn is_dirty(&self, session_id: &str) -> bool {
        let Ok(guard) = self.sessions.lock() else {
            return false;
        };
        guard
            .get(session_id)
            .and_then(|s| s.tracker.lock().ok().map(|t| t.dirty.load(Ordering::Relaxed)))
            .unwrap_or(false)
    }

    pub fn clear_dirty(&self, session_id: &str) {
        if let Ok(guard) = self.sessions.lock() {
            if let Some(session) = guard.get(session_id) {
                if let Ok(t) = session.tracker.lock() {
                    t.dirty.store(false, Ordering::Relaxed);
                }
            }
        }
    }

    /// Executes a read-only closure against the session's `vt100::Screen`.
    pub fn with_screen<R>(
        &self,
        session_id: &str,
        f: impl FnOnce(&vt100::Screen) -> R,
    ) -> Option<R> {
        let parser_arc = {
            let guard = self.sessions.lock().ok()?;
            Arc::clone(&guard.get(session_id)?.parser)
        };
        let parser = parser_arc.lock().ok()?;
        Some(f(parser.screen()))
    }

    /// Adjusts the scrollback viewport offset (`0` = live bottom).
    pub fn set_scrollback(&self, session_id: &str, offset: usize) {
        let parser_arc = {
            let Ok(guard) = self.sessions.lock() else {
                return;
            };
            let Some(session) = guard.get(session_id) else {
                return;
            };
            Arc::clone(&session.parser)
        };
        if let Ok(mut parser) = parser_arc.lock() {
            parser.set_scrollback(offset);
        };
    }

    /// Returns the clean visible screen text for copy/export.
    pub fn scrollback_text(&self, session_id: &str) -> String {
        self.with_screen(session_id, |screen| screen.contents())
            .unwrap_or_default()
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

fn spawn_idle_monitor(tracker: Arc<Mutex<StatusTracker>>) {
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
                if guard.status == AgentRuntimeStatus::Running
                    && guard.last_output_at.elapsed() >= Duration::from_secs(4)
                {
                    guard.status = AgentRuntimeStatus::Idle;
                }
            }
        }
    });
}

fn spawn_reader_thread(
    sessions: Arc<Mutex<HashMap<String, PtySession>>>,
    session_id: String,
    mut reader: Box<dyn Read + Send>,
    parser: Arc<Mutex<vt100::Parser>>,
    tracker: Arc<Mutex<StatusTracker>>,
) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        let mut pending: Vec<u8> = Vec::new();

        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Ok(mut p) = parser.lock() {
                        p.process(&buf[..n]);
                    }
                    pending.extend_from_slice(&buf[..n]);
                    let text = drain_valid_utf8(&mut pending);
                    if !text.is_empty() {
                        update_status_from_output(&tracker, &text);
                    } else if let Ok(t) = tracker.lock() {
                        t.dirty.store(true, Ordering::Relaxed);
                    }
                }
                Err(_) => break,
            }
        }

        if !pending.is_empty() {
            let remaining = String::from_utf8_lossy(&pending).into_owned();
            update_status_from_output(&tracker, &remaining);
        }

        if let Ok(mut guard) = tracker.lock() {
            guard.alive.store(false, Ordering::Relaxed);
            guard.status = AgentRuntimeStatus::Exited;
            guard.dirty.store(true, Ordering::Relaxed);
        }

        if let Ok(mut guard) = sessions.lock() {
            if let Some(mut session) = guard.remove(&session_id) {
                let _ = session.child.wait();
            }
        }
    });
}

fn update_status_from_output(tracker: &Arc<Mutex<StatusTracker>>, raw_chunk: &str) {
    let stripped = strip_ansi(raw_chunk);
    let Ok(mut guard) = tracker.lock() else {
        return;
    };
    guard.dirty.store(true, Ordering::Relaxed);

    if stripped.trim().is_empty() {
        return;
    }

    guard.last_output_at = Instant::now();
    guard.tail_buf.push_str(&stripped);

    if guard.tail_buf.len() > 512 {
        let mut start = guard.tail_buf.len() - 512;
        while !guard.tail_buf.is_char_boundary(start) && start < guard.tail_buf.len() {
            start += 1;
        }
        guard.tail_buf.drain(..start);
    }

    if let Some(quota_hit) = detect_quota_limit(&stripped) {
        guard.quota_hit = Some(quota_hit);
    }

    guard.status = if looks_like_waiting_for_input(&guard.tail_buf) {
        AgentRuntimeStatus::WaitingInput
    } else {
        AgentRuntimeStatus::Running
    };
}

pub fn strip_ansi(input: &str) -> String {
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

pub fn looks_like_waiting_for_input(tail: &str) -> bool {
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

pub fn detect_quota_limit(stripped: &str) -> Option<QuotaHitInfo> {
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
    Some(QuotaHitInfo {
        hit_limit: true,
        resets_at_ms,
    })
}

pub fn parse_relative_reset_duration(lower: &str) -> Option<Duration> {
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

pub fn drain_valid_utf8(pending: &mut Vec<u8>) -> String {
    match std::str::from_utf8(pending) {
        Ok(valid) => {
            let out = valid.to_owned();
            pending.clear();
            out
        }
        Err(err) => {
            let valid_up_to = err.valid_up_to();
            if err.error_len().is_none() {
                let out = String::from_utf8_lossy(&pending[..valid_up_to]).into_owned();
                pending.drain(..valid_up_to);
                out
            } else {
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
        assert!(looks_like_waiting_for_input(
            "Running tests...\nAllow tool execution? [y/N]"
        ));
        assert!(looks_like_waiting_for_input("Press Enter to continue"));
        assert!(!looks_like_waiting_for_input(
            "Compiling vex v2.0.0\nFinished dev target"
        ));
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

    #[test]
    fn vt100_parser_updates_screen_contents() {
        let mut parser = vt100::Parser::new(24, 80, 100);
        parser.process(b"\x1b[32mhello vex\x1b[0m\r\nline 2");
        let contents = parser.screen().contents();
        assert!(contents.contains("hello vex"));
        assert!(contents.contains("line 2"));
    }
}
