use std::fmt;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    Build,
    Test,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CommandRequest {
    pub(crate) operation: Operation,
    pub(crate) package: Option<String>,
    pub(crate) verbose: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PackageInfo {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) package_type: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PackageInventory {
    pub(crate) packages: Vec<PackageInfo>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ResolvedScope {
    Package(String),
    AllPackages,
}

impl fmt::Display for ResolvedScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Package(name) => {
                write!(formatter, "package {name}")
            }
            Self::AllPackages => {
                write!(formatter, "all packages")
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ResolvedContext {
    pub(crate) workspace_root: PathBuf,
    pub(crate) scope: ResolvedScope,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_resolved_scopes() {
        let cases = [
            (
                ResolvedScope::Package(String::from("rosmate_core")),
                "package rosmate_core",
            ),
            (ResolvedScope::AllPackages, "all packages"),
        ];

        for (scope, expected) in cases {
            assert_eq!(scope.to_string(), expected);
        }
    }
}
