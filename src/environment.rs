use std::path::PathBuf;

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
    MultipleInstallations { distros: Vec<String> },
}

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
}
