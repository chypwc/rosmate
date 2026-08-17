use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WorkspaceError {
    NotFound { start: PathBuf },
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { start } => {
                write!(
                    formatter,
                    "could not find a ROS 2 workspace from {}",
                    start.display()
                )
            }
        }
    }
}

impl std::error::Error for WorkspaceError {}

pub(crate) fn find_workspace_root(start: &Path) -> Result<PathBuf, WorkspaceError> {
    for ancestor in start.ancestors() {
        let source_directory = ancestor.join("src");
        let package_manifest = ancestor.join("package.xml");

        if source_directory.is_dir() && !package_manifest.is_file() {
            return Ok(ancestor.to_path_buf());
        }
    }

    Err(WorkspaceError::NotFound {
        start: start.to_path_buf(),
    })
}

pub(crate) fn find_package_root(start: &Path, workspace_root: &Path) -> Option<PathBuf> {
    for ancestor in start.ancestors() {
        // break if it's outside workspace
        if !ancestor.starts_with(workspace_root) {
            break;
        }

        if ancestor.join("package.xml").is_file() {
            return Some(ancestor.to_path_buf());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn find_workspace_from_inside_a_package() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");

        let workspace = temporary_directory.path().join("robot_ws");
        let package = workspace.join("src").join("navigation");
        let nested_directory = package.join("src").join("controller");

        fs::create_dir_all(&nested_directory).expect("the workspace fixture should be created");

        fs::write(package.join("package.xml"), "<package/>")
            .expect("the package manifest should be created");

        assert_eq!(find_workspace_root(&nested_directory), Ok(workspace));
    }

    #[test]
    fn finds_workspace_when_started_at_root() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let workspace = temporary_directory.path().join("robot_ws");

        fs::create_dir_all(workspace.join("src"))
            .expect("the workspace source directory should be created");

        assert_eq!(find_workspace_root(&workspace), Ok(workspace));
    }

    #[test]
    fn returns_not_found_error_outside_a_workspace() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");

        let ordinary_directory = temporary_directory.path().join("projects").join("ordinary");

        fs::create_dir_all(&ordinary_directory)
            .expect("the ordinary directory fixture should be created");

        let result = find_workspace_root(&ordinary_directory);

        assert_eq!(
            result,
            Err(WorkspaceError::NotFound {
                start: ordinary_directory
            })
        );
    }

    #[test]
    fn finds_workspace_when_started_at_package_root() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");
        let workspace = temporary_directory.path().join("robot_ws");
        let package = workspace.join("src").join("navigation");

        fs::create_dir_all(package.join("src"))
            .expect("the package source directory should be created");

        fs::write(package.join("package.xml"), "<package/>")
            .expect("the package manifest should be created");

        assert_eq!(find_workspace_root(&package), Ok(workspace));
    }

    #[test]
    fn formats_not_found_error() {
        let error = WorkspaceError::NotFound {
            start: PathBuf::from("/example/project"),
        };

        assert_eq!(
            error.to_string(),
            "could not find a ROS 2 workspace from /example/project"
        );
    }

    #[test]
    fn finds_package_root_from_nested_directory() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");

        let workspace = temporary_directory.path().join("robot_ws");
        let package = workspace.join("src").join("navigation");
        let nested_directory = package.join("src").join("controller");

        fs::create_dir_all(&nested_directory).expect("the workspace fixture should be created");

        fs::write(package.join("package.xml"), "<package/>")
            .expect("the package manifest should be created");

        assert_eq!(
            find_package_root(&nested_directory, &workspace),
            Some(package)
        );
    }

    #[test]
    fn returns_none_for_package_at_workspace_root() {
        let temporary_directory =
            tempfile::tempdir().expect("a temporary directory should be created");

        let workspace = temporary_directory.path().join("robot_ws");

        fs::create_dir_all(workspace.join("src"))
            .expect("the workspace source directory should be created");

        let package_root = find_package_root(&workspace, &workspace);
        assert!(package_root.is_none());
    }
}
