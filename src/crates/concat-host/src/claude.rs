// SPDX-License-Identifier: AGPL-3.0-or-later

//! Claude Code, asked to look a finished narration over.
//!
//! It is the user's own: they install it and sign in to it themselves, and
//! what is asked counts against their plan. This starts it for one question
//! and hands it three tools of ours ([`Order::args`]); it can neither read a
//! file, run a command nor open a page by itself. Nothing here reads, keeps or
//! passes on what it is signed in with.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// Where it is had from, and nowhere else.
pub const PAGE: &str = "https://code.claude.com/docs/en/setup";
/// Which models may be asked, as it calls them; the first until one is picked.
pub const MODELS: [&str; 3] = ["sonnet", "opus", "haiku"];
/// What our tools are called for it.
const SERVER: &str = "hbhstudio";
const TOOLS: [&str; 3] = ["review_read", "review_sheet", "review_write"];
/// What of the environment would have it ask at someone's cost, by a key and
/// not by the plan, or ask someone else.
const PAID: [&str; 6] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
];

/// Why it came to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// It is not on this machine.
    Missing,
    /// Nobody is signed in to it.
    SignedOut,
    /// The plan has no more to give for now.
    Spent,
    /// It does not reach its servers.
    Offline,
    /// It took too long.
    Late,
    /// The user would not wait.
    Stopped,
    /// Something else, in its own words.
    Other(String),
}

/// What it took.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    /// How long, in seconds.
    pub seconds: u64,
    /// How many tokens went there and came back, those it had before counted.
    pub read: u64,
    /// See `read`.
    pub written: u64,
    /// How many times it answered.
    pub turns: u64,
}

/// How long it may take for so many passages.
pub fn patience(passages: usize) -> Duration {
    Duration::from_secs(if passages >= 80 { 900 } else { 600 })
}

/// Its program on this machine.
pub fn find() -> Option<PathBuf> {
    // The trials have one of their own.
    if let Some(own) = std::env::var_os("CONCAT_CLAUDE_TEST_PROGRAM") {
        return Some(PathBuf::from(own)).filter(|path| path.is_file());
    }
    let names: &[&str] = if cfg!(windows) {
        &["claude.exe", "claude.cmd"]
    } else {
        &["claude"]
    };
    let mut folders: Vec<PathBuf> = Vec::new();
    // Where its installers put it: a window opened before it was installed
    // does not have that on its path.
    if let Some(home) = std::env::home_dir() {
        folders.push(home.join(".local").join("bin"));
    }
    if let Some(roaming) = std::env::var_os("APPDATA").filter(|_| cfg!(windows)) {
        folders.push(PathBuf::from(roaming).join("npm"));
    }
    if let Some(paths) = std::env::var_os("PATH") {
        folders.extend(std::env::split_paths(&paths));
    }
    folders
        .iter()
        .flat_map(|folder| names.iter().map(move |name| folder.join(name)))
        .find(|path| path.is_file())
}

/// Whether someone is signed in to `program`. It is asked, which costs nothing
/// of the plan; what it says besides is not looked at.
pub fn signed_in(program: &Path, folder: &Path, cancel: &AtomicBool) -> Result<bool, Trouble> {
    let args = ["auth", "status", "--json"].map(OsString::from);
    let limit = Duration::from_secs(30);
    let (said, _) = ran(program, &args, "", folder, limit, cancel)?;
    let said: Value = serde_json::from_str(said.trim()).unwrap_or_default();
    Ok(said["loggedIn"] == json!(true))
}

/// One question to it.
#[derive(Clone, Debug)]
pub struct Order {
    /// Its program.
    pub program: PathBuf,
    /// Ours, which serves the tools.
    pub app: PathBuf,
    /// The project they are for.
    pub project: PathBuf,
    /// An empty folder of ours it is started in: in the project's it would
    /// take up whatever settings lie there.
    pub folder: PathBuf,
    /// One of [`MODELS`].
    pub model: &'static str,
    /// See [`patience`].
    pub limit: Duration,
}

impl Order {
    /// What it is started with: no tools of its own, no servers but ours, and
    /// anything not allowed here refused without a question.
    fn args(&self, servers: &Path) -> Vec<OsString> {
        let allowed = TOOLS.map(|tool| format!("mcp__{SERVER}__{tool}")).join(",");
        let mut args: Vec<OsString> = Vec::new();
        for arg in ["-p", "--model", self.model, "--tools", ""] {
            args.push(arg.into());
        }
        args.push("--strict-mcp-config".into());
        args.push("--mcp-config".into());
        args.push(servers.into());
        for arg in [
            "--allowedTools",
            &allowed,
            "--permission-mode",
            "dontAsk",
            "--max-turns",
            "40",
            "--no-session-persistence",
            "--output-format",
            "json",
        ] {
            args.push(arg.into());
        }
        args
    }

