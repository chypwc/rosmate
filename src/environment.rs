use crate::process::{CommandSpec, ProcessOutput};
use std::ffi::{OsStr, OsString};
use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RosEnvironment {
    Active {
        distro: String,
    },
    Installation {
        distro: String,
        setup_script: PathBuf,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PreparedRosEnvironment {
    Inherited {
        distro: String,
    },
    Captured {
        distro: String,
        variables: Vec<(String, String)>,
    },
}

impl PreparedRosEnvironment {
    pub(crate) fn distro(&self) -> &str {
        match self {
            Self::Inherited { distro } => distro.as_str(),
            Self::Captured { distro, .. } => distro.as_str(),
        }
    }
}

fn select_active_environment(active_distro: Option<&str>) -> Option<RosEnvironment> {
    active_distro.map(|distro| RosEnvironment::Active {
        distro: distro.to_owned(),
    })
}

#[derive(Debug, PartialEq, Eq)]
struct RosInstallation {
    distro: String,
    setup_script: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum EnvironmentError {
    NoInstallations,
    MultipleInstallations {
        distros: Vec<String>,
    },
    ReadInstallations {
        root: PathBuf,
        kind: io::ErrorKind,
    },
    InvalidEnvironmentEncoding,
    MalformedEnvironmentEntry {
        entry: String,
    },
    InvalidSetupScriptPath {
        path: PathBuf,
    },
    CaptureLaunch {
        kind: io::ErrorKind,
        message: String,
    },
    CaptureCommandFailed {
        exit_code: Option<i32>,
        stderr: Vec<u8>,
    },
    MissingCapturedDistro,
    CapturedDistroMismatch {
        expected: String,
        actual: String,
    },
    InvalidActiveDistroEncoding,
}

impl fmt::Display for EnvironmentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoInstallations => {
                write!(
                    formatter,
                    "no ROS installations were found and ROS_DISTRO is not set",
                )
            }
            Self::MultipleInstallations { distros } => {
                write!(
                    formatter,
                    "multiple ROS installations were found: {}",
                    distros.join(", ")
                )
            }
            Self::ReadInstallations { root, kind } => {
                write!(
                    formatter,
                    "could not read ROS installation root {}: {kind:?}",
                    root.display()
                )
            }
            Self::InvalidEnvironmentEncoding => {
                write!(formatter, "captured environment contains invalid UTF-8")
            }
            Self::MalformedEnvironmentEntry { entry } => {
                write!(
                    formatter,
                    "captured environment entry {entry:?} does not contain '='"
                )
            }
            Self::InvalidSetupScriptPath { path } => {
                write!(
                    formatter,
                    "ROS setup script path {} is not valid UTF-8",
                    path.display()
                )
            }
            Self::CaptureLaunch { message, .. } => {
                write!(
                    formatter,
                    "could not launch ROS environment capture: {message}"
                )
            }
            Self::CaptureCommandFailed { exit_code, .. } => match exit_code {
                Some(code) => {
                    write!(
                        formatter,
                        "ROS environment capture failed with exit code {code}"
                    )
                }
                None => {
                    write!(
                        formatter,
                        "ROS environment capture terminated without an exit code"
                    )
                }
            },
            Self::MissingCapturedDistro => {
                write!(formatter, "sourced ROS environment did not set ROS_DISTRO")
            }
            Self::CapturedDistroMismatch { expected, actual } => {
                write!(
                    formatter,
                    "sourced ROS_DISTRO {actual:?} does not match selected distribution {expected:?}"
                )
            }
            Self::InvalidActiveDistroEncoding => {
                write!(formatter, "ROS_DISTRO contains invalid UTF-8")
            }
        }
    }
}

impl std::error::Error for EnvironmentError {}

fn select_installed_environment(
    installation: &[RosInstallation],
) -> Result<RosEnvironment, EnvironmentError> {
    match installation {
        [] => Err(EnvironmentError::NoInstallations),
        [installation] => Ok(RosEnvironment::Installation {
            distro: installation.distro.clone(),
            setup_script: installation.setup_script.clone(),
        }),
        [_, _, ..] => {
            let distros = installation
                .iter()
                .map(|installation| installation.distro.clone())
                .collect();
            Err(EnvironmentError::MultipleInstallations { distros })
        }
    }
}

