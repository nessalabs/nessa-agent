#![allow(clippy::disallowed_types)]
#[cfg(not(unix))]
use crate::{CaptureCancel, ShellError, ShellQuestion, ShellReport};

pub const BUDGET: std::time::Duration = std::time::Duration::from_secs(10);
pub const REAP_GRACE: std::time::Duration = std::time::Duration::from_secs(2);
pub const SETTLE_LIMIT: std::time::Duration = BUDGET.saturating_add(REAP_GRACE);

#[cfg(unix)]
pub use unix::AccountLoginShell;

#[cfg(not(unix))]
pub struct AccountLoginShell;

#[cfg(not(unix))]
impl AccountLoginShell {
    pub fn for_current_user() -> Self {
        Self
    }

    pub fn named(_: std::path::PathBuf) -> Self {
        Self
    }
}

#[cfg(not(unix))]
impl AccountLoginShell {
    pub fn capture(&self, _: &ShellQuestion, _: &CaptureCancel) -> Result<ShellReport, ShellError> {
        Err(ShellError::Failed)
    }
}

#[cfg(unix)]
mod unix {
    use super::{BUDGET, REAP_GRACE};
    use crate::{CaptureCancel, SearchPath, ShellError, ShellQuestion, ShellReport};
    use std::{
        collections::{BTreeMap, BTreeSet},
        ffi::{CStr, OsStr, OsString},
        fs::File,
        io::{self, Read},
        os::unix::{ffi::OsStrExt, process::CommandExt},
        path::PathBuf,
        process::{Command, ExitStatus, Stdio},
        sync::mpsc::{self, Receiver, RecvTimeoutError},
        thread,
        time::{Duration, Instant},
    };

    const DEADLINE: Duration = Duration::from_secs(5);
    const CANCEL_POLL: Duration = Duration::from_millis(50);
    pub(super) const OUTPUT_LIMIT: u64 = 64 * 1024;
    const MARKER_BYTES: usize = 16;
    const VALUE_LIMIT: usize = 4096;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(super) enum Probe {
        InteractiveLogin,
        Interactive,
        Login,
    }

    impl Probe {
        fn arguments(self) -> &'static [&'static str] {
            match self {
                Self::InteractiveLogin => &["-i", "-l", "-c"],
                Self::Interactive => &["-i", "-c"],
                Self::Login => &["-l", "-c"],
            }
        }