    /// Asks it `question` and waits for what it says.
    pub fn ask(&self, question: &str, cancel: &AtomicBool) -> Result<Told, Trouble> {
        let other = |error: std::io::Error| Trouble::Other(error.to_string());
        std::fs::create_dir_all(&self.folder).map_err(other)?;
        // Beside the folder it is started in, which stays empty.
        let servers = self.folder.with_extension("json");
        let config = json!({ "mcpServers": { SERVER: {
            "command": self.app.to_string_lossy(),
            "args": ["--mcp", "review", self.project.to_string_lossy()],
        } } });
        std::fs::write(&servers, config.to_string()).map_err(other)?;
        let begun = Instant::now();
        let args = self.args(&servers);
        let ran = ran(
            &self.program,
            &args,
            question,
            &self.folder,
            self.limit,
            cancel,
        );
        let _ = std::fs::remove_file(&servers);
        let (said, complained) = ran?;
        let mut told = answered(&said, &complained)?;
        told.seconds = begun.elapsed().as_secs();
        Ok(told)
    }
}

/// What came of asking, by what it `said` and what it `complained` of.
fn answered(said: &str, complained: &str) -> Result<Told, Trouble> {
    // Its answer is the last line: something may have been said before it.
    let answer = (said.lines().rev())
        .find_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .or_else(|| serde_json::from_str(said.trim()).ok())
        .filter(Value::is_object);
    let Some(answer) = answer else {
        return Err(trouble(&format!("{said}\n{complained}")));
    };
    if answer["is_error"] == json!(true) || answer["subtype"] != json!("success") {
        let words = answer["result"].as_str().unwrap_or_default();
        let kind = answer["subtype"].as_str().unwrap_or_default();
        return Err(trouble(&format!("{words}\n{kind}\n{complained}")));
    }
    let used = |key: &str| answer["usage"][key].as_u64().unwrap_or(0);
    Ok(Told {
        seconds: 0,
        read: used("input_tokens")
            + used("cache_creation_input_tokens")
            + used("cache_read_input_tokens"),
        written: used("output_tokens"),
        turns: answer["num_turns"].as_u64().unwrap_or(0),
    })
}

/// Which trouble `words` are of.
fn trouble(words: &str) -> Trouble {
    let low = words.to_lowercase();
    let has = |any: &[&str]| any.iter().any(|one| low.contains(one));
    if has(&[
        "not logged in",
        "/login",
        "invalid api key",
        "authentication",
        "oauth token",
        "401",
    ]) {
        Trouble::SignedOut
    } else if has(&[
        "usage limit",
        "hit your limit",
        "limit reached",
        "rate limit",
        "rate_limit",
        "429",
        "credit balance",
    ]) {
        Trouble::Spent
    } else if has(&[
        "enotfound",
        "econnrefused",
        "econnreset",
        "etimedout",
        "unable to connect",
        "connection error",
        "fetch failed",
        "network",
        "internet",
    ]) {
        Trouble::Offline
    } else {
        let line = words.lines().map(str::trim).find(|line| !line.is_empty());
        Trouble::Other(line.unwrap_or("?").chars().take(200).collect())
    }
}