fn discover_installations(ros_root: &Path) -> Result<Vec<RosInstallation>, EnvironmentError> {
    let mut installations = Vec::new();

    let entries = fs::read_dir(ros_root).map_err(|error| EnvironmentError::ReadInstallations {
        root: ros_root.to_path_buf(),
        kind: error.kind(),
    })?;

    for entry_result in entries {
        let entry = entry_result.map_err(|error| EnvironmentError::ReadInstallations {
            root: ros_root.to_path_buf(),
            kind: error.kind(),
        })?;

        let setup_script = entry.path().join("setup.bash");

        if setup_script.is_file() {
            installations.push(RosInstallation {
                distro: entry.file_name().to_string_lossy().into_owned(),
                setup_script,
            });
        }
    }
    // Strings are compared lexicographically
    installations.sort_by(|left, right| left.distro.cmp(&right.distro));

    Ok(installations)
}

fn resolve_environment_from_root(
    active_distro: Option<&str>,
    ros_root: &Path,
) -> Result<RosEnvironment, EnvironmentError> {
    match select_active_environment(active_distro) {
        Some(environment) => Ok(environment),
        None => {
            let installations = discover_installations(ros_root)?;
            select_installed_environment(&installations)
        }
    }
}

// Parse env variables
fn parse_environment_output(output: &[u8]) -> Result<Vec<(String, String)>, EnvironmentError> {
    let text =
        std::str::from_utf8(output).map_err(|_| EnvironmentError::InvalidEnvironmentEncoding)?;

    let mut variables = Vec::new();

    for entry in text.split_terminator('\0') {
        let (name, value) =
            entry
                .split_once('=')
                .ok_or_else(|| EnvironmentError::MalformedEnvironmentEntry {
                    entry: entry.to_owned(),
                })?;
        variables.push((name.to_owned(), value.to_owned()));
    }
    Ok(variables)
}

fn environment_capture_command(setup_script: &Path) -> Result<CommandSpec, EnvironmentError> {
    let setup_script_text =
        setup_script
            .to_str()
            .ok_or_else(|| EnvironmentError::InvalidSetupScriptPath {
                path: setup_script.to_path_buf(),
            })?;

    Ok(CommandSpec::new(
        "bash",
        &["-c", "source \"$1\" && env -0", "_", setup_script_text],
    ))
}

fn capture_environment_with_runner<F>(
    setup_script: &Path,
    runner: F,
) -> Result<Vec<(String, String)>, EnvironmentError>
where
    F: FnOnce(&CommandSpec) -> io::Result<ProcessOutput>,
{
    // Construct the Bash command.
    let command = environment_capture_command(setup_script)?;

    // Invoke the injected runner exactly once. Convert a launch failure into CaptureLaunch
    let output = runner(&command).map_err(|error| EnvironmentError::CaptureLaunch {
        kind: error.kind(),
        message: error.to_string(),
    })?;

    // Check the child's exit status. Preserve stderr when the child fails.
    if !output.success() {
        return Err(EnvironmentError::CaptureCommandFailed {
            exit_code: output.exit_code(),
            stderr: output.stderr().to_vec(),
        });
    }

    // Parse stdout only after a successful exit
    parse_environment_output(output.stdout())
}

fn capture_environment(setup_script: &Path) -> Result<Vec<(String, String)>, EnvironmentError> {
    capture_environment_with_runner(setup_script, crate::process::run)
}

fn validate_captured_distro(
    expected_distro: &str,
    variables: &[(String, String)],
) -> Result<(), EnvironmentError> {
    for (name, value) in variables {
        if name.as_str() == "ROS_DISTRO" {
            if value.as_str() == expected_distro {
                return Ok(());
            }
            return Err(EnvironmentError::CapturedDistroMismatch {
                expected: expected_distro.to_owned(),
                actual: value.to_owned(),
            });
        }
    }

    Err(EnvironmentError::MissingCapturedDistro)
}

fn capture_validated_environment(
    expected_distro: &str,
    setup_script: &Path,
) -> Result<Vec<(String, String)>, EnvironmentError> {
    let variables = capture_environment(setup_script)?;

    validate_captured_distro(expected_distro, &variables)?;

    Ok(variables)
}

fn prepare_environment(
    environment: RosEnvironment,
) -> Result<PreparedRosEnvironment, EnvironmentError> {
    match environment {
        RosEnvironment::Active { distro } => Ok(PreparedRosEnvironment::Inherited { distro }),
        RosEnvironment::Installation {
            distro,
            setup_script,
        } => {
            let variables = capture_validated_environment(&distro, &setup_script)?;
            Ok(PreparedRosEnvironment::Captured { distro, variables })
        }
    }
}

