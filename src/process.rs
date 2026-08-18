use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CommandSpec {
    program: String,
    arguments: Vec<String>,
    working_directory: Option<PathBuf>,
    environment: Vec<(String, String)>,
    output_mode: OutputMode,
    clear_environment: bool,
}

impl CommandSpec {
    pub(crate) fn new(program: &str, arguments: &[&str]) -> Self {
        Self {
            program: String::from(program),
            arguments: arguments
                .iter()
                .map(|argument| String::from(*argument))
                .collect(),
            working_directory: None,
            environment: Vec::new(),
            output_mode: OutputMode::Captured,
            clear_environment: false,
        }
    }

    pub(crate) fn current_dir(mut self, directory: &Path) -> Self {
        self.working_directory = Some(directory.to_path_buf());
        self
    }

    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the upcoming colcon build workflow")
    )]
    fn env(mut self, key: &str, value: &str) -> Self {
        self.environment
            .push((String::from(key), String::from(value)));
        self
    }

    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the upcoming verbose workflow")
    )]
    fn stream_output(mut self) -> Self {
        self.output_mode = OutputMode::Streamed;
        self
    }

    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the upcoming colcon build workflow")
    )]
    pub(crate) fn replace_environment(mut self, variables: &[(String, String)]) -> Self {
        self.clear_environment = true;
        self.environment = variables.to_vec();
        self
    }
}

#[derive(Debug)]
pub(crate) struct ProcessOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "reported by an upcoming command workflow")
    )]
    duration: Duration,
}

impl ProcessOutput {
    pub(crate) fn success(&self) -> bool {
        self.status.success()
    }

    pub(crate) fn exit_code(&self) -> Option<i32> {
        self.status.code()
    }

    pub(crate) fn stdout(&self) -> &[u8] {
        &self.stdout
    }

    pub(crate) fn stderr(&self) -> &[u8] {
        &self.stderr
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputMode {
    Captured,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "selected by the upcoming verbose workflow")
    )]
    Streamed,
}

pub(crate) fn run(spec: &CommandSpec) -> io::Result<ProcessOutput> {
    let mut command = Command::new(&spec.program);
    command.args(&spec.arguments);

    if let Some(directory) = &spec.working_directory {
        command.current_dir(directory);
    }

    if spec.clear_environment {
        command.env_clear();
    }

    for (key, value) in &spec.environment {
        command.env(key, value);
    }

    let started_at = Instant::now();

    let (status, stdout, stderr) = match spec.output_mode {
        OutputMode::Captured => {
            let output = command.output()?;

            (output.status, output.stdout, output.stderr)
        }
        OutputMode::Streamed => {
            let status = command.status()?;

            (status, Vec::new(), Vec::new())
        }
    };

    let duration = started_at.elapsed();

    Ok(ProcessOutput {
        status,
        stdout,
        stderr,
        duration,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;

    #[test]
    fn captures_successful_child_process_output() {
        let spec = CommandSpec::new("sh", &["-c", "printf rosmate"]);
        let output = run(&spec).expect("the child process should start");

        assert!(output.success());
        assert_eq!(output.exit_code(), Some(0));
        assert_eq!(output.stdout(), b"rosmate");
        assert!(output.stderr().is_empty());
    }

    #[test]
    fn captures_failed_child_process_output() {
        let spec = CommandSpec::new(
            "sh",
            &[
                "-c",
                "printf original-stdout; printf original-stderr >&2; exit 7",
            ],
        );
        let output = run(&spec).expect("the child process should start");

        assert!(!output.success());
        assert_eq!(output.exit_code(), Some(7));
        assert_eq!(output.stdout(), b"original-stdout");
        assert_eq!(output.stderr(), b"original-stderr");
    }

    #[test]
    fn reports_a_missing_executable() {
        let spec = CommandSpec::new("rosmate-command-that-does-not-exist", &[]);
        let error = run(&spec).expect_err("a missing executable should fail to start");

        assert_eq!(error.kind(), ErrorKind::NotFound);
    }

    #[test]
    fn runs_in_the_configured_working_directory() {
        let directory = tempfile::tempdir().expect("a temporary directory should be created");

        let spec = CommandSpec::new("sh", &["-c", "pwd"]).current_dir(directory.path());

        let output = run(&spec).expect("the child process should start");

        let printed_directory =
            std::str::from_utf8(output.stdout()).expect("pwd output should be valid UTF-8");

        assert!(output.status.success());
        assert_eq!(Path::new(printed_directory.trim_end()), directory.path());
        assert!(output.duration > Duration::ZERO);
    }

    #[test]
    fn applies_environment_to_the_child_process() {
        let spec = CommandSpec::new("sh", &["-c", "printf %s \"$ROSMATE_PROCESS_TEST_VALUE\""])
            .env("ROSMATE_PROCESS_TEST_VALUE", "configured");

        let output = run(&spec).expect("the child process should start");

        assert!(output.success());
        assert_eq!(output.stdout(), b"configured");
        assert!(output.stderr().is_empty());
        assert!(output.duration > Duration::ZERO);
    }

    #[test]
    fn streamed_mode_does_not_capture_output() {
        let spec = CommandSpec::new("sh", &["-c", "printf streamed-output"]).stream_output();
        let output = run(&spec).expect("the child process should start");

        assert!(output.success());
        assert!(output.stdout().is_empty());
        assert!(output.stderr().is_empty());
    }

    #[test]
    fn passes_arguments_without_shell_interpretation() {
        // Rosmate must pass arguments directly to programs, not combine them into a shell command string
        let argument = "value with spaces; $HOME";

        let spec = CommandSpec::new("printf", &["%s", argument]);

        let output = run(&spec).expect("the child process should start");

        assert!(output.success());
        assert_eq!(output.stdout(), argument.as_bytes());
        assert!(output.stderr().is_empty());
    }

    #[test]
    fn replaces_the_child_environment() {
        let variables = vec![(
            String::from("ROSMATE_REPLACEMENT_TEST"),
            String::from("configured"),
        )];

        let spec = CommandSpec::new("/usr/bin/env", &[]).replace_environment(&variables);

        let output = run(&spec).expect("the environment command should run");

        assert!(output.success());
        assert_eq!(output.stdout(), b"ROSMATE_REPLACEMENT_TEST=configured\n");
    }
}
