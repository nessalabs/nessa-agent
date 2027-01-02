use super::unix::{between, carried_environment, AccountLoginShell, Probe, Question, OUTPUT_LIMIT};
use crate::{CaptureCancel, ShellError, ShellQuestion, ShellReport};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    thread,
    time::Duration,
};
use tracing::{subscriber::NoSubscriber, Dispatch};

const PATIENT: Duration = Duration::from_millis(5_000);
const BRIEF: Duration = Duration::from_millis(1_000);

fn temporary_directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "nessa-gateway-login-shell-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

fn install(path: &Path, text: &str) {
    let mut source = path.as_os_str().to_owned();
    source.push(".text");
    let source = PathBuf::from(source);
    fs::write(&source, text).unwrap();
    let copy = ["/bin/cp", "/usr/bin/cp"]
        .into_iter()
        .map(PathBuf::from)
        .find(|command| command.is_file())
        .expect("a Unix host has cp");
    assert!(Command::new(copy)
        .arg(&source)
        .arg(path)
        .status()
        .expect("cp runs")
        .success());
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn write_shell_named(directory: &Path, name: &str, body: &str) -> PathBuf {
    let script = directory.join(name);
    install(
        &script,
        &format!("#!/bin/sh\n[ \"$1\" = \"--warm\" ] && exit 0\n{body}\n"),
    );
    assert!(Command::new(&script)
        .arg("--warm")
        .status()
        .expect("the stand-in shell runs")
        .success());
    script
}

fn shell_body(directory: &Path, prelude: &str) -> String {
    format!(
        "echo \"$$\" >> '{}'\n{prelude}\nfor command in \"$@\"; do :; done\neval \"$command\"",
        directory.join("pids").display()
    )
}

fn shell_script(directory: &Path, prelude: &str) -> PathBuf {
    write_shell_named(directory, "login-shell", &shell_body(directory, prelude))
}

fn shell_pids(directory: &Path) -> Vec<i32> {
    fs::read_to_string(directory.join("pids"))
        .expect("the stand-in shell started and recorded its pid")
        .lines()
        .map(|pid| pid.trim().parse().expect("a pid"))
        .collect()
}

fn shell_pid(directory: &Path) -> i32 {
    *shell_pids(directory).last().expect("a pid")
}

fn still_running(pid: i32) -> bool {
    // SAFETY: signal 0 asks about delivery without delivering anything.
    unsafe { libc::kill(pid, 0) == 0 }
}

fn claude() -> ShellQuestion {
    let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    ShellQuestion {
        valued: names(&[
            "AWS_CONFIG_FILE",
            "AWS_PROFILE",
            "AWS_REGION",
            "CLAUDE_CODE_USE_BEDROCK",
            "lower_case",
        ]),
        credentials: names(&[
            "AWS_ACCESS_KEY_ID",
            "AWS_BEARER_TOKEN_BEDROCK",
            "AWS_SECRET_ACCESS_KEY",
            "NOT; SAFE",
        ]),
    }
}

fn capture_with(
    directory: &Path,
    prelude: &str,
    deadline: Duration,
) -> Result<ShellReport, ShellError> {
    AccountLoginShell::probing(shell_script(directory, prelude), vec![], deadline)
        .capture(&claude(), &CaptureCancel::default())
}

fn capture(prelude: &str, name: &str) -> Result<ShellReport, ShellError> {
    let directory = temporary_directory(name);
    let captured = capture_with(&directory, prelude, PATIENT);
    let _ = fs::remove_dir_all(&directory);
    captured
}

fn path(prelude: &str, name: &str) -> Result<String, ShellError> {
    capture(prelude, name).map(|report| report.path.as_str().to_owned())
}

#[test]
fn path_precedence_matches_the_platform_terminal_policy() {
    #[cfg(target_os = "linux")]
    assert!(Probe::Interactive.precedence() < Probe::InteractiveLogin.precedence());
    #[cfg(not(target_os = "linux"))]
    assert!(Probe::InteractiveLogin.precedence() < Probe::Interactive.precedence());
}

#[test]
fn the_path_a_profile_exports_is_what_comes_back() {
    assert_eq!(
        path(
            "PATH=/opt/homebrew/bin:/usr/bin:/bin; export PATH",
            "exported"
        ),
        Ok("/opt/homebrew/bin:/usr/bin:/bin".into())
    );
}

#[test]
fn a_chatty_profile_does_not_lose_the_answer() {
    assert_eq!(
        path(
            "echo 'nvm: default -> 20'\nprintf 'user@host %% '\nPATH=/opt/homebrew/bin:/usr/bin; export PATH",
            "chatty"
        ),
        Ok("/opt/homebrew/bin:/usr/bin".into())
    );
}

#[test]
fn a_profile_cannot_forge_the_answer() {
    assert_eq!(
        path(
            "echo nessa-path-begin/tmp/forged nessa-path-end\nPATH=/usr/bin:/bin; export PATH",
            "forged"
        ),
        Ok("/usr/bin:/bin".into())
    );
}

#[test]
fn a_shell_that_answers_with_nothing_usable_is_a_failure() {
    assert_eq!(
        path("PATH=relative-only; export PATH", "unusable"),
        Err(ShellError::Failed)
    );
}

#[test]
fn a_shell_that_never_answers_in_the_form_asked_is_a_failure() {
    let directory = temporary_directory("unmarked");
    let script = write_shell_named(&directory, "login-shell", "echo 'welcome back'");
    assert_eq!(
        AccountLoginShell::probing(script, vec![], PATIENT)
            .capture(&claude(), &CaptureCancel::default()),
        Err(ShellError::Failed)
    );
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn a_shell_that_fails_is_not_believed() {
    assert_eq!(
        path(
            "PATH=/usr/bin:/bin; export PATH\ntrap 'exit 3' 0",
            "failing"
        ),
        Err(ShellError::Failed)
    );
}

#[test]
fn a_shell_that_cannot_be_run_at_all_is_a_failure() {
    assert_eq!(
        AccountLoginShell::probing(PathBuf::from("/nonexistent/login-shell"), vec![], PATIENT)
            .capture(&claude(), &CaptureCancel::default()),
        Err(ShellError::Failed)
    );
}

#[test]
fn spec_hostrt_011_hanging_profile_does_not_block() {
    let directory = temporary_directory("hanging");
    let started = nessa_timer::clock::os::now();
    assert_eq!(
        capture_with(&directory, "sleep 600", BRIEF),
        Err(ShellError::TimedOut)
    );
    assert!(started.elapsed() < Duration::from_secs(30));
    assert!(!still_running(shell_pid(&directory)));
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn a_profile_that_closes_its_output_and_hangs_still_times_out() {
    let directory = temporary_directory("closed-output");
    assert_eq!(
        capture_with(&directory, "exec 1>&-\nsleep 600", BRIEF),
        Err(ShellError::TimedOut)
    );
    assert!(!still_running(shell_pid(&directory)));
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn a_profile_that_fills_the_output_limit_is_stopped_as_too_much_output() {
    let directory = temporary_directory("flood");
    let started = nessa_timer::clock::os::now();
    assert_eq!(
        capture_with(
            &directory,
            &format!(
                "/usr/bin/head -c {} /dev/zero | /usr/bin/tr '\\0' 'a'\nsleep 600",
                2 * OUTPUT_LIMIT
            ),
            PATIENT
        ),
        Err(ShellError::TooMuchOutput)
    );
    assert!(started.elapsed() < PATIENT);
    assert!(!still_running(shell_pid(&directory)));
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn the_profile_is_given_a_closed_set_of_variables() {
    let directory = temporary_directory("environment");
    let dump = directory.join("environment");
    let shell = AccountLoginShell::probing(
        shell_script(&directory, &format!("/usr/bin/env > {}", dump.display())),
        carried_environment(),
        PATIENT,
    );
    assert!(shell.capture(&claude(), &CaptureCancel::default()).is_ok());
    let passed: Vec<String> = fs::read_to_string(&dump)
        .unwrap()
        .lines()
        .filter_map(|line| line.split_once('=').map(|(key, _)| key.to_owned()))
        .collect();
    assert!(passed.contains(&"PATH".to_string()), "{passed:?}");
    for key in &passed {
        assert!(
            ["PATH", "TERM", "HOME", "USER", "LOGNAME", "PWD", "SHLVL", "_"]
                .contains(&key.as_str()),
            "the login shell was given {key}"
        );
    }
    let _ = fs::remove_dir_all(&directory);
}

const BEDROCK_PROFILE: &str = "PATH=/opt/homebrew/bin:/usr/bin; export PATH\n\
CLAUDE_CODE_USE_BEDROCK=1; export CLAUDE_CODE_USE_BEDROCK\n\
AWS_PROFILE=bedrock-canary-profile; export AWS_PROFILE\n\
AWS_REGION=us-west-2; export AWS_REGION\n\
AWS_CONFIG_FILE=/home/me/.aws/config; export AWS_CONFIG_FILE\n\
AWS_SECRET_ACCESS_KEY=secret-canary-value; export AWS_SECRET_ACCESS_KEY\n\
AWS_BEARER_TOKEN_BEDROCK=bearer-canary-value; export AWS_BEARER_TOKEN_BEDROCK\n\
UNLISTED_VARIABLE=unlisted-canary-value; export UNLISTED_VARIABLE";

#[test]
fn spec_hostrt_025_capture_names_only() {
    let report = capture(BEDROCK_PROFILE, "bedrock").expect("the shell answers");
    assert_eq!(
        report
            .values
            .get("CLAUDE_CODE_USE_BEDROCK")
            .map(String::as_str),
        Some("1")
    );
    assert_eq!(
        report.values.get("AWS_PROFILE").map(String::as_str),
        Some("bedrock-canary-profile")
    );
    assert_eq!(
        report.values.get("AWS_REGION").map(String::as_str),
        Some("us-west-2")
    );
    assert_eq!(
        report.values.get("AWS_CONFIG_FILE").map(String::as_str),
        Some("/home/me/.aws/config")
    );
    assert_eq!(
        report
            .credential_names
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["AWS_BEARER_TOKEN_BEDROCK", "AWS_SECRET_ACCESS_KEY"]
    );
    let everything = format!("{:?} {:?}", report.values, report.credential_names);
    for canary in [
        "secret-canary-value",
        "bearer-canary-value",
        "unlisted-canary-value",
    ] {
        assert!(!everything.contains(canary), "{canary} was captured");
    }
    assert!(!report.values.contains_key("UNLISTED_VARIABLE"));
    assert!(!format!("{report:?}").contains("bedrock-canary-profile"));
}

#[derive(Clone, Default)]
struct Log(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn spec_hostrt_025_capture_values_not_logged() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let _multi = Dispatch::new(NoSubscriber::new());
    tracing::subscriber::with_default(subscriber, || {
        tracing::callsite::rebuild_interest_cache();
        capture(BEDROCK_PROFILE, "logged-answer").expect("the shell answers");
        let failing = format!("{BEDROCK_PROFILE}\nexit 7");
        assert_eq!(capture(&failing, "logged-failure"), Err(ShellError::Failed));
    });
    let written = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(
        written.contains("reading the login shell did not work"),
        "{written}"
    );
    for canary in [
        "bedrock-canary-profile",
        "us-west-2",
        "/home/me/.aws/config",
        "secret-canary-value",
        "bearer-canary-value",
        "unlisted-canary-value",
    ] {
        assert!(!written.contains(canary), "{canary} reached the log");
    }
}

#[test]
fn a_credential_value_is_never_printed_by_the_shell() {
    let question = Question::with_token("t".into(), &claude());
    let command = question.command();
    assert!(!command.contains("lower_case") && !command.contains("NOT; SAFE"));
    assert!(command.contains("/usr/bin/printenv AWS_SECRET_ACCESS_KEY >/dev/null"));
    assert!(!command.contains("/usr/bin/printenv AWS_SECRET_ACCESS_KEY;"));
}

#[test]
fn a_value_with_a_control_character_is_dropped() {
    let report = capture(
        "PATH=/usr/bin; export PATH\nAWS_PROFILE=\"$(/usr/bin/printf 'a\\tb')\"; export AWS_PROFILE",
        "control",
    )
    .expect("the shell answers");
    assert!(!report.values.contains_key("AWS_PROFILE"));
}

#[test]
fn spec_hostrt_014_recapture_kills_the_old() {
    let directory = temporary_directory("cancelled");
    let shell = Arc::new(AccountLoginShell::probing(
        shell_script(&directory, "sleep 600"),
        vec![],
        Duration::from_secs(60),
    ));
    let cancel = Arc::new(CaptureCancel::default());
    let started = nessa_timer::clock::os::now();
    let running = {
        let shell = shell.clone();
        let cancel = cancel.clone();
        thread::spawn(move || shell.capture(&claude(), &cancel))
    };
    while !directory.join("pids").exists() {
        assert!(started.elapsed() < PATIENT, "the shell never started");
        nessa_timer::clock::os::sleep(Duration::from_millis(10));
    }
    cancel.cancel();
    assert_eq!(running.join().unwrap(), Err(ShellError::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(!still_running(shell_pid(&directory)));
    let _ = fs::remove_dir_all(&directory);
}

#[cfg(target_os = "linux")]
#[test]
fn spec_hostrt_045_capture_dies_with_gateway() {
    const HOLDER: &str = "NESSA_LOGIN_SHELL_TEST_HOLDER";
    if let Some(directory) = std::env::var_os(HOLDER) {
        let directory = PathBuf::from(directory);
        let _ = AccountLoginShell::probing(
            directory.join("login-shell"),
            vec![],
            Duration::from_secs(600),
        )
        .capture(&claude(), &CaptureCancel::default());
        return;
    }
    let directory = temporary_directory("gateway-gone");
    shell_script(&directory, "sleep 600");
    let mut holder = Command::new(std::env::current_exe().unwrap())
        .args([
            "spec_hostrt_045_capture_dies_with_gateway",
            "--test-threads=1",
        ])
        .env(HOLDER, &directory)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the holder starts");
    let started = nessa_timer::clock::os::now();
    while !directory.join("pids").exists() {
        assert!(started.elapsed() < PATIENT, "the shell never started");
        nessa_timer::clock::os::sleep(Duration::from_millis(10));
    }
    let shell = shell_pid(&directory);
    assert!(still_running(shell));
    holder.kill().unwrap();
    holder.wait().unwrap();
    let killed = nessa_timer::clock::os::now();
    while still_running(shell) {
        assert!(killed.elapsed() < PATIENT, "the shell outlived its gateway");
        nessa_timer::clock::os::sleep(Duration::from_millis(10));
    }
    let _ = fs::remove_dir_all(&directory);
}

fn real_shell(name: &str) -> Option<PathBuf> {
    let found = ["/bin", "/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"]
        .into_iter()
        .map(|directory| PathBuf::from(directory).join(name))
        .find(|shell| shell.is_file());
    if found.is_none() {
        assert!(
            !cfg!(target_os = "macos") || !["zsh", "bash"].contains(&name),
            "macOS ships {name}"
        );
    }
    found
}

fn entries(report: &ShellReport) -> Vec<PathBuf> {
    report.path.entries().map(PathBuf::from).collect()
}

fn in_home(shell: PathBuf, home: &Path, deadline: Duration) -> ShellReport {
    AccountLoginShell::probing(shell, vec![("HOME", home.as_os_str().to_owned())], deadline)
        .capture(&claude(), &CaptureCancel::default())
        .expect("the real shell reports a path")
}

#[test]
fn a_real_zsh_reports_the_tools_its_zshrc_adds() {
    let Some(zsh) = real_shell("zsh") else {
        return;
    };
    let home = temporary_directory("zshrc");
    let tools = home.join("tools");
    fs::create_dir_all(&tools).unwrap();
    fs::write(
        home.join(".zshrc"),
        format!(
            "export PATH=\"{}:$PATH\"\nexport AWS_PROFILE=from-zshrc\n",
            tools.display()
        ),
    )
    .unwrap();
    let report = in_home(zsh, &home, PATIENT);
    assert!(entries(&report).contains(&tools));
    assert_eq!(
        report.values.get("AWS_PROFILE").map(String::as_str),
        Some("from-zshrc")
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn a_real_bash_gets_past_the_interactivity_guard_in_a_sourced_bashrc() {
    let Some(bash) = real_shell("bash") else {
        return;
    };
    let home = temporary_directory("bashrc");
    let tools = home.join("tools");
    fs::create_dir_all(&tools).unwrap();
    fs::write(
        home.join(".bashrc"),
        format!(
            "case $- in *i*) ;; *) return;; esac\nexport PATH=\"{}:$PATH\"\n",
            tools.display()
        ),
    )
    .unwrap();
    fs::write(home.join(".bash_profile"), ". \"$HOME/.bashrc\"\n").unwrap();
    assert!(entries(&in_home(bash, &home, PATIENT)).contains(&tools));
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn a_real_bash_combines_what_each_of_its_startup_files_adds() {
    let Some(bash) = real_shell("bash") else {
        return;
    };
    let home = temporary_directory("bash-both");
    let from_bashrc = home.join("from-bashrc");
    let from_profile = home.join("from-bash-profile");
    fs::create_dir_all(&from_bashrc).unwrap();
    fs::create_dir_all(&from_profile).unwrap();
    fs::write(
        home.join(".bashrc"),
        format!(
            "export PATH=\"{}:$PATH\"\nexport AWS_REGION=from-bashrc\nexport AWS_ACCESS_KEY_ID=akid\n",
            from_bashrc.display()
        ),
    )
    .unwrap();
    fs::write(
        home.join(".bash_profile"),
        format!(
            "export PATH=\"{}:$PATH\"\nexport AWS_REGION=from-profile\n",
            from_profile.display()
        ),
    )
    .unwrap();
    let report = in_home(bash, &home, PATIENT);
    let found = entries(&report);
    let at = |directory: &PathBuf| {
        found
            .iter()
            .position(|entry| entry == directory)
            .unwrap_or_else(|| panic!("{} is missing", directory.display()))
    };
    #[cfg(target_os = "linux")]
    {
        assert!(at(&from_bashrc) < at(&from_profile));
        assert_eq!(
            report.values.get("AWS_REGION").map(String::as_str),
            Some("from-bashrc")
        );
    }
    #[cfg(not(target_os = "linux"))]
    {
        assert!(at(&from_profile) < at(&from_bashrc));
        assert_eq!(
            report.values.get("AWS_REGION").map(String::as_str),
            Some("from-profile")
        );
    }
    assert!(report.credential_names.contains("AWS_ACCESS_KEY_ID"));
    for directory in [&from_profile, &from_bashrc] {
        assert_eq!(found.iter().filter(|entry| *entry == directory).count(), 1);
    }
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn a_hanging_bash_profile_still_yields_the_login_shell_entries() {
    let Some(bash) = real_shell("bash") else {
        return;
    };
    let home = temporary_directory("bash-hanging-profile");
    let from_login = home.join("from-login");
    let from_rc = home.join("from-rc");
    fs::create_dir_all(&from_login).unwrap();
    fs::create_dir_all(&from_rc).unwrap();
    fs::write(
        home.join(".bash_profile"),
        format!(
            "export PATH=\"{}:$PATH\"\ncase $- in *i*) sleep 600;; esac\n",
            from_login.display()
        ),
    )
    .unwrap();
    fs::write(
        home.join(".bashrc"),
        format!("export PATH=\"{}:$PATH\"\n", from_rc.display()),
    )
    .unwrap();
    let found = entries(&in_home(bash, &home, Duration::from_millis(1_500)));
    assert!(found.contains(&from_rc));
    assert!(found.contains(&from_login));
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn an_attempt_gets_only_what_is_left_of_the_budget() {
    let directory = temporary_directory("budget-clamp");
    let script = write_shell_named(&directory, "bash", &shell_body(&directory, "sleep 600"));
    let started = nessa_timer::clock::os::now();
    let captured = AccountLoginShell::probing_within(
        script,
        vec![],
        Duration::from_millis(5_000),
        Duration::from_millis(1_000),
    )
    .capture(&claude(), &CaptureCancel::default());
    assert_eq!(captured, Err(ShellError::TimedOut));
    assert!(started.elapsed() < Duration::from_secs(3));
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn every_attempt_a_shell_is_asked_is_killed_and_reaped() {
    let directory = temporary_directory("budget-every-attempt");
    let script = write_shell_named(&directory, "bash", &shell_body(&directory, "sleep 600"));
    let captured = AccountLoginShell::probing_within(script, vec![], BRIEF, 3 * BRIEF + PATIENT)
        .capture(&claude(), &CaptureCancel::default());
    assert_eq!(captured, Err(ShellError::TimedOut));
    let started_shells = shell_pids(&directory);
    assert_eq!(started_shells.len(), 3, "{started_shells:?}");
    for pid in started_shells {
        assert!(!still_running(pid), "{pid} outlived its attempt");
    }
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn the_answer_is_what_lies_between_the_markers() {
    assert_eq!(between("<b>/usr/bin<e>", "<b>", "<e>"), Some("/usr/bin"));
    assert_eq!(between("<b>/usr/bin\n<e>", "<b>", "<e>"), Some("/usr/bin"));
    assert_eq!(
        between("banner\n<b>/usr/bin<e>\nmore", "<b>", "<e>"),
        Some("/usr/bin")
    );
    assert_eq!(
        between("<b>echo<e>\n<b>/usr/bin<e>", "<b>", "<e>"),
        Some("/usr/bin")
    );
    assert_eq!(between("<b>no end here", "<b>", "<e>"), None);
    assert_eq!(between("nothing at all", "<b>", "<e>"), None);
}

#[test]
fn account_shell_is_consistent_across_concurrent_threads() {
    let expected = super::unix::account_shell();
    let handles: Vec<_> = (0..8)
        .map(|_| {
            thread::spawn(|| {
                for _ in 0..32 {
                    let found = super::unix::account_shell();
                    if let Some(path) = &found {
                        assert!(path.is_absolute(), "{}", path.display());
                    }
                }
                super::unix::account_shell()
            })
        })
        .collect();
    for handle in handles {
        assert_eq!(handle.join().unwrap(), expected);
    }
}
