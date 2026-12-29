//! Turn status a terminal program declares about itself through `OSC 7501`.
//!
//! Coding agents (Claude Code, Antigravity, `OpenCode`, ...) ask the terminal
//! whether it understands the sequence with `OSC 7501 ; ?`. After a reply they
//! report `state=working|blocked|idle|done|error|clear`, which beats guessing
//! the turn from the rendered screen. Semantics follow herdr's implementation
//! (<https://github.com/herdrdev/herdr>, Apache-2.0).
//!
//! The reply is written to the PTY as if it had been typed, and any printed
//! file may contain the query. Winx therefore answers only a program that holds
//! the terminal in raw mode, never the shell: otherwise `cat` of a captured log
//! would type garbage in front of the next command. A report likewise counts
//! only while the program that sent it keeps the foreground, so an agent that
//! dies while working cannot leave a stale state behind.

use std::time::{Duration, Instant};

use portable_pty::MasterPty;

use crate::state::live_terminal::LiveTerminal;
use crate::state::turn::{TurnExplanation, TurnState};

/// OSC command number of the program status protocol.
pub(crate) const OSC_CODE: &[u8] = b"7501";

const REPLY_PREFIX: &[u8] =
    b"\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth";
const MAX_PAYLOAD_BYTES: usize = 4096;
/// Programs stop waiting for the reply after a few seconds; a later one would
/// reach whatever reads the terminal next.
const QUERY_LIFETIME: Duration = Duration::from_secs(1);
/// Replies per submitted command. Keeps their total far below the kernel's PTY
/// input buffer, so the reader thread can never block on a program that floods
/// queries without reading its input.
const MAX_REPLIES: u8 = 16;

/// The latest root status reported by the foreground program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProgramStatus {
    state: TurnState,
    reported: &'static str,
    kind: Option<&'static str>,
}

impl ProgramStatus {
    pub(crate) fn state(self) -> TurnState {
        self.state
    }

    pub(crate) fn explain(self) -> TurnExplanation {
        let kind = self.kind.map(|kind| format!(" ({kind})")).unwrap_or_default();
        TurnExplanation {
            state: self.state,
            recognizer: "program".to_string(),
            source: "program".to_string(),
            matched_rule: None,
            priority: None,
            reason: Some(format!("the program reported {}{kind} through OSC 7501", self.reported)),
        }
    }
}

/// `None` ignores the payload; `Some(None)` clears the status. Reports about a
/// child task (`id=`) say nothing about the program's own turn.
fn parse_report(payload: &[u8]) -> Option<Option<ProgramStatus>> {
    if payload.len() > MAX_PAYLOAD_BYTES {
        return None;
    }
    let mut state = None;
    let mut kind = None;
    for pair in std::str::from_utf8(payload).ok()?.split(':') {
        let Some((key, value)) = pair.split_once('=') else { continue };
        match (key.trim(), value.trim()) {
            ("id", value) if !value.is_empty() => return None,
            ("state", value) => state = Some(value),
            ("kind", value) => {
                kind = ["permission", "question", "auth"].into_iter().find(|kind| *kind == value);
            }
            _ => {}
        }
    }
    let (state, reported) = match state? {
        "working" => (TurnState::Busy, "working"),
        "blocked" => (TurnState::AwaitingApproval, "blocked"),
        "idle" => (TurnState::AwaitingInput, "idle"),
        "done" => (TurnState::AwaitingInput, "done"),
        "error" => (TurnState::AwaitingInput, "error"),
        "clear" => return Some(None),
        _ => return None,
    };
    let kind = kind.filter(|_| state == TurnState::AwaitingApproval);
    Some(Some(ProgramStatus { state, reported, kind }))
}

#[derive(Clone, Copy, Debug)]
struct Query {
    bell_terminated: bool,
    /// Foreground process group when the query was read.
    program: Option<i32>,
    received_at: Instant,
}

/// Protocol state fed by the terminal parser, reset with every new command.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProgramStatusTracker {
    query: Option<Query>,
    report: Option<Option<ProgramStatus>>,
    status: Option<(ProgramStatus, i32)>,
    replies: u8,
}

impl ProgramStatusTracker {
    pub(crate) fn receive(&mut self, payload: &[u8], bell_terminated: bool) {
        if payload == b"?" {
            self.query =
                Some(Query { bell_terminated, program: None, received_at: Instant::now() });
        } else if let Some(report) = parse_report(payload) {
            self.report = Some(report);
        }
    }

