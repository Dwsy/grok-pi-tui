//! Program Resume Protocol (OSC 7577): tell the terminal which command brings this session back after the
//! terminal restarts.
//!
//! Grok Pager owns the terminal, so it sends the report itself; Pi's own reporter only runs in its interactive
//! mode, which grok-pi never enters. Reports are authenticated with a SHA-256 over the body plus a token the
//! terminal puts in the environment, so output that merely passes through the terminal (`cat`, logs, `ssh`)
//! cannot register commands.
//!
//! Spec: <https://www.superlogical.com/rex/docs/build/program-resume>

use base64::Engine as _;
use sha2::{Digest, Sha256};

/// Environment variable through which the terminal hands its token to the first process.
pub(crate) const PROGRAM_RESUME_TOKEN_ENV: &str = "OSC7577_TOKEN";

/// Limits every terminal accepts. A longer report may be ignored, which would leave an older command in place.
const MAX_SEQUENCE_BYTES: usize = 2048;
const MAX_ARGV_ELEMENTS: usize = 64;

/// The command a terminal runs to resume a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramResumeCommand {
    /// Program and arguments. The program is a bare command name looked up on `PATH`, or an absolute path.
    pub argv: Vec<String>,
    /// Absolute working directory to resume in.
    pub cwd: Option<String>,
}

/// Who sends a report. `time` is in seconds since the Unix epoch; terminals ignore reports far from their clock.
#[derive(Debug, Clone)]
pub struct ProgramResumeSender {
    pub token: String,
    pub pid: u32,
    pub time: u64,
}

/// Take the terminal's token out of the environment.
///
/// The token is single-use: a child that kept it could replace the parent's command or, if it runs with fewer
/// rights, register one that later runs with the user's full rights. Every caller here runs before any child
/// process is started.
pub fn take_token() -> Option<String> {
    let token = std::env::var(PROGRAM_RESUME_TOKEN_ENV).ok();
    // `remove_var` is unsound while another thread reads the environment. This runs during single-threaded
    // startup, before the runtime spawns workers and before any child process exists.
    unsafe { std::env::remove_var(PROGRAM_RESUME_TOKEN_ENV) };
    token.filter(|t| !t.is_empty())
}

/// Take the terminal's token once per process and keep it, so the many `NotificationService` instances
/// (AppView, tests, config reloads) all see the same one.
///
/// Must run before any child process starts: a child that inherited the token could replace this process's
/// command.
pub fn take_token_once() -> Option<String> {
    static TOKEN: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    TOKEN.get_or_init(take_token).clone()
}

impl ProgramResumeSender {
    /// Build a sender from the taken token.
    pub fn new(token: String) -> Self {
        Self {
            token,
            pid: std::process::id(),
            time: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or_default(),
        }
    }
}

/// Encode a report of `command`.
///
/// Returns `None` when the protocol cannot carry the command (control characters, a relative program or cwd,
/// or over the limits); the caller then sends [`format_clear`] so the terminal does not resume an older
/// command in its place.
pub fn format_resume(
    command: &ProgramResumeCommand,
    sender: &ProgramResumeSender,
) -> Option<String> {
    if !is_reportable(command) {
        return None;
    }
    let encoded: Vec<String> = command.argv.iter().map(|arg| encode_text(arg)).collect();
    let mut pairs = vec![format!("argv={}", encoded.join(","))];
    if let Some(cwd) = &command.cwd {
        pairs.push(format!("cwd={}", encode_text(cwd)));
    }
    let sequence = format_report(&pairs, sender);
    (sequence.len() <= MAX_SEQUENCE_BYTES).then_some(sequence)
}

/// Encode a report that removes the sender's command, for example when the user quits.
pub fn format_clear(sender: &ProgramResumeSender) -> String {
    format_report(&["clear=1".to_owned()], sender)
}

fn format_report(pairs: &[String], sender: &ProgramResumeSender) -> String {
    let mut body = format!("pid={}:time={}", sender.pid, sender.time);
    for pair in pairs {
        body.push(':');
        body.push_str(pair);
    }
    // Plain SHA-256 with the token last, not an HMAC: the spec chose it so shell scripts can report with
    // `sha256sum`.
    let mac = Sha256::digest(format!("{}:{}", body, sender.token).as_bytes());
    format!("\x1b]7577;{}:mac={:x}\x1b\\", body, mac)
}