fn resolve_and_prepare_environment(
    active_distro: Option<&str>,
    ros_root: &Path,
) -> Result<PreparedRosEnvironment, EnvironmentError> {
    let selected = resolve_environment_from_root(active_distro, ros_root)?;

    prepare_environment(selected)
}

fn decode_active_distro(value: Option<OsString>) -> Result<Option<String>, EnvironmentError> {
    match value {
        None => Ok(None),
        Some(value) => match value.into_string() {
            Ok(distro) => Ok(Some(distro)),
            Err(_) => Err(EnvironmentError::InvalidActiveDistroEncoding),
        },
    }
}

pub(crate) fn resolve_ros_environment() -> Result<PreparedRosEnvironment, EnvironmentError> {
    let active_distro = decode_active_distro(std::env::var_os("ROS_DISTRO"))?;

    resolve_and_prepare_environment(active_distro.as_deref(), Path::new("/opt/ros"))
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the upcoming colcon build workflow")
)]
pub(crate) fn apply_prepared_environment(
    environment: &PreparedRosEnvironment,
    command: CommandSpec,
) -> CommandSpec {
    match environment {
        PreparedRosEnvironment::Inherited { .. } => command,
        PreparedRosEnvironment::Captured { variables, .. } => {
            command.replace_environment(variables)
        }
    }
}

/*
COLCON_PREFIX_PATH
    = "/workspace/install:/opt/ros/jazzy"
                ↓
std::env::split_paths
                ↓
[
    PathBuf("/workspace/install"),
    PathBuf("/opt/ros/jazzy"),
]
*/
fn parse_prefix_paths(value: Option<&OsStr>) -> Vec<PathBuf> {
    match value {
        Some(value) => std::env::split_paths(value).collect(),
        None => Vec::new(),
    }
}

fn identify_overlay_paths(distro: &str, ros_root: &Path, prefix_paths: &[PathBuf]) -> Vec<PathBuf> {
    let base_prefix = ros_root.join(distro);
    let mut overlays = Vec::new();

    for path in prefix_paths {
        if path != &base_prefix {
            overlays.push(path.clone());
        }
    }
    overlays
}

fn captured_colcon_prefix_path(variables: &[(String, String)]) -> Option<&str> {
    for (name, value) in variables {
        if name.as_str() == "COLCON_PREFIX_PATH" {
            return Some(value.as_str());
        }
    }
    None
}

fn prepared_overlay_paths(
    environment: &PreparedRosEnvironment,
    inherited_prefix_value: Option<&OsStr>,
    ros_root: &Path,
) -> Vec<PathBuf> {
    match environment {
        PreparedRosEnvironment::Inherited { distro } => {
            let prefix_paths = parse_prefix_paths(inherited_prefix_value);
            identify_overlay_paths(distro, ros_root, &prefix_paths)
        }
        PreparedRosEnvironment::Captured { distro, variables } => {
            let prefix_value = captured_colcon_prefix_path(variables).map(OsStr::new);
            let prefix_paths = parse_prefix_paths(prefix_value);

            identify_overlay_paths(distro, ros_root, &prefix_paths)
        }
    }
}

