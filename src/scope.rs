use crate::domain::{PackageInventory, ResolvedScope};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ScopeError {
    UnknownPackage { name: String },
    AmbiguousPackage { name: String },
    CurrentPackageNotInInventory { path: PathBuf },
    NoPackages,
}

impl fmt::Display for ScopeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPackage { name } => {
                write!(formatter, "package {name:?} was not found in the workspace")
            }
            Self::AmbiguousPackage { name } => {
                write!(
                    formatter,
                    "package name {name:?} is ambiguous in the workspace"
                )
            }
            Self::CurrentPackageNotInInventory { path } => {
                write!(
                    formatter,
                    "current package at {} is not recognized by colcon",
                    path.display()
                )
            }
            Self::NoPackages => {
                write!(
                    formatter,
                    "the workspace contains no packages recognized by colcon"
                )
            }
        }
    }
}

impl std::error::Error for ScopeError {}

pub(crate) fn resolve_explicit_package(
    requested_name: &str,
    inventory: &PackageInventory,
) -> Result<ResolvedScope, ScopeError> {
    let match_count = inventory
        .packages
        .iter()
        .filter(|package| package.name == requested_name)
        .count();

    match match_count {
        0 => Err(ScopeError::UnknownPackage {
            name: requested_name.to_owned(),
        }),
        1 => Ok(ResolvedScope::Package(requested_name.to_owned())),

        _ => Err(ScopeError::AmbiguousPackage {
            name: requested_name.to_owned(),
        }),
    }
}

pub(crate) fn resolve_current_package(
    package_root: &Path,
    inventory: &PackageInventory,
) -> Result<ResolvedScope, ScopeError> {
    let matching_package = inventory
        .packages
        .iter()
        .find(|package| package.path == package_root);

    match matching_package {
        Some(package) => Ok(ResolvedScope::Package(package.name.to_owned())),
        None => Err(ScopeError::CurrentPackageNotInInventory {
            path: package_root.to_owned(),
        }),
    }
}

pub(crate) fn resolve_workspace_scope(
    inventory: &PackageInventory,
) -> Result<ResolvedScope, ScopeError> {
    match inventory.packages.as_slice() {
        [] => Err(ScopeError::NoPackages),
        [package] => Ok(ResolvedScope::Package(package.name.clone())),
        [_, _, ..] => Ok(ResolvedScope::AllPackages),
    }
}