        fn describe(self) -> &'static str {
            match self {
                Self::InteractiveLogin => "interactive login shell",
                Self::Interactive => "interactive shell",
                Self::Login => "login shell",
            }
        }

        fn reads_login_files(self) -> bool {
            matches!(self, Self::InteractiveLogin | Self::Login)
        }

        pub(super) fn precedence(self) -> u8 {
            #[cfg(target_os = "linux")]
            return match self {
                Self::Interactive => 0,
                Self::InteractiveLogin => 1,
                Self::Login => 2,
            };
            #[cfg(not(target_os = "linux"))]
            match self {
                Self::InteractiveLogin => 0,
                Self::Login => 1,
                Self::Interactive => 2,
            }
        }
    }

    struct Plan {
        combined: &'static [Probe],
        fallback: &'static [Probe],
    }

    const BASH: Plan = Plan {
        combined: &[Probe::InteractiveLogin, Probe::Interactive],
        fallback: &[Probe::Login],
    };
    const INTERACTIVE_LOGIN: Plan = Plan {
        combined: &[Probe::InteractiveLogin],
        fallback: &[Probe::Login],
    };
    const LOGIN: Plan = Plan {
        combined: &[Probe::Login],
        fallback: &[],
    };

    pub struct AccountLoginShell {
        shell: PathBuf,
        environment: Vec<(&'static str, OsString)>,
        deadline: Duration,
        budget: Duration,
    }

    impl AccountLoginShell {
        pub fn for_current_user() -> Self {
            Self::named(super::account_shell())
        }

        pub fn named(shell: PathBuf) -> Self {
            Self {
                shell,
                environment: carried_environment(),
                deadline: DEADLINE,
                budget: BUDGET,
            }
        }

        #[cfg(test)]
        pub(super) fn probing(
            shell: PathBuf,
            environment: Vec<(&'static str, OsString)>,
            deadline: Duration,
        ) -> Self {
            Self::probing_within(shell, environment, deadline, deadline * 2)
        }

        #[cfg(test)]
        pub(super) fn probing_within(
            shell: PathBuf,
            environment: Vec<(&'static str, OsString)>,
            deadline: Duration,
            budget: Duration,
        ) -> Self {
            Self {
                shell,
                environment,
                deadline,
                budget,
            }
        }

        fn plan(&self) -> &'static Plan {
            match self.shell.file_name().and_then(OsStr::to_str) {
                Some("bash") => &BASH,
                Some("zsh") => &INTERACTIVE_LOGIN,
                _ => &LOGIN,
            }
        }

        fn ask(
            &self,
            probe: Probe,
            question: &Question,
            until: Instant,
            cancel: &CaptureCancel,
        ) -> Result<Answer, Failure> {
            let output = self.report(probe, question, until, cancel)?;
            question.read(&output)
        }

        fn report(
            &self,
            probe: Probe,
            question: &Question,
            until: Instant,
            cancel: &CaptureCancel,
        ) -> Result<String, Failure> {
            let mut command = Command::new(&self.shell);
            command
                .args(probe.arguments())
                .arg(question.command())
                .env_clear()
                .env("PATH", SearchPath::system().as_str())
                .env("TERM", "dumb")
                .envs(self.environment.iter().cloned())
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .current_dir(self.working_directory());
            let parent = std::process::id();
            // SAFETY: setsid, prctl and getppid are async-signal-safe and run in the child between fork and exec.
            let mut child = unsafe {
                command
                    .pre_exec(move || {
                        if libc::setsid() == -1 {
                            return Err(io::Error::last_os_error());
                        }
                        die_with_parent(parent)
                    })
                    .spawn()
            }
            .map_err(|_| Failure::Failed)?;
            let deadline = (nessa_timer::clock::os::now() + self.deadline).min(until);
            let group = child.id() as i32;
            let mut output = child.stdout.take().ok_or(Failure::Failed)?;

            let (send_read, read) = mpsc::channel();
            thread::spawn(move || {
                let mut bytes = Vec::new();
                let collected = output
                    .by_ref()
                    .take(OUTPUT_LIMIT)
                    .read_to_end(&mut bytes)
                    .map(|_| bytes);
                drop(output);
                let _ = send_read.send(collected);
            });
            let (send_exit, exited) = mpsc::channel();
            thread::spawn(move || {
                let _ = send_exit.send(child.wait());
            });

            let bytes = match receive(&read, deadline, cancel) {
                Ok(Ok(bytes)) => bytes,
                Ok(Err(_)) => return Err(stop(group, &exited, Waited::Broken)),
                Err(waited) => return Err(stop(group, &exited, waited)),
            };
            if bytes.len() as u64 >= OUTPUT_LIMIT {
                return Err(stop(group, &exited, Waited::Overflow));
            }
            let status = match receive(&exited, deadline, cancel) {
                Ok(status) => status.map_err(|_| Failure::Failed)?,
                Err(waited) => return Err(stop(group, &exited, waited)),
            };
            if !status.success() {
                return Err(Failure::Failed);
            }
            String::from_utf8(bytes).map_err(|_| Failure::Failed)
        }

        fn working_directory(&self) -> PathBuf {
            self.environment
                .iter()
                .find(|(key, _)| *key == "HOME")
                .map(|(_, home)| PathBuf::from(home))
                .filter(|home| home.is_dir())
                .unwrap_or_else(|| PathBuf::from("/"))
        }
    }

    impl AccountLoginShell {
        pub fn capture(
            &self,
            asked: &ShellQuestion,
            cancel: &CaptureCancel,
        ) -> Result<ShellReport, ShellError> {
            let until = nessa_timer::clock::os::now() + self.budget;
            let question = Question::new(asked)?;
            let plan = self.plan();
            let mut answers: Vec<(Probe, Answer)> = Vec::new();
            let mut last = Failure::TimedOut;
            let mut attempt = |probe: Probe, answers: &mut Vec<(Probe, Answer)>| {
                if cancel.is_cancelled() {
                    last = Failure::Cancelled;
                    return false;
                }
                if nessa_timer::clock::os::now() >= until {
                    tracing::warn!(
                        probe = probe.describe(),
                        "no time left to read the login shell"
                    );
                    return false;
                }
                match self.ask(probe, &question, until, cancel) {
                    Ok(answer) => {
                        answers.push((probe, answer));
                        true
                    }
                    Err(failure) => {
                        tracing::warn!(
                            probe = probe.describe(),
                            failure = failure.describe(),
                            "reading the login shell did not work"
                        );
                        last = failure;
                        false
                    }
                }
            };
            for probe in plan.combined {
                attempt(*probe, &mut answers);
            }
            if !answers.iter().any(|(probe, _)| probe.reads_login_files()) {
                for probe in plan.fallback {
                    if attempt(*probe, &mut answers) {
                        break;
                    }
                }
            }
            if cancel.is_cancelled() {
                return Err(ShellError::Cancelled);
            }
            answers.sort_by_key(|(probe, _)| probe.precedence());
            combine(answers).ok_or(last.into())
        }
    }

    pub(super) fn combine(answers: Vec<(Probe, Answer)>) -> Option<ShellReport> {
        let mut answers = answers.into_iter();
        let (_, first) = answers.next()?;
        let mut report = ShellReport {
            path: first.path,
            values: first.values,
            credential_names: first.credential_names,
        };
        for (probe, answer) in answers {
            match report.path.followed_by(&answer.path) {
                Ok(both) => report.path = both,
                Err(_) => tracing::warn!(
                    probe = probe.describe(),
                    "what a login shell probe added to the agent's PATH did not fit"
                ),
            }
            for (name, value) in answer.values {
                report.values.entry(name).or_insert(value);
            }
            report.credential_names.extend(answer.credential_names);
        }
        Some(report)
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Failure {
        TimedOut,
        TooMuchOutput,
        Failed,
        Cancelled,
    }

    impl Failure {
        fn describe(self) -> &'static str {
            match self {
                Self::TimedOut => "timed out",
                Self::TooMuchOutput => "printed too much",
                Self::Failed => "failed",
                Self::Cancelled => "was superseded",
            }
        }
    }

    impl From<Failure> for ShellError {
        fn from(failure: Failure) -> Self {
            match failure {
                Failure::TimedOut => Self::TimedOut,
                Failure::TooMuchOutput => Self::TooMuchOutput,
                Failure::Failed => Self::Failed,
                Failure::Cancelled => Self::Cancelled,
            }
        }
    }

    enum Waited {
        Timeout,
        Disconnected,
        Cancelled,
        Broken,
        Overflow,
    }

    fn receive<T>(
        channel: &Receiver<T>,
        deadline: Instant,
        cancel: &CaptureCancel,
    ) -> Result<T, Waited> {
        loop {
            if cancel.is_cancelled() {
                return Err(Waited::Cancelled);
            }
            let left = deadline.saturating_duration_since(nessa_timer::clock::os::now());
            if left.is_zero() {
                return Err(Waited::Timeout);
            }
            match channel.recv_timeout(left.min(CANCEL_POLL)) {
                Ok(value) => return Ok(value),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(Waited::Disconnected),
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn die_with_parent(parent: u32) -> io::Result<()> {
        // SAFETY: prctl with PR_SET_PDEATHSIG only sets this process's parent-death signal.
        if unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) } == -1 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: getppid has no preconditions.
        if unsafe { libc::getppid() } as u32 != parent {
            return Err(io::Error::from_raw_os_error(libc::ESRCH));
        }
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    fn die_with_parent(_: u32) -> io::Result<()> {
        Ok(())
    }

    fn stop(group: i32, exited: &Receiver<io::Result<ExitStatus>>, waited: Waited) -> Failure {
        if exited.try_recv().is_err() {
            // SAFETY: the group is this process's own unreaped child's, made leader by setsid.
            unsafe { libc::kill(-group, libc::SIGKILL) };
            let _ = exited.recv_timeout(REAP_GRACE);
        }
        match waited {
            Waited::Timeout => Failure::TimedOut,
            Waited::Cancelled => Failure::Cancelled,
            Waited::Overflow => Failure::TooMuchOutput,
            Waited::Disconnected | Waited::Broken => Failure::Failed,
        }
    }

    pub(super) struct Answer {
        pub(super) path: SearchPath,
        pub(super) values: BTreeMap<String, String>,
        pub(super) credential_names: BTreeSet<String>,
    }

    pub(super) struct Question {
        token: String,
        valued: Vec<String>,
        credentials: Vec<String>,
    }

    impl Question {
        fn new(asked: &ShellQuestion) -> Result<Self, ShellError> {
            let mut bytes = [0u8; MARKER_BYTES];
            File::open("/dev/urandom")
                .and_then(|mut source| source.read_exact(&mut bytes))
                .map_err(|_| ShellError::Failed)?;
            Ok(Self::with_token(
                bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
                asked,
            ))
        }

        pub(super) fn with_token(token: String, asked: &ShellQuestion) -> Self {
            let plain = |name: &&String| {
                !name.is_empty()
                    && name.bytes().all(|byte| {
                        byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_'
                    })
            };
            Self {
                token,
                valued: asked.valued.iter().filter(plain).cloned().collect(),
                credentials: asked.credentials.iter().filter(plain).cloned().collect(),
            }
        }

        fn begin(&self, index: usize) -> String {
            format!("nessa-{}-{index}-begin", self.token)
        }

        fn end(&self, index: usize) -> String {
            format!("nessa-{}-{index}-end", self.token)
        }

        pub(super) fn command(&self) -> String {
            let mut parts = vec![self.segment(0, "/usr/bin/printenv PATH")];
            for (offset, name) in self.valued.iter().enumerate() {
                parts.push(self.segment(1 + offset, &format!("/usr/bin/printenv {name}")));
            }
            let first = 1 + self.valued.len();
            for (offset, name) in self.credentials.iter().enumerate() {
                parts.push(self.segment(
                    first + offset,
                    &format!(
                        "/usr/bin/printenv {name} >/dev/null && /usr/bin/printf %s 1 || /usr/bin/printf %s 0"
                    ),
                ));
            }
            parts.join("; ")
        }

        fn segment(&self, index: usize, inner: &str) -> String {
            format!(
                "/usr/bin/printf %s {}; {inner}; /usr/bin/printf %s {}",
                self.begin(index),
                self.end(index)
            )
        }

        pub(super) fn read(&self, output: &str) -> Result<Answer, Failure> {
            let path = between(output, &self.begin(0), &self.end(0)).ok_or(Failure::Failed)?;
            let path = SearchPath::parse(path).map_err(|_| Failure::Failed)?;
            let mut values = BTreeMap::new();
            for (offset, name) in self.valued.iter().enumerate() {
                let Some(value) = between(output, &self.begin(1 + offset), &self.end(1 + offset))
                else {
                    continue;
                };
                if value.is_empty() {
                    continue;
                }
                if value.len() > VALUE_LIMIT || value.chars().any(char::is_control) {
                    tracing::warn!(
                        variable = name.as_str(),
                        "a login shell value was too long or held a control character and was left out"
                    );
                    continue;
                }
                values.insert(name.clone(), value.to_owned());
            }
            let first = 1 + self.valued.len();
            let credential_names = self
                .credentials
                .iter()
                .enumerate()
                .filter(|(offset, _)| {
                    between(
                        output,
                        &self.begin(first + offset),
                        &self.end(first + offset),
                    ) == Some("1")
                })
                .map(|(_, name)| name.clone())
                .collect();
            Ok(Answer {
                path,
                values,
                credential_names,
            })
        }
    }

    pub(super) fn between<'a>(output: &'a str, begin: &str, end: &str) -> Option<&'a str> {
        let opened = output.rfind(begin)? + begin.len();
        let rest = &output[opened..];
        Some(rest[..rest.find(end)?].trim())
    }

    pub(super) fn carried_environment() -> Vec<(&'static str, OsString)> {
        ["HOME", "USER", "LOGNAME"]
            .into_iter()
            .filter_map(|key| std::env::var_os(key).map(|value| (key, value)))
            .collect()
    }

    pub(super) fn account_shell() -> Option<PathBuf> {
        // SAFETY: getuid has no preconditions and is thread-safe.
        let uid = unsafe { libc::getuid() };
        // SAFETY: sysconf with _SC_GETPW_R_SIZE_MAX is thread-safe and read-only.
        let initial = match unsafe { libc::sysconf(libc::_SC_GETPW_R_SIZE_MAX) } {
            size if size > 0 => usize::try_from(size).unwrap_or(1024),
            _ => 1024,
        };
        let mut buffer = vec![0u8; initial.clamp(1024, 64 * 1024)];
        let mut pwd = std::mem::MaybeUninit::<libc::passwd>::uninit();
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        loop {
            // SAFETY: pwd, buffer, and result are valid writable allocations owned by this frame.
            let status = unsafe {
                libc::getpwuid_r(
                    uid,
                    pwd.as_mut_ptr(),
                    buffer.as_mut_ptr().cast::<libc::c_char>(),
                    buffer.len(),
                    &mut result,
                )
            };
            if status == 0 {
                break;
            }
            if status == libc::ERANGE && buffer.len() < 1024 * 1024 {
                buffer.resize(buffer.len() * 2, 0);
                continue;
            }
            return None;
        }
        if result.is_null() {
            return None;
        }
        // SAFETY: getpwuid_r succeeded with a non-null result pointing to pwd and buffer.
        let shell = unsafe { (*result).pw_shell };
        if shell.is_null() {
            return None;
        }
        Some(PathBuf::from(OsStr::from_bytes(
            // SAFETY: pw_shell is a non-null NUL-terminated string stored inside buffer.
            unsafe { CStr::from_ptr(shell) }.to_bytes(),
        )))
    }
}

pub fn account_shell() -> std::path::PathBuf {
    #[cfg(unix)]
    let from_account = unix::account_shell();
    #[cfg(not(unix))]
    let from_account: Option<std::path::PathBuf> = None;
    from_account
        .into_iter()
        .chain(std::env::var_os("SHELL").map(std::path::PathBuf::from))
        .find(|shell| shell.is_absolute() && shell.exists())
        .unwrap_or_else(|| std::path::PathBuf::from("/bin/sh"))
}

#[cfg(all(test, unix))]
#[path = "../../tests/account.rs"]
mod tests;