    /// Attribute what the last chunk brought to the foreground program and
    /// answer its query.
    fn sync(&mut self, terminal: &dyn StatusTerminal) {
        if self.report.is_none() && self.query.is_none() {
            return;
        }
        let foreground = terminal.foreground_program();
        if let Some(report) = self.report.take() {
            self.status = report.zip(foreground);
        }
        let Some(mut query) = self.query.take() else { return };
        query.program = query.program.or(foreground);
        if query.program.is_none()
            || query.program != foreground
            || query.received_at.elapsed() >= QUERY_LIFETIME
            || self.replies >= MAX_REPLIES
        {
            return;
        }
        if !terminal.is_raw() {
            // The program may still be switching modes; look again at its next output.
            self.query = Some(query);
            return;
        }
        self.replies += 1;
        let terminator: &[u8] = if query.bell_terminated { b"\x07" } else { b"\x1b\\" };
        terminal.reply(&[REPLY_PREFIX, terminator].concat());
    }

    fn current(&self, terminal: &dyn StatusTerminal) -> Option<ProgramStatus> {
        let (status, program) = self.status?;
        (terminal.foreground_program() == Some(program)).then_some(status)
    }
}

/// What the protocol needs from the terminal device.
trait StatusTerminal {
    /// Foreground process group, or `None` when it is the shell itself.
    fn foreground_program(&self) -> Option<i32>;
    fn is_raw(&self) -> bool;
    fn reply(&self, bytes: &[u8]);
}

/// Handle on a PTY master that can tell which program owns the terminal.
/// Unavailable on Windows, where turns are still read from the screen.
pub(crate) struct ProgramTerminal(Box<dyn StatusTerminal + Send + Sync>);

impl ProgramTerminal {
    #[cfg(unix)]
    pub(crate) fn open(master: &dyn MasterPty, shell_pid: Option<u32>) -> Option<Self> {
        let shell = i32::try_from(shell_pid?).ok()?;
        let tty = crate::os::unix::duplicate_descriptor(master.as_raw_fd()?).ok()?;
        Some(Self(Box::new(unix::MasterTerminal { tty, shell })))
    }

    #[cfg(not(unix))]
    pub(crate) fn open(_master: &dyn MasterPty, _shell_pid: Option<u32>) -> Option<Self> {
        None
    }

    pub(crate) fn sync(&self, live: &mut LiveTerminal) {
        live.program_status_mut().sync(self.0.as_ref());
    }

    pub(crate) fn current(&self, live: &LiveTerminal) -> Option<ProgramStatus> {
        live.program_status().current(self.0.as_ref())
    }
}

#[cfg(unix)]
mod unix {
    use std::fs::File;
    use std::io::Write as _;

    pub(super) struct MasterTerminal {
        pub(super) tty: File,
        /// The shell leads its own session, so its PID is its process group.
        pub(super) shell: i32,
    }

    impl super::StatusTerminal for MasterTerminal {
        fn foreground_program(&self) -> Option<i32> {
            crate::os::unix::foreground_process_group(&self.tty)
                .filter(|group| *group != self.shell)
        }

        fn is_raw(&self) -> bool {
            crate::os::unix::is_raw_terminal(&self.tty)
        }

