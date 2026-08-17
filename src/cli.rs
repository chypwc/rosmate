use crate::domain::{CommandRequest, Operation};
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "rosm",
    version,
    about = "A simpler ROS 2 build and test workflow."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug, PartialEq)]
enum Commands {
    Build {
        package: Option<String>,

        #[arg(long)]
        verbose: bool,
    },
    Test {
        package: Option<String>,

        #[arg(long)]
        verbose: bool,
    },
}

impl Cli {
    fn into_request(self) -> CommandRequest {
        match self.command {
            Commands::Build { package, verbose } => CommandRequest {
                operation: Operation::Build,
                package,
                verbose,
            },
            Commands::Test { package, verbose } => CommandRequest {
                operation: Operation::Test,
                package,
                verbose,
            },
        }
    }
}

pub(crate) fn parse_request() -> CommandRequest {
    Cli::parse().into_request()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_build_without_package() {
        let cli =
            Cli::try_parse_from(["rosm", "build"]).expect("build without a package should parse");

        assert_eq!(
            cli.command,
            Commands::Build {
                package: None,
                verbose: false,
            }
        );
    }

    #[test]
    fn parses_test_with_package_and_verbose() {
        let cli: Cli = Cli::try_parse_from(["rosm", "test", "navigation", "--verbose"])
            .expect("test with a package and verbose should parse");

        assert_eq!(
            cli.command,
            Commands::Test {
                package: Some(String::from("navigation")),
                verbose: true
            }
        );
    }

    #[test]
    fn rejects_a_second_package() {
        let result = Cli::try_parse_from(["rosm", "test", "first", "second"]);

        assert!(result.is_err());
    }

    #[test]
    fn rejects_unknown_subcommand() {
        let result = Cli::try_parse_from(["rosm", "deploy"]);
        assert!(result.is_err());
    }

    #[test]
    fn requires_a_subcommand() {
        let result = Cli::try_parse_from(["rosm"]);
        assert!(result.is_err());
    }

    #[test]
    fn converts_build_command_to_request() {
        let args = ["rosm", "build", "navigation", "--verbose"];
        let request = Cli::try_parse_from(args)
            .expect("should convert build command to request")
            .into_request();

        assert_eq!(
            request,
            CommandRequest {
                operation: Operation::Build,
                package: Some(String::from("navigation")),
                verbose: true,
            }
        );
    }
}
