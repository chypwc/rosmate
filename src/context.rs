use std::fmt;
use std::path::Path;

use crate::colcon::{ColconError, list_packages};
use crate::domain::ResolvedContext;
use crate::scope::{ScopeError, resolve_scope};
use crate::workspace::{WorkspaceError, find_package_root, find_workspace_root};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ContextError {
    Workspace(WorkspaceError),
    Inventory(ColconError),
    Scope(ScopeError),
}

// Convert WorkspaceError to ContextError (Self)
impl From<WorkspaceError> for ContextError {
    fn from(error: WorkspaceError) -> Self {
        Self::Workspace(error)
    }
}

impl From<ColconError> for ContextError {
    fn from(error: ColconError) -> Self {
        Self::Inventory(error)
    }
}

impl From<ScopeError> for ContextError {
    fn from(error: ScopeError) -> Self {
        Self::Scope(error)
    }
}

impl fmt::Display for ContextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Workspace(error) => write!(formatter, "{error}"),
            Self::Inventory(error) => write!(formatter, "{error}"),
            Self::Scope(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for ContextError {}

pub(crate) fn resolve_context(
    start: &Path,
    explicit_package: Option<&str>,
) -> Result<ResolvedContext, ContextError> {
    let workspace_root = find_workspace_root(start)?;
    let current_package_root = find_package_root(start, &workspace_root);
    let inventory = list_packages(&workspace_root)?;
    let scope = resolve_scope(
        explicit_package,
        current_package_root.as_deref(),
        &inventory,
    )?;

    Ok(ResolvedContext {
        workspace_root,
        scope,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn displays_the_underlying_context_error() {
        let error = ContextError::from(WorkspaceError::NotFound {
            start: PathBuf::from("/outside/workspace"),
        });

        assert_eq!(
            error.to_string(),
            "could not find a ROS 2 workspace from /outside/workspace"
        );
    }
}