        fn reply(&self, bytes: &[u8]) {
            if let Err(error) = (&self.tty).write_all(bytes) {
                tracing::debug!("program status reply failed: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        foreground: Mutex<Option<i32>>,
        raw: Mutex<bool>,
        replies: Mutex<Vec<Vec<u8>>>,
    }

    impl Fake {
        fn new(foreground: Option<i32>, raw: bool) -> Self {
            Self {
                foreground: Mutex::new(foreground),
                raw: Mutex::new(raw),
                replies: Mutex::default(),
            }
        }
        fn foreground(&self, program: Option<i32>) {
            *self.foreground.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = program;
        }
        fn replies(&self) -> Vec<Vec<u8>> {
            self.replies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
        }
    }

    impl StatusTerminal for Fake {
        fn foreground_program(&self) -> Option<i32> {
            *self.foreground.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        }
        fn is_raw(&self) -> bool {
            *self.raw.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        }
        fn reply(&self, bytes: &[u8]) {
            self.replies
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(bytes.to_vec());
        }
    }

    fn feed(live: &mut LiveTerminal, terminal: &Fake, bytes: &[u8]) -> Option<ProgramStatus> {
        live.feed(bytes);
        live.program_status_mut().sync(terminal);
        live.program_status().current(terminal)
    }

    #[test]
    fn reports_from_real_agents_map_to_turn_states() {
        let terminal = Fake::new(Some(7), true);
        let mut live = LiveTerminal::new(10, 40);
        let blocked = feed(
            &mut live,
            &terminal,
            b"\x1b]7501;state=blocked:app=claude-code:kind=permission:msg=dHJ1c3Q=\x1b\\",
        );
        let blocked = blocked.map(ProgramStatus::explain);
        assert_eq!(blocked.as_ref().map(|turn| turn.state), Some(TurnState::AwaitingApproval));
        assert!(blocked.and_then(|turn| turn.reason).is_some_and(|why| why.contains("permission")));
        for (report, state) in [
            (&b"\x1b]7501;state=working:app=antigravity\x07"[..], TurnState::Busy),
            (b"\x1b]7501;state=idle:app=opencode\x07", TurnState::AwaitingInput),
            (b"\x1b]7501;state=done:id=\x07", TurnState::AwaitingInput),
        ] {
            assert_eq!(feed(&mut live, &terminal, report).map(ProgramStatus::state), Some(state));
        }
        // Child tasks, unknown states and malformed text leave the root status alone.
        for ignored in [
            &b"\x1b]7501;state=working:id=child\x07"[..],
            b"\x1b]7501;state=bogus\x07",
            b"\x1b]7501;state\x07",
            b"\x1b]7501;state=\xff\x07",
        ] {
            assert_eq!(
                feed(&mut live, &terminal, ignored).map(ProgramStatus::state),
                Some(TurnState::AwaitingInput)
            );
        }
        assert_eq!(feed(&mut live, &terminal, b"\x1b]7501;state=clear\x07"), None);
    }

    #[test]
    fn a_status_ends_with_the_program_or_the_command() {
        let terminal = Fake::new(Some(7), true);
        let mut live = LiveTerminal::new(10, 40);
        assert!(feed(&mut live, &terminal, b"\x1b]7501;state=working\x07").is_some());
        // Killed while working: the shell or another program has the terminal.
        for next in [None, Some(8)] {
            terminal.foreground(next);
            assert_eq!(live.program_status().current(&terminal), None);
        }
        terminal.foreground(Some(7));
        live.clear_osc();
        assert_eq!(live.program_status().current(&terminal), None);
        // Text printed by a finished program is not a status of the shell.
        terminal.foreground(None);
        assert_eq!(feed(&mut live, &terminal, b"\x1b]7501;state=working\x07"), None);
        terminal.foreground(Some(7));
        assert_eq!(live.program_status().current(&terminal), None);
    }

    #[test]
    fn only_a_raw_mode_foreground_program_gets_a_reply() {
        let mut live = LiveTerminal::new(10, 40);
        let shell = Fake::new(None, true);
        feed(&mut live, &shell, b"\x1b]7501;?\x07");
        shell.foreground(Some(7));
        feed(&mut live, &shell, b"later output");
        assert!(shell.replies().is_empty(), "the shell's query must not reach a later program");

        let terminal = Fake::new(Some(7), false);
        feed(&mut live, &terminal, b"\x1b]75");
        feed(&mut live, &terminal, b"01;?\x1b\\");
        assert!(terminal.replies().is_empty(), "cooked mode would echo the reply");
        *terminal.raw.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        feed(&mut live, &terminal, b"ready");
        feed(&mut live, &terminal, b"more");
        let replies = terminal.replies();
        assert_eq!(replies.len(), 1);
        assert!(replies[0].starts_with(REPLY_PREFIX) && replies[0].ends_with(b"\x1b\\"));
    }

    #[test]
    fn a_query_flood_gets_a_bounded_number_of_replies() {
        let terminal = Fake::new(Some(7), true);
        let mut live = LiveTerminal::new(10, 40);
        for _ in 0..100 {
            feed(&mut live, &terminal, b"\x1b]7501;?\x07");
        }
        assert_eq!(terminal.replies().len(), usize::from(MAX_REPLIES));
        live.clear_osc();
        feed(&mut live, &terminal, b"\x1b]7501;?\x07");
        assert_eq!(terminal.replies().len(), usize::from(MAX_REPLIES) + 1);
    }
}