fn is_reportable(command: &ProgramResumeCommand) -> bool {
    let Some(program) = command.argv.first() else {
        return false;
    };
    if command.argv.len() > MAX_ARGV_ELEMENTS {
        return false;
    }
    let is_bare_name = !program.is_empty()
        && !program.starts_with('-')
        && !program.contains('/')
        && !program.contains('\\');
    let program_ok = is_bare_name || std::path::Path::new(program).is_absolute();
    if !program_ok {
        return false;
    }
    if let Some(cwd) = &command.cwd
        && !(std::path::Path::new(cwd).is_absolute() && is_reportable_text(cwd))
    {
        return false;
    }
    command.argv.iter().all(|arg| is_reportable_text(arg))
}

fn is_reportable_text(text: &str) -> bool {
    !text
        .chars()
        .any(|c| c.is_control() || ('\u{7f}'..='\u{9f}').contains(&c))
}

fn encode_text(text: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sender() -> ProgramResumeSender {
        ProgramResumeSender {
            token: "tok".to_owned(),
            pid: 42,
            time: 1_700_000_000,
        }
    }

    fn command(argv: &[&str]) -> ProgramResumeCommand {
        ProgramResumeCommand {
            argv: argv.iter().map(|a| (*a).to_owned()).collect(),
            cwd: None,
        }
    }

    /// The expected MAC for the body the format above produces; computed by hand so a formatting change that
    /// forgets to update the auth breaks this test.
    fn expected_mac(body: &str) -> String {
        format!("{:x}", Sha256::digest(format!("{}:tok", body).as_bytes()))
    }

    #[test]
    fn encodes_argv_and_cwd_with_a_token_mac() {
        let cmd = ProgramResumeCommand {
            argv: vec![
                "grok-pi".to_owned(),
                "--session".to_owned(),
                "abc".to_owned(),
            ],
            cwd: Some("/repo".to_owned()),
        };
        let escape = format_resume(&cmd, &sender()).expect("reportable");
        assert!(
            escape.starts_with("\x1b]7577;pid=42:time=1700000000:argv="),
            "{escape}"
        );
        assert!(escape.ends_with("\x1b\\"), "{escape}");

        // "grok-pi" is base64 `Z3Jvay1waQ==`, "/repo" is `L3JlcG8=`.
        let body = "pid=42:time=1700000000:argv=Z3Jvay1waQ==,--session,abc:cwd=L3JlcG8=";
        assert!(escape.contains(body), "{escape}");
        assert!(
            escape.contains(&format!(":mac={}", expected_mac(body))),
            "{escape}"
        );
    }

    #[test]
    fn rejects_a_relative_program_so_the_caller_clears_instead() {
        let cmd = command(&["./grok-pi"]);
        assert_eq!(format_resume(&cmd, &sender()), None);
    }

    #[test]
    fn rejects_a_relative_cwd() {
        let cmd = ProgramResumeCommand {
            argv: vec!["grok-pi".to_owned()],
            cwd: Some("repo".to_owned()),
        };
        assert_eq!(format_resume(&cmd, &sender()), None);
    }

    #[test]
    fn rejects_control_characters_in_an_argument() {
        let cmd = command(&["grok-pi", "bad\narg"]);
        assert_eq!(format_resume(&cmd, &sender()), None);
    }

    #[test]
    fn rejects_more_arguments_than_the_protocol_carries() {
        let argv: Vec<String> = std::iter::once("grok-pi".to_owned())
            .chain((0..MAX_ARGV_ELEMENTS).map(|i| format!("a{i}")))
            .collect();
        let cmd = ProgramResumeCommand { argv, cwd: None };
        assert_eq!(format_resume(&cmd, &sender()), None);
    }

    #[test]
    fn clear_is_a_report_without_a_command() {
        let escape = format_clear(&sender());
        let body = "pid=42:time=1700000000:clear=1";
        assert_eq!(
            escape,
            format!("\x1b]7577;{body}:mac={}\x1b\\", expected_mac(body))
        );
    }

    #[test]
    fn token_is_taken_out_of_the_environment() {
        unsafe { std::env::set_var(PROGRAM_RESUME_TOKEN_ENV, "abc") };
        assert_eq!(take_token(), Some("abc".to_owned()));
        assert_eq!(std::env::var(PROGRAM_RESUME_TOKEN_ENV).ok(), None);
    }
}