/// Runs `program` in `folder`, `question` on its standard input, until it is
/// over, `limit` is or `cancel` says so; what it said and complained of. All
/// it started ends with it, and it ends with this window.
fn ran(
    program: &Path,
    args: &[OsString],
    question: &str,
    folder: &Path,
    limit: Duration,
    cancel: &AtomicBool,
) -> Result<(String, String), Trouble> {
    std::fs::create_dir_all(folder).map_err(|error| Trouble::Other(error.to_string()))?;
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for name in PAID {
        command.env_remove(name);
    }
    family::apart(&mut command);
    let mut child = command.spawn().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            Trouble::Missing
        } else {
            Trouble::Other(error.to_string())
        }
    })?;
    let family = family::Family::of(&child);
    if let Some(mut to) = child.stdin.take() {
        // It may be over before it has read it.
        let _ = to.write_all(question.as_bytes());
    }
    // Both read as they come: a pipe left full stops the writer.
    let taken = |from: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut from) = from {
                let _ = from.read_to_end(&mut bytes);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let out = taken((child.stdout.take()).map(|pipe| Box::new(pipe) as _));
    let err = taken((child.stderr.take()).map(|pipe| Box::new(pipe) as _));
    let begun = Instant::now();
    let over = loop {
        match child.try_wait() {
            Ok(Some(_)) => break Ok(()),
            Ok(None) => {}
            Err(error) => break Err(Trouble::Other(error.to_string())),
        }
        if cancel.load(Ordering::Relaxed) {
            break Err(Trouble::Stopped);
        }
        if begun.elapsed() >= limit {
            break Err(Trouble::Late);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    // What it started may outlive it and hold the pipes open.
    family.end(&mut child);
    let (out, err) = (
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    );
    over.map(|()| (out, err))
}

/// A program and all that it starts.
#[cfg(unix)]
mod family {
    use super::{Child, Command};
    use std::os::unix::process::CommandExt;

    pub fn apart(command: &mut Command) {
        command.process_group(0);
        #[cfg(target_os = "linux")]
        {
            // SAFETY: prctl may be called between fork and exec, and touches
            // nothing of this process.
            unsafe {
                command.pre_exec(|| {
                    // Whoever waits for it is gone: so is it.
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                    Ok(())
                });
            }
        }
    }

    pub struct Family(i32);

    impl Family {
        pub fn of(child: &Child) -> Family {
            Family(child.id() as i32)
        }

        pub fn end(self, child: &mut Child) {
            // SAFETY: a signal to the group `apart` made for it.
            unsafe { libc::kill(-self.0, libc::SIGKILL) };
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The same on Windows: a job, which ends all in it when its last handle is
/// closed. That is ours, so it is closed however this window ends.
#[cfg(windows)]
mod family {
    use super::{Child, Command};
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };

    pub fn apart(command: &mut Command) {
        // CREATE_NO_WINDOW: no console over the editor.
        command.creation_flags(0x0800_0000);
    }

    pub struct Family(HANDLE);

    impl Family {
        pub fn of(child: &Child) -> Family {
            // SAFETY: plain calls with a structure of the size that is told,
            // and the handle of a child that is still held.
            unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if !job.is_null() {
                    let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                    SetInformationJobObject(
                        job,
                        JobObjectExtendedLimitInformation,
                        (&raw const limits).cast(),
                        size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                    );
                    AssignProcessToJobObject(job, child.as_raw_handle().cast());
                }
                Family(job)
            }
        }

        pub fn end(self, child: &mut Child) {
            if !self.0.is_null() {
                // SAFETY: the job made above, closed once.
                unsafe {
                    TerminateJobObject(self.0, 1);
                    CloseHandle(self.0);
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(not(any(unix, windows)))]
mod family {
    use super::{Child, Command};

    pub fn apart(_command: &mut Command) {}

    pub struct Family;

    impl Family {
        pub fn of(_child: &Child) -> Family {
            Family
        }

        pub fn end(self, child: &mut Child) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_told_apart_why_it_came_to_nothing() {
        let said = |words: &str| {
            let line =
                json!({"type": "result", "subtype": "success", "is_error": true, "result": words});
            answered(&format!("something before\n{line}\n"), "")
        };
        for (words, trouble) in [
            ("Not logged in · Please run /login", Trouble::SignedOut),
            ("You've hit your limit · resets 3pm", Trouble::Spent),
            ("Claude AI usage limit reached|1750000000", Trouble::Spent),
            (
                "API Error: Unable to connect to API (ENOTFOUND)",
                Trouble::Offline,
            ),
            ("Odd\nand more", Trouble::Other("Odd".to_owned())),
        ] {
            assert_eq!(said(words), Err(trouble), "{words}");
        }
        assert_eq!(
            answered("", "error: unknown option"),
            Err(Trouble::Other("error: unknown option".to_owned()))
        );
        let fine = json!({
            "type": "result", "subtype": "success", "is_error": false, "num_turns": 7,
            "usage": {"input_tokens": 1, "cache_read_input_tokens": 20,
                      "cache_creation_input_tokens": 300, "output_tokens": 5},
        });
        let told = answered(&fine.to_string(), "").expect("it went well");
        assert_eq!((told.read, told.written, told.turns), (321, 5, 7));
        // Out of turns before it was done.
        let cut = json!({"type": "result", "subtype": "error_max_turns", "is_error": false});
        assert!(answered(&cut.to_string(), "").is_err());
    }

    #[cfg(unix)]
    mod started {
        use super::*;
        use std::os::unix::fs::PermissionsExt;

        /// A program of that name which does what `script` says, in a folder
        /// with marks and spaces in its name; and an order to it.
        fn order(name: &str, script: &str) -> Order {
            let home = std::env::temp_dir()
                .join(format!("concat-claude-{}-{name}", std::process::id()))
                .join("Máy của tôi");
            std::fs::create_dir_all(&home).expect("a folder");
            let program = home.join("claude");
            std::fs::write(
                &program,
                format!("#!/bin/sh\ncd '{}'\n{script}", home.display()),
            )
            .expect("a program");
            let mut mode = std::fs::metadata(&program).expect("there").permissions();
            mode.set_mode(0o755);
            std::fs::set_permissions(&program, mode).expect("one that runs");
            Order {
                program,
                app: home.join("HBH Studio.exe"),
                project: home.join("Bài một"),
                folder: home.join("soat"),
                model: MODELS[0],
                limit: Duration::from_secs(20),
            }
        }

        #[test]
        fn it_is_started_with_three_tools_and_no_key_that_costs() {
            let order = order(
                "right",
                r#"printf '%s\n' "$@" > args; cat > asked; cp soat.json servers
env > with
echo '{"type":"result","subtype":"success","is_error":false,"num_turns":3}'"#,
            );
            // SAFETY: no other test reads or sets it.
            unsafe { std::env::set_var("ANTHROPIC_API_KEY", "a key") };
            let told = order.ask("Soát bài này", &AtomicBool::new(false));
            assert_eq!(told.expect("an answer").turns, 3);
            let home = order.project.parent().expect("a folder").to_owned();
            let held = |name: &str| std::fs::read_to_string(home.join(name)).expect("written");
            let args = held("args");
            let args: Vec<&str> = args.lines().collect();
            let after = |name: &str| {
                let at = args
                    .iter()
                    .position(|arg| *arg == name)
                    .expect("it is told");
                args[at + 1]
            };
            assert_eq!(after("--tools"), "", "none of its own");
            assert_eq!(after("--model"), "sonnet");
            assert_eq!(after("--permission-mode"), "dontAsk");
            assert_eq!(
                after("--allowedTools"),
                "mcp__hbhstudio__review_read,mcp__hbhstudio__review_sheet,mcp__hbhstudio__review_write"
            );
            assert!(args.contains(&"--strict-mcp-config"));
            let all = args.join(" ").to_lowercase();
            assert!(!all.contains("bypass") && !all.contains("dangerously"));
            assert!(!all.contains("soát"), "the question is not on the line");
            assert_eq!(held("asked"), "Soát bài này");
            assert!(!held("with").contains("ANTHROPIC_API_KEY"));
            let servers: Value = serde_json::from_str(&held("servers")).expect("json");
            let ours = &servers["mcpServers"]["hbhstudio"];
            assert_eq!(ours["command"], json!(order.app.to_string_lossy()));
            let project = json!(order.project.to_string_lossy());
            assert_eq!(ours["args"], json!(["--mcp", "review", project]));
            assert!(!order.folder.with_extension("json").exists());
        }

        #[test]
        fn it_is_ended_with_all_it_started() {
            let mut order = order("hangs", "sleep 300 &\necho $! > other\nsleep 300");
            let gone = |order: &Order| {
                let other = order.program.with_file_name("other");
                let id = std::fs::read_to_string(other).expect("it had begun");
                std::thread::sleep(Duration::from_millis(200));
                let state = std::fs::read_to_string(format!("/proc/{}/stat", id.trim()));
                state.map_or(true, |state| state.contains(") Z "))
            };
            order.limit = Duration::from_millis(700);
            assert_eq!(order.ask("", &AtomicBool::new(false)), Err(Trouble::Late));
            assert!(gone(&order), "what it started goes on");
            order.limit = Duration::from_secs(60);
            let cancel = AtomicBool::new(false);
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    std::thread::sleep(Duration::from_millis(700));
                    cancel.store(true, Ordering::Relaxed);
                });
                assert_eq!(order.ask("", &cancel), Err(Trouble::Stopped));
            });
            assert!(gone(&order), "what it started goes on");
        }

        #[test]
        fn whether_someone_is_signed_in_is_asked_of_it() {
            for (said, there) in [("true", true), ("false", false)] {
                let order = order(said, &format!("echo '{{\"loggedIn\": {said}}}'"));
                let never = AtomicBool::new(false);
                let told = signed_in(&order.program, &order.folder, &never);
                assert_eq!(told, Ok(there));
            }
            let mut order = order("nowhere", "");
            order.program = order.program.with_file_name("nobody");
            let told = order.ask("", &AtomicBool::new(false));
            assert_eq!(told, Err(Trouble::Missing));
        }
    }
}
