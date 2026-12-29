#![allow(clippy::unwrap_used)]

use super::*;
use crate::state::turn::TurnState;

const DEADLINE: Duration = Duration::from_secs(10);

fn wait_until(shell: &mut PtyShell, what: &str, mut ready: impl FnMut(&PtyShell) -> bool) {
    let deadline = Instant::now() + DEADLINE;
    while !ready(shell) {
        assert!(
            Instant::now() < deadline,
            "{what} did not happen; screen:\n{}",
            shell.live_snapshot(0).join("\n")
        );
        shell.poll_output_nonblocking();
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_raw_mode_program_gets_its_reply_and_owns_its_status() {
    let temp = tempfile::tempdir().unwrap();
    let agent = temp.path().join("agent.sh");
    std::fs::write(
        &agent,
        "stty raw -echo\nprintf '\\033]7501;?\\007'\n\
         IFS= read -r -d $'\\a' -t 5 reply\n\
         case $reply in *'?:states=idle,working'*) printf 'REPLY-OK' ;; esac\n\
         printf '\\033]7501;state=blocked:kind=question\\007'\nread -r -n 1 _\n\
         printf '\\033]7501;state=working\\007'\nread -r -n 1 _\nstty sane\n",
    )
    .unwrap();
    let mut shell = PtyShell::new(temp.path(), false).unwrap();
    shell.send_command(&format!("bash '{}'", agent.display())).unwrap();

    wait_until(&mut shell, "the blocked report", |shell| {
        shell.live_program_status().map(ProgramStatus::state) == Some(TurnState::AwaitingApproval)
    });
    assert!(shell.live_snapshot(0).join("\n").contains("REPLY-OK"));
    shell.send_text("x").unwrap();
    wait_until(&mut shell, "the working report", |shell| {
        shell.live_program_status().map(ProgramStatus::state) == Some(TurnState::Busy)
    });
    // The program exits without clearing its status, as a killed agent would.
    shell.send_text("x").unwrap();
    wait_until(&mut shell, "the exit", |shell| !shell.command_running);
    assert_eq!(shell.live_program_status(), None);
}

/// A reply to printed text would be typed in front of the next command.
#[test]
fn printing_a_status_query_never_types_into_the_shell() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("log"), b"\x1b]7501;?\x07\x1b]7501;state=working\x07\n")
        .unwrap();
    let mut shell = PtyShell::new(temp.path(), false).unwrap();
    for command in ["cat log", "printf '\\033]7501;?\\007'", "cat log log log"] {
        shell.send_command(command).unwrap();
        wait_until(&mut shell, command, |shell| !shell.command_running);
        assert_eq!(shell.live_program_status(), None, "{command}");
        // Leave a late reply time to show up before the next command is typed.
        thread::sleep(Duration::from_millis(100));
        shell.send_command("echo intact").unwrap();
        wait_until(&mut shell, "the next command", |shell| !shell.command_running);
        assert_eq!(shell.last_exit_code, Some(0));
        let screen = shell.live_snapshot(0).join("\n");
        assert!(!screen.contains("states=idle"), "{command} typed a reply:\n{screen}");
    }
}