pub(crate) fn resolved_overlay_paths(environment: &PreparedRosEnvironment) -> Vec<PathBuf> {
    let inherited_prefix_value = std::env::var_os("COLCON_PREFIX_PATH");

    prepared_overlay_paths(
        environment,
        inherited_prefix_value.as_deref(),
        Path::new("/opt/ros"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_an_active_ros_environment() {
        assert_eq!(
            select_active_environment(Some("jazzy")),
            Some(RosEnvironment::Active {
                distro: String::from("jazzy")
            })
        )
    }

    #[test]
    fn returns_none_when_no_ros_environment_is_active() {
        assert_eq!(select_active_environment(None), None);
    }

    #[test]
    fn selects_the_only_installed_ros_distribution() {
        let installations = RosInstallation {
            distro: String::from("jazzy"),
            setup_script: PathBuf::from("/opt/ros/jazzy/setup.bash"),
        };

        assert_eq!(
            select_installed_environment(&[installations]),
            Ok(RosEnvironment::Installation {
                distro: String::from("jazzy"),
                setup_script: PathBuf::from("/opt/ros/jazzy/setup.bash")
            })
        )
    }

    #[test]
    fn rejects_when_no_ros_installation_exists() {
        assert_eq!(
            select_installed_environment(&[]),
            Err(EnvironmentError::NoInstallations)
        );
    }

    #[test]
    fn rejects_multiple_ros_installations() {
        let installations = [
            RosInstallation {
                distro: String::from("humble"),
                setup_script: PathBuf::from("/opt/ros/humble/setup.bash"),
            },
            RosInstallation {
                distro: String::from("jazzy"),
                setup_script: PathBuf::from("/opt/ros/jazzy/setup.bash"),
            },
        ];

        assert_eq!(
            select_installed_environment(&installations),
            Err(EnvironmentError::MultipleInstallations {
                distros: vec![String::from("humble"), String::from("jazzy"),],
            })
        );
    }

    #[test]
    fn discovers_an_installed_ros_distribution() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let ros_root = temporary_directory.path();
        let distro_directory = ros_root.join("jazzy");
        let setup_script = distro_directory.join("setup.bash");

        fs::create_dir_all(&distro_directory).expect("the fake ROS installation should be created");
        fs::write(&setup_script, "").expect("the fake setup script should be created");

        let installations =
            discover_installations(ros_root).expect("installation discovery should succeed");

        assert_eq!(
            installations,
            vec![RosInstallation {
                distro: String::from("jazzy"),
                setup_script,
            }]
        );
    }

    #[test]
    fn discovers_installations_in_sorted_order_and_ignores_unrelated_directories() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let ros_root = temporary_directory.path();

        let rolling_setup = ros_root.join("rolling/setup.bash");
        let humble_setup = ros_root.join("humble/setup.bash");

        fs::create_dir_all(rolling_setup.parent().unwrap())
            .expect("the rolling directory should be created");
        fs::create_dir_all(humble_setup.parent().unwrap())
            .expect("the humble directory should be created");
        fs::create_dir_all(ros_root.join("unrelated"))
            .expect("the unrelated directory should be created");

        fs::write(&rolling_setup, "").expect("the rolling setup script should be created");
        fs::write(&humble_setup, "").expect("the humble setup script should be created");

        let installations =
            discover_installations(ros_root).expect("installation discovery should succeed");

        assert_eq!(
            installations,
            vec![
                RosInstallation {
                    distro: String::from("humble"),
                    setup_script: humble_setup,
                },
                RosInstallation {
                    distro: String::from("rolling"),
                    setup_script: rolling_setup,
                },
            ]
        );
    }

    #[test]
    fn returns_no_installations_for_an_empty_ros_root() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");

        let installations = discover_installations(temporary_directory.path())
            .expect("reading an empty ROS root should succeed");

        assert_eq!(installations, Vec::<RosInstallation>::new());
    }

    #[test]
    fn reports_an_error_when_the_ros_root_is_missing() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");

        // join only constructs a new path value, it dos not create the corresponding directory
        let missing_root = temporary_directory.path().join("missing");

        let error = discover_installations(&missing_root)
            .expect_err("a missing ROS root should fail discovery");

        assert_eq!(
            error,
            EnvironmentError::ReadInstallations {
                root: missing_root,
                kind: io::ErrorKind::NotFound,
            }
        );
    }

    #[test]
    fn formats_environment_errors() {
        let cases = [
            (
                EnvironmentError::NoInstallations,
                "no ROS installations were found and ROS_DISTRO is not set",
            ),
            (
                EnvironmentError::MultipleInstallations {
                    distros: vec![String::from("humble"), String::from("jazzy")],
                },
                "multiple ROS installations were found: humble, jazzy",
            ),
            (
                EnvironmentError::ReadInstallations {
                    root: PathBuf::from("/opt/ros"),
                    kind: io::ErrorKind::NotFound,
                },
                "could not read ROS installation root /opt/ros: NotFound",
            ),
        ];

        for (error, expected_message) in cases {
            assert_eq!(error.to_string(), expected_message);
        }
    }

    #[test]
    fn active_environment_does_not_require_a_readable_ros_root() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let missing_root = temporary_directory.path().join("missing");

        assert_eq!(
            resolve_environment_from_root(Some("jazzy"), &missing_root),
            Ok(RosEnvironment::Active {
                distro: String::from("jazzy"),
            })
        );
    }

    #[test]
    fn discovers_the_only_installation_when_no_environment_is_active() {
        // test the fallback path end to end: with no active distro,
        // the coordinator should discover and select the only installation.
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let ros_root = temporary_directory.path();
        let setup_script = ros_root.join("jazzy/setup.bash");

        fs::create_dir_all(
            setup_script
                .parent()
                .expect("the setup script should have a parent"),
        )
        .expect("the fake ROS installation should be created");

        fs::write(&setup_script, "").expect("the fake setup script should be created");

        assert_eq!(
            resolve_environment_from_root(None, ros_root),
            Ok(RosEnvironment::Installation {
                distro: String::from("jazzy"),
                setup_script,
            })
        );
    }

    #[test]
    fn rejects_an_empty_ros_root_when_no_environment_is_active() {
        // When no environment is active and discovery finds nothing,
        // the coordinator should return the typed selection error.
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");

        assert_eq!(
            resolve_environment_from_root(None, temporary_directory.path()),
            Err(EnvironmentError::NoInstallations)
        );
    }

    #[test]
    fn rejects_multiple_discovered_installations() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let ros_root = temporary_directory.path();

        let jazzy_setup = ros_root.join("jazzy/setup.bash");
        let humble_setup = ros_root.join("humble/setup.bash");

        fs::create_dir_all(
            jazzy_setup
                .parent()
                .expect("the Jazzy setup script should have a parent"),
        )
        .expect("the Jazzy directory should be created");

        fs::create_dir_all(
            humble_setup
                .parent()
                .expect("the Humble setup script should have a parent"),
        )
        .expect("the Humble directory should be created");

        fs::write(jazzy_setup, "").expect("the Jazzy setup script should be created");
        fs::write(humble_setup, "").expect("the Humble setup script should be created");

        assert_eq!(
            resolve_environment_from_root(None, ros_root),
            Err(EnvironmentError::MultipleInstallations {
                distros: vec![String::from("humble"), String::from("jazzy")],
            })
        );
    }

    #[test]
    fn parses_null_separated_environment_output() {
        let output = b"PATH=/opt/ros/jazzy/bin:/usr/bin\0\
ROS_DISTRO=jazzy\0\
VALUE=contains=equals\0";

        assert_eq!(
            parse_environment_output(output),
            Ok(vec![
                (
                    String::from("PATH"),
                    String::from("/opt/ros/jazzy/bin:/usr/bin"),
                ),
                (String::from("ROS_DISTRO"), String::from("jazzy"),),
                (String::from("VALUE"), String::from("contains=equals"),),
            ])
        );
    }

    #[test]
    fn rejects_an_environment_entry_without_an_equals_sign() {
        assert_eq!(
            parse_environment_output(b"ROS_DISTRO=jazzy\0malformed\0"),
            Err(EnvironmentError::MalformedEnvironmentEntry {
                entry: String::from("malformed"),
            })
        );
    }

    #[test]
    fn rejects_non_utf8_environment_output() {
        assert_eq!(
            parse_environment_output(b"ROS_DISTRO=\xFF\0"),
            Err(EnvironmentError::InvalidEnvironmentEncoding)
        );
    }

    #[test]
    fn constructs_the_environment_capture_command() {
        let setup_script = Path::new("/opt/ros/jazzy/setup.bash");
        let command = environment_capture_command(setup_script)
            .expect("the setup-script path should be valid UTF-8");

        assert_eq!(
            command,
            CommandSpec::new(
                "bash",
                &[
                    "-c",
                    "source \"$1\" && env -0",
                    "_",
                    "/opt/ros/jazzy/setup.bash",
                ]
            )
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_non_utf8_setup_script_path() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        // \xFF introduces an invalid UTF-8 byte.
        let setup_script = PathBuf::from(OsString::from_vec(b"/opt/ros/\xFF/setup.bash".to_vec()));

        assert_eq!(
            environment_capture_command(&setup_script),
            Err(EnvironmentError::InvalidSetupScriptPath { path: setup_script })
        );
    }

    #[test]
    fn captures_and_parses_the_sourced_environment() {
        let setup_script = Path::new("/opt/ros/jazzy/setup.bash");

        let variables = capture_environment_with_runner(setup_script, |command| {
            assert_eq!(
                command,
                &environment_capture_command(setup_script)
                    .expect("the capture command should be constructed")
            );

            let fake_command = CommandSpec::new(
                "sh",
                &[
                    "-c",
                    r"printf 'ROS_DISTRO=jazzy\000PATH=/opt/ros/jazzy/bin\000'",
                ],
            );

            crate::process::run(&fake_command)
        })
        .expect("environment capture should succeed");

        assert_eq!(
            variables,
            vec![
                (String::from("ROS_DISTRO"), String::from("jazzy")),
                (String::from("PATH"), String::from("/opt/ros/jazzy/bin"),),
            ]
        );
    }

    #[test]
    fn reports_when_environment_capture_cannot_be_launched() {
        let setup_script = Path::new("/opt/ros/jazzy/setup.bash");

        let result = capture_environment_with_runner(setup_script, |_command| {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                "bash was not found",
            ))
        });

        assert_eq!(
            result,
            Err(EnvironmentError::CaptureLaunch {
                kind: io::ErrorKind::NotFound,
                message: String::from("bash was not found"),
            })
        );
    }

    #[test]
    fn preserves_stderr_when_environment_capture_fails() {
        let setup_script = Path::new("/opt/ros/jazzy/setup.bash");

        let result = capture_environment_with_runner(setup_script, |_command| {
            let fake_command =
                CommandSpec::new("sh", &["-c", "printf original-setup-error >&2; exit 9"]);

            crate::process::run(&fake_command)
        });

        assert_eq!(
            result,
            Err(EnvironmentError::CaptureCommandFailed {
                exit_code: Some(9),
                stderr: b"original-setup-error".to_vec(),
            })
        );
    }

    #[test]
    fn sources_a_setup_script_without_mutating_the_parent_environment() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let setup_script = temporary_directory.path().join("setup.bash");

        fs::write(
            &setup_script,
            "export ROSMATE_CAPTURE_TEST_VALUE='captured value'\n",
        )
        .expect("the fake setup script should be created");

        let parent_value_before = std::env::var_os("ROSMATE_CAPTURE_TEST_VALUE");

        let variables =
            capture_environment(&setup_script).expect("the fake environment should be captured");

        assert!(variables.contains(&(
            String::from("ROSMATE_CAPTURE_TEST_VALUE"),
            String::from("captured value"),
        )));

        // The test takes a snapshot of one parent-process environment variable before starting Bash,
        // then checks that the value is identical afterward.
        // The command in child process should not affect parent environment variables
        assert_eq!(
            std::env::var_os("ROSMATE_CAPTURE_TEST_VALUE"),
            parent_value_before
        );
    }

    #[test]
    fn accepts_the_expected_captured_ros_distro() {
        let variables = vec![
            (String::from("PATH"), String::from("/opt/ros/jazzy/bin")),
            (String::from("ROS_DISTRO"), String::from("jazzy")),
        ];

        assert_eq!(validate_captured_distro("jazzy", &variables), Ok(()));
    }

    #[test]
    fn rejects_a_captured_environment_without_ros_distro() {
        let variables = vec![(String::from("PATH"), String::from("/usr/bin"))];

        assert_eq!(
            validate_captured_distro("jazzy", &variables),
            Err(EnvironmentError::MissingCapturedDistro)
        );
    }

    #[test]
    fn rejects_a_captured_ros_distro_that_does_not_match() {
        let variables = vec![(String::from("ROS_DISTRO"), String::from("humble"))];

        assert_eq!(
            validate_captured_distro("jazzy", &variables),
            Err(EnvironmentError::CapturedDistroMismatch {
                expected: String::from("jazzy"),
                actual: String::from("humble"),
            })
        );
    }

    #[test]
    fn captures_an_environment_with_the_expected_distro() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let setup_script = temporary_directory.path().join("setup.bash");

        fs::write(
            &setup_script,
            concat!(
                "export ROS_DISTRO='jazzy'\n",
                "export AMENT_PREFIX_PATH='/opt/ros/jazzy'\n",
            ),
        )
        .expect("the fake setup script should be created");

        let variables = capture_validated_environment("jazzy", &setup_script)
            .expect("the captured distro should match");

        assert!(variables.contains(&(String::from("ROS_DISTRO"), String::from("jazzy"),)));

        assert!(variables.contains(&(
            String::from("AMENT_PREFIX_PATH"),
            String::from("/opt/ros/jazzy"),
        )));
    }

    #[test]
    fn rejects_a_sourced_environment_with_the_wrong_distro() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let setup_script = temporary_directory.path().join("setup.bash");

        fs::write(&setup_script, "export ROS_DISTRO='humble'\n")
            .expect("the fake setup script should be created");

        assert_eq!(
            capture_validated_environment("jazzy", &setup_script),
            Err(EnvironmentError::CapturedDistroMismatch {
                expected: String::from("jazzy"),
                actual: String::from("humble"),
            })
        );
    }

    #[test]
    fn prepares_an_active_environment_by_inheritance() {
        let selected = RosEnvironment::Active {
            distro: String::from("jazzy"),
        };

        assert_eq!(
            prepare_environment(selected),
            Ok(PreparedRosEnvironment::Inherited {
                distro: String::from("jazzy"),
            })
        );
    }

    #[test]
    fn prepares_an_installed_environment_with_captured_variables() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let setup_script = temporary_directory.path().join("setup.bash");

        fs::write(
            &setup_script,
            concat!(
                "export ROS_DISTRO='jazzy'\n",
                "export AMENT_PREFIX_PATH='/opt/ros/jazzy'\n",
            ),
        )
        .expect("the fake setup script should be created");

        let selected = RosEnvironment::Installation {
            distro: String::from("jazzy"),
            setup_script,
        };

        let prepared =
            prepare_environment(selected).expect("environment preparation should succeed");

        match prepared {
            PreparedRosEnvironment::Captured { distro, variables } => {
                assert_eq!(distro, "jazzy");
                assert!(variables.contains(&(String::from("ROS_DISTRO"), String::from("jazzy"),)));
                assert!(variables.contains(&(
                    String::from("AMENT_PREFIX_PATH"),
                    String::from("/opt/ros/jazzy"),
                )));
            }
            PreparedRosEnvironment::Inherited { .. } => {
                panic!("an installed environment should be captured");
            }
        }
    }

    #[test]
    fn resolves_and_prepares_an_active_environment_without_installation_discovery() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let missing_root = temporary_directory.path().join("missing");

        assert_eq!(
            resolve_and_prepare_environment(Some("jazzy"), &missing_root,),
            Ok(PreparedRosEnvironment::Inherited {
                distro: String::from("jazzy"),
            })
        );
    }

    #[test]
    fn discovers_and_prepares_an_installed_environment() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let ros_root = temporary_directory.path();
        let setup_script = ros_root.join("jazzy/setup.bash");

        fs::create_dir_all(
            setup_script
                .parent()
                .expect("the setup script should have a parent"),
        )
        .expect("the fake installation directory should be created");

        fs::write(
            &setup_script,
            concat!(
                "export ROS_DISTRO='jazzy'\n",
                "export AMENT_PREFIX_PATH='/opt/ros/jazzy'\n",
            ),
        )
        .expect("the fake setup script should be created");

        let prepared = resolve_and_prepare_environment(None, ros_root)
            .expect("the installed environment should be prepared");

        match prepared {
            PreparedRosEnvironment::Captured { distro, variables } => {
                assert_eq!(distro, "jazzy");
                assert!(variables.contains(&(String::from("ROS_DISTRO"), String::from("jazzy"),)));
                assert!(variables.contains(&(
                    String::from("AMENT_PREFIX_PATH"),
                    String::from("/opt/ros/jazzy"),
                )));
            }
            PreparedRosEnvironment::Inherited { .. } => {
                panic!("an installed environment should be captured");
            }
        }
    }

    #[test]
    fn decodes_an_unset_active_distro() {
        assert_eq!(decode_active_distro(None), Ok(None));
    }

    #[test]
    fn decodes_a_valid_active_distro() {
        assert_eq!(
            decode_active_distro(Some(OsString::from("jazzy"))),
            Ok(Some(String::from("jazzy")))
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_non_utf8_active_distro() {
        use std::os::unix::ffi::OsStringExt;

        let value = OsString::from_vec(vec![0xFF]);

        assert_eq!(
            decode_active_distro(Some(value)),
            Err(EnvironmentError::InvalidActiveDistroEncoding)
        );
    }

    #[test]
    fn leaves_a_command_unchanged_for_an_inherited_environment() {
        let environment = PreparedRosEnvironment::Inherited {
            distro: String::from("jazzy"),
        };

        let command = CommandSpec::new("colcon", &["build", "--base-paths", "src"]);

        let actual = apply_prepared_environment(&environment, command);

        let expected = CommandSpec::new("colcon", &["build", "--base-paths", "src"]);

        assert_eq!(actual, expected);
    }

    #[test]
    fn applies_captured_variables_to_a_command() {
        let variables = vec![
            (String::from("ROS_DISTRO"), String::from("jazzy")),
            (
                String::from("AMENT_PREFIX_PATH"),
                String::from("/opt/ros/jazzy"),
            ),
        ];

        let environment = PreparedRosEnvironment::Captured {
            distro: String::from("jazzy"),
            variables: variables.clone(),
        };

        let command = CommandSpec::new("colcon", &["build", "--base-paths", "src"]);

        let actual = apply_prepared_environment(&environment, command);

        let expected = CommandSpec::new("colcon", &["build", "--base-paths", "src"])
            .replace_environment(&variables);

        assert_eq!(actual, expected);
    }

    #[test]
    fn parses_no_prefix_paths_when_the_variable_is_unset() {
        assert_eq!(parse_prefix_paths(None), Vec::<PathBuf>::new());
    }

    #[test]
    fn parses_multiple_colcon_prefix_paths() {
        let value =
            std::env::join_paths([Path::new("/workspace/install"), Path::new("/opt/ros/jazzy")])
                .expect("the prefix paths should be joined");

        assert_eq!(
            parse_prefix_paths(Some(value.as_os_str())),
            vec![
                PathBuf::from("/workspace/install"),
                PathBuf::from("/opt/ros/jazzy"),
            ]
        );
    }

    #[test]
    fn identifies_no_overlays_for_a_base_only_prefix_chain() {
        let prefixes = vec![PathBuf::from("/opt/ros/jazzy")];

        assert_eq!(
            identify_overlay_paths("jazzy", Path::new("/opt/ros"), &prefixes,),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn identifies_a_workspace_overlay_above_the_base_installation() {
        let prefixes = vec![
            PathBuf::from("/workspace/install"),
            PathBuf::from("/opt/ros/jazzy"),
        ];

        assert_eq!(
            identify_overlay_paths("jazzy", Path::new("/opt/ros"), &prefixes,),
            vec![PathBuf::from("/workspace/install")]
        );
    }

    #[test]
    fn finds_colcon_prefix_path_in_captured_variables() {
        let variables = vec![
            (String::from("ROS_DISTRO"), String::from("jazzy")),
            (
                String::from("COLCON_PREFIX_PATH"),
                String::from("/workspace/install:/opt/ros/jazzy"),
            ),
        ];

        assert_eq!(
            captured_colcon_prefix_path(&variables),
            Some("/workspace/install:/opt/ros/jazzy")
        );
    }

    #[test]
    fn returns_none_when_captured_colcon_prefix_path_is_absent() {
        let variables = vec![(String::from("ROS_DISTRO"), String::from("jazzy"))];

        assert_eq!(captured_colcon_prefix_path(&variables), None);
    }

    #[test]
    fn reports_overlays_from_an_inherited_environment() {
        let environment = PreparedRosEnvironment::Inherited {
            distro: String::from("jazzy"),
        };

        let prefix_value =
            std::env::join_paths([Path::new("/workspace/install"), Path::new("/opt/ros/jazzy")])
                .expect("the prefix paths should be joined");

        assert_eq!(
            prepared_overlay_paths(
                &environment,
                Some(prefix_value.as_os_str()),
                Path::new("/opt/ros"),
            ),
            vec![PathBuf::from("/workspace/install")]
        );
    }

    #[test]
    fn reports_overlays_from_captured_variables() {
        let captured_prefix_value = std::env::join_paths([
            Path::new("/captured_workspace/install"),
            Path::new("/opt/ros/jazzy"),
        ])
        .expect("the captured prefix paths should be joined")
        .into_string()
        .expect("the captured prefix value should be valid UTF-8");

        let environment = PreparedRosEnvironment::Captured {
            distro: String::from("jazzy"),
            variables: vec![(String::from("COLCON_PREFIX_PATH"), captured_prefix_value)],
        };

        let stale_inherited_value = std::env::join_paths([
            Path::new("/stale_workspace/install"),
            Path::new("/opt/ros/jazzy"),
        ])
        .expect("the inherited prefix paths should be joined");

        assert_eq!(
            prepared_overlay_paths(
                &environment,
                Some(stale_inherited_value.as_os_str()),
                Path::new("/opt/ros"),
            ),
            vec![PathBuf::from("/captured_workspace/install",)]
        );
    }

    #[test]
    fn exposes_the_prepared_environment_distro() {
        let cases = [
            (
                PreparedRosEnvironment::Inherited {
                    distro: String::from("jazzy"),
                },
                "jazzy",
            ),
            (
                PreparedRosEnvironment::Captured {
                    distro: String::from("humble"),
                    variables: Vec::new(),
                },
                "humble",
            ),
        ];

        for (environment, expected_distro) in cases {
            assert_eq!(environment.distro(), expected_distro);
        }
    }
}