pub(crate) fn resolve_scope(
    explicit_package: Option<&str>,
    current_package_root: Option<&Path>,
    inventory: &PackageInventory,
) -> Result<ResolvedScope, ScopeError> {
    match (explicit_package, current_package_root) {
        (Some(name), _) => resolve_explicit_package(name, inventory),
        (None, Some(path)) => resolve_current_package(path, inventory),
        (None, None) => resolve_workspace_scope(inventory),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::PackageInfo;
    use std::path::PathBuf;

    struct ScopeCase {
        name: &'static str,
        explicit_package: Option<&'static str>,
        current_package_root: Option<&'static str>,
        inventory: PackageInventory,
        expected: Result<ResolvedScope, ScopeError>,
    }

    fn package(name: &str, path: &str) -> PackageInfo {
        PackageInfo {
            name: name.to_owned(),
            path: PathBuf::from(path),
            package_type: String::from("ros.ament_cmake"),
        }
    }

    #[test]
    fn resolves_an_existing_explicit_package() {
        let inventory = PackageInventory {
            packages: vec![PackageInfo {
                name: String::from("rosmate_core"),
                path: PathBuf::from("/workspace/src/rosmate_core"),
                package_type: String::from("ros.ament_cmake"),
            }],
        };

        let result = resolve_explicit_package("rosmate_core", &inventory);

        assert_eq!(
            result,
            Ok(ResolvedScope::Package(String::from("rosmate_core")))
        );
    }

    #[test]
    fn rejects_an_unknown_explicit_package() {
        let inventory = PackageInventory {
            packages: vec![PackageInfo {
                name: String::from("rosmate_core"),
                path: PathBuf::from("/workspace/src/rosmate_core"),
                package_type: String::from("ros.ament_cmake"),
            }],
        };

        let result = resolve_explicit_package("missing_package", &inventory);

        assert_eq!(
            result,
            Err(ScopeError::UnknownPackage {
                name: String::from("missing_package"),
            })
        );
    }

    #[test]
    fn rejects_an_ambiguous_explicit_package() {
        let inventory = PackageInventory {
            packages: vec![
                PackageInfo {
                    name: String::from("duplicate"),
                    path: PathBuf::from("/workspace/src/rosmate_core"),
                    package_type: String::from("ros.ament_cmake"),
                },
                PackageInfo {
                    name: String::from("duplicate"),
                    path: PathBuf::from("/workspace/src/rosmate_core"),
                    package_type: String::from("ros.ament_cmake"),
                },
            ],
        };

        let result = resolve_explicit_package("duplicate", &inventory);
        assert_eq!(
            result,
            Err(ScopeError::AmbiguousPackage {
                name: String::from("duplicate"),
            })
        );
    }

    #[test]
    fn resolves_the_current_package_from_its_path() {
        let inventory = PackageInventory {
            packages: vec![PackageInfo {
                name: String::from("rosmate_core"),
                path: PathBuf::from("/workspace/src/rosmate_core"),
                package_type: String::from("ros.ament_cmake"),
            }],
        };

        let result = resolve_current_package(Path::new("/workspace/src/rosmate_core"), &inventory);

        assert_eq!(
            result,
            Ok(ResolvedScope::Package(String::from("rosmate_core")))
        );
    }

    #[test]
    fn rejects_a_current_package_missing_from_inventory() {
        let inventory = PackageInventory { packages: vec![] };

        let result =
            resolve_current_package(Path::new("/workspace/src/ignored_package"), &inventory);

        assert_eq!(
            result,
            Err(ScopeError::CurrentPackageNotInInventory {
                path: PathBuf::from("/workspace/src/ignored_package"),
            })
        );
    }

    #[test]
    fn selects_the_only_package_at_a_workspace_root() {
        let inventory = PackageInventory {
            packages: vec![PackageInfo {
                name: String::from("rosmate_core"),
                path: PathBuf::from("/workspace/src/rosmate_core"),
                package_type: String::from("ros.ament_cmake"),
            }],
        };

        let result = resolve_workspace_scope(&inventory);

        assert_eq!(
            result,
            Ok(ResolvedScope::Package(String::from("rosmate_core")))
        );
    }
    #[test]
    fn selects_all_packages_at_a_multi_package_workspace_root() {
        let inventory = PackageInventory {
            packages: vec![
                PackageInfo {
                    name: String::from("rosmate_core"),
                    path: PathBuf::from("/workspace/src/rosmate_core"),
                    package_type: String::from("ros.ament_cmake"),
                },
                PackageInfo {
                    name: String::from("rosmate_demo"),
                    path: PathBuf::from("/workspace/src/rosmate_demo"),
                    package_type: String::from("ros.ament_cmake"),
                },
            ],
        };

        let result = resolve_workspace_scope(&inventory);

        assert_eq!(result, Ok(ResolvedScope::AllPackages));
    }

    #[test]
    fn rejects_a_workspace_with_no_packages() {
        let inventory = PackageInventory { packages: vec![] };

        let result = resolve_workspace_scope(&inventory);

        assert_eq!(result, Err(ScopeError::NoPackages));
    }

    #[test]
    fn formats_an_unknown_package_error() {
        let inventory = PackageInventory {
            packages: vec![PackageInfo {
                name: String::from("rosmate_core"),
                path: PathBuf::from("/workspace/src/rosmate_core"),
                package_type: String::from("ros.ament_cmake"),
            }],
        };
        let error = resolve_scope(Some("missing"), None, &inventory)
            .expect_err("an unknown explicit package should be rejected");

        assert_eq!(
            error.to_string(),
            r#"package "missing" was not found in the workspace"#
        );
    }

    #[test]
    fn formats_remaining_scope_errors() {
        let cases = [
            (
                ScopeError::AmbiguousPackage {
                    name: String::from("duplicate"),
                },
                r#"package name "duplicate" is ambiguous in the workspace"#,
            ),
            (
                ScopeError::CurrentPackageNotInInventory {
                    path: PathBuf::from("/workspace/src/ignored"),
                },
                "current package at /workspace/src/ignored is not recognized by colcon",
            ),
            (
                ScopeError::NoPackages,
                "the workspace contains no packages recognized by colcon",
            ),
        ];

        for (error, expected_message) in cases {
            assert_eq!(error.to_string(), expected_message);
        }
    }

    #[test]
    fn resolve_scope_using_ordered_rules() {
        let cases = [
            ScopeCase {
                name: "explicit package overrides current package",
                explicit_package: Some("rosmate_demo"),
                current_package_root: Some("/workspace/src/rosmate_core"),
                inventory: PackageInventory {
                    packages: vec![
                        package("rosmate_core", "/workspace/src/rosmate_core"),
                        package("rosmate_demo", "/workspace/src/rosmate_demo"),
                    ],
                },
                expected: Ok(ResolvedScope::Package(String::from("rosmate_demo"))),
            },
            ScopeCase {
                name: "unknown explicit package does not fall back to current package",
                explicit_package: Some("missing"),
                current_package_root: Some("/workspace/src/rosmate_core"),
                inventory: PackageInventory {
                    packages: vec![package("rosmate_core", "/workspace/src/rosmate_core")],
                },
                expected: Err(ScopeError::UnknownPackage {
                    name: String::from("missing"),
                }),
            },
            ScopeCase {
                name: "ambiguous package name is rejected",
                explicit_package: Some("duplicate"),
                current_package_root: Some("/workspace/src/rosmate_core"),
                inventory: PackageInventory {
                    packages: vec![
                        package("duplicate", "/workspace/src/rosmate_core"),
                        package("duplicate", "/workspace/src/rosmate_demo"),
                    ],
                },
                expected: Err(ScopeError::AmbiguousPackage {
                    name: String::from("duplicate"),
                }),
            },
            ScopeCase {
                name: "current package is used without an explicit package",
                explicit_package: None,
                current_package_root: Some("/workspace/src/rosmate_core"),
                inventory: PackageInventory {
                    packages: vec![
                        package("rosmate_core", "/workspace/src/rosmate_core"),
                        package("rosmate_demo", "/workspace/src/rosmate_demo"),
                    ],
                },
                expected: Ok(ResolvedScope::Package(String::from("rosmate_core"))),
            },
            ScopeCase {
                name: "current package missing from inventory is rejected",
                explicit_package: None,
                current_package_root: Some("/workspace/src/ignored_package"),
                inventory: PackageInventory {
                    packages: vec![package("rosmate_core", "/workspace/src/rosmate_core")],
                },
                expected: Err(ScopeError::CurrentPackageNotInInventory {
                    path: PathBuf::from("/workspace/src/ignored_package"),
                }),
            },
            ScopeCase {
                name: "single-package workspace selects its package",
                explicit_package: None,
                current_package_root: None,
                inventory: PackageInventory {
                    packages: vec![package("rosmate_core", "/workspace/src/rosmate_core")],
                },
                expected: Ok(ResolvedScope::Package(String::from("rosmate_core"))),
            },
            ScopeCase {
                name: "multi-package workspace selects all packages",
                explicit_package: None,
                current_package_root: None,
                inventory: PackageInventory {
                    packages: vec![
                        package("rosmate_core", "/workspace/src/rosmate_core"),
                        package("rosmate_demo", "/workspace/src/rosmate_demo"),
                    ],
                },
                expected: Ok(ResolvedScope::AllPackages),
            },
            ScopeCase {
                name: "empty workspace is rejected",
                explicit_package: None,
                current_package_root: None,
                inventory: PackageInventory { packages: vec![] },
                expected: Err(ScopeError::NoPackages),
            },
        ];

        for case in cases {
            let actual = resolve_scope(
                case.explicit_package,
                case.current_package_root.map(Path::new),
                &case.inventory,
            );

            assert_eq!(actual, case.expected, "case: {}", case.name);
        }
    }
}
