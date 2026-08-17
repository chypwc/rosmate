use std::fmt;
use std::io::ErrorKind;
use std::path::Path;

use crate::domain::{PackageInfo, PackageInventory};
use crate::process::{CommandSpec, ProcessOutput, run};

fn parse_package_line(line: &str, workspace_root: &Path) -> Result<PackageInfo, ColconError> {
    let mut fields = line.split('\t');

    let name = fields.next().ok_or_else(|| malformed_record(line))?;

    let relative_path = fields.next().ok_or_else(|| malformed_record(line))?;
    let package_type = fields.next().ok_or_else(|| malformed_record(line))?;

    if fields.next().is_some() {
        return Err(malformed_record(line));
    }

    let package_type = package_type
        .strip_prefix('(')
        .ok_or_else(|| malformed_record(line))?
        .strip_suffix(')')
        .ok_or_else(|| malformed_record(line))?;

    Ok(PackageInfo {
        name: String::from(name),
        path: workspace_root.join(relative_path),
        package_type: String::from(package_type),
    })
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ColconError {
    Launch {
        kind: ErrorKind,
        message: String,
    },
    CommandFailed {
        exit_code: Option<i32>,
        stderr: Vec<u8>,
    },
    InvalidUtf8Output {
        message: String,
    },
    MalformedPackageRecord {
        line: String,
    },
}

impl fmt::Display for ColconError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Launch { message, .. } => {
                write!(formatter, "failed to start colcon: {message}")
            }
            Self::CommandFailed {
                exit_code: Some(exit_code),
                ..
            } => {
                write!(formatter, "colcon list failed with exit code {exit_code}")
            }
            Self::CommandFailed {
                exit_code: None, ..
            } => {
                write!(formatter, "colcon list terminated without an exit code")
            }
            Self::InvalidUtf8Output { message } => {
                write!(
                    formatter,
                    "colcon list output was not valid UTF-8: {message}"
                )
            }
            Self::MalformedPackageRecord { line } => {
                write!(formatter, "malformed colcon package record: {line:?}")
            }
        }
    }
}

impl std::error::Error for ColconError {}

fn malformed_record(line: &str) -> ColconError {
    ColconError::MalformedPackageRecord {
        line: String::from(line),
    }
}

fn parse_package_list(
    output: &str,
    workspace_root: &Path,
) -> Result<PackageInventory, ColconError> {
    let mut packages = Vec::new();

    for line in output.lines() {
        let package = parse_package_line(line, workspace_root)?;

        packages.push(package);
    }
    Ok(PackageInventory { packages })
}

fn package_list_command(workspace_root: &Path) -> CommandSpec {
    CommandSpec::new("colcon", &["list", "--base-paths", "src"]).current_dir(workspace_root)
}

fn list_packages_with_runner<F>(
    workspace_root: &Path,
    runner: F,
) -> Result<PackageInventory, ColconError>
where
    F: FnOnce(&CommandSpec) -> std::io::Result<ProcessOutput>,
{
    let spec = package_list_command(workspace_root);

    let output = runner(&spec).map_err(|error| ColconError::Launch {
        kind: error.kind(),
        message: error.to_string(),
    })?;

    if !output.success() {
        return Err(ColconError::CommandFailed {
            exit_code: output.exit_code(),
            stderr: output.stderr().to_vec(),
        });
    }

    let stdout =
        std::str::from_utf8(output.stdout()).map_err(|error| ColconError::InvalidUtf8Output {
            message: error.to_string(),
        })?;

    parse_package_list(stdout, workspace_root)
}

pub(crate) fn list_packages(workspace_root: &Path) -> Result<PackageInventory, ColconError> {
    list_packages_with_runner(workspace_root, run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn parses_a_colcon_package_record() {
        let workspace = Path::new("/workspace");
        let package = parse_package_line(
            "rosmate_core\tsrc/rosmate_core\t(ros.ament_cmake)",
            workspace,
        )
        .expect("the package record should parse");

        assert_eq!(
            package,
            PackageInfo {
                name: String::from("rosmate_core"),
                path: PathBuf::from("/workspace/src/rosmate_core"),
                package_type: String::from("ros.ament_cmake"),
            }
        );
    }

    #[test]
    fn rejects_a_malformed_colcon_package_record() {
        // This line has no tab-separated path and package-type fields
        let line = "rosmate_core src/rosmate_core";
        let workspace = Path::new("/workspace");

        let result = parse_package_line(line, workspace);

        assert_eq!(
            result,
            Err(ColconError::MalformedPackageRecord {
                line: String::from(line),
            })
        );
    }

    #[test]
    fn parses_a_colcon_package_list() {
        let output = concat!(
            "rosmate_core\tsrc/rosmate_core\t(ros.ament_cmake)\n",
            "rosmate_demo\tsrc/rosmate_demo\t(ros.ament_cmake)\n",
        );

        let workspace = Path::new("/workspace");

        let inventory =
            parse_package_list(output, workspace).expect("the package list should parse");

        assert_eq!(inventory.packages.len(), 2);

        assert_eq!(inventory.packages[0].name, "rosmate_core");

        assert_eq!(
            inventory.packages[0].path,
            PathBuf::from("/workspace/src/rosmate_core")
        );

        assert_eq!(inventory.packages[1].name, "rosmate_demo");
    }

    #[test]
    fn rejects_a_package_list_containing_a_malformed_record() {
        let malformed_line = "rosmate_demo src/rosmate_demo";

        let output =
            format!("rosmate_core\tsrc/rosmate_core\t(ros.ament_cmake)\n{malformed_line}\n");

        let workspace = Path::new("/workspace");
        let result = parse_package_list(&output, workspace);

        assert_eq!(
            result,
            Err(ColconError::MalformedPackageRecord {
                line: String::from(malformed_line),
            })
        );
    }

    #[test]
    fn constructs_the_colcon_package_list_command() {
        let workspace = Path::new("/workspace");
        let actual = package_list_command(workspace);
        let expected =
            CommandSpec::new("colcon", &["list", "--base-paths", "src"]).current_dir(workspace);

        assert_eq!(actual, expected);
    }

    #[test]
    fn formats_a_failed_colcon_command() {
        let error = ColconError::CommandFailed {
            exit_code: Some(7),
            stderr: b"original failure output".to_vec(),
        };

        assert_eq!(error.to_string(), "colcon list failed with exit code 7");
    }

    #[test]
    fn lists_packages_from_runner_output() {
        // Verifying list_packages_with_runner() without actually calling colcon.
        // Instead, it injects a fake runner that returns controlled output.
        let workspace = Path::new("/workspace");

        let fake_stdout = concat!(
            "rosmate_core\tsrc/rosmate_core\t(ros.ament_cmake)\n",
            "rosmate_demo\tsrc/rosmate_demo\t(ros.ament_cmake)\n",
        );

        let inventory = list_packages_with_runner(workspace, |spec| {
            // Did list_packages_with_runner ask the runner to execute the correct command?
            assert_eq!(spec, &package_list_command(workspace));

            // ignore actually executing colcon
            let fake_command = CommandSpec::new("printf", &["%s", fake_stdout]);
            run(&fake_command)
        })
        .expect("the fake package list should succeed");

        assert_eq!(inventory.packages.len(), 2);
        assert_eq!(inventory.packages[0].name, "rosmate_core");
        assert_eq!(inventory.packages[1].name, "rosmate_demo");
    }

    #[test]
    fn reports_when_colcon_cannot_be_launched() {
        // test launch-error conversion without starting any process.
        let workspace = Path::new("/workspace");

        let result = list_packages_with_runner(workspace, |_spec| {
            Err(std::io::Error::new(
                ErrorKind::NotFound,
                "colcon was not found",
            ))
        });

        assert_eq!(
            result,
            Err(ColconError::Launch {
                kind: ErrorKind::NotFound,
                message: String::from("colcon was not found"),
            })
        );
    }

    #[test]
    fn preserves_stderr_when_colcon_exits_with_failure() {
        let workspace = Path::new("/workspace");

        let result = list_packages_with_runner(workspace, |_spec| {
            let fake_command =
                CommandSpec::new("sh", &["-c", "printf original-colcon-error >&2; exit 9"]);
            run(&fake_command)
        });

        assert_eq!(
            result,
            Err(ColconError::CommandFailed {
                exit_code: Some(9),
                stderr: b"original-colcon-error".to_vec()
            })
        );
    }

    #[test]
    fn rejects_non_utf8_colcon_output() {
        // test a successful process that returns invalid UTF-8 on stdout
        let workspace = Path::new("/workspace");

        let result = list_packages_with_runner(workspace, |_spec| {
            // \377 is an octal byte escape understood by the shell’s printf
            // Octal 377 equals decimal 255, or hexadecimal 0xFF. 0xFF cannot appear by itself in valid UTF-8.
            let fake_command = CommandSpec::new("sh", &["-c", r"printf '\377'"]);

            run(&fake_command)
        });

        assert!(matches!(result, Err(ColconError::InvalidUtf8Output { .. })));
    }

    #[test]
    #[ignore = "requirers an external ROS workspace and colcon"]
    fn lists_packages_from_real_workspace() {
        let workspace = std::env::var_os("ROSMATE_TEST_WORKSPACE")
            .map(PathBuf::from)
            .expect("ROSMATE_TEST_WORKSPACE should contain a workspace path");

        let inventory =
            list_packages(&workspace).expect("the real colcon package list should succeed");

        println!("{inventory:#?}");

        assert_eq!(inventory.packages.len(), 2);
        assert_eq!(inventory.packages[0].name, "rosmate_core");
        assert_eq!(inventory.packages[1].name, "rosmate_demo");

        assert_eq!(
            inventory.packages[0].path,
            workspace.join("src").join("rosmate_core")
        );
    }
}
