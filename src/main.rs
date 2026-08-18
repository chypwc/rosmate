mod cli;
mod colcon;
mod context;
mod domain;
mod environment;
mod process;
mod scope;
mod workspace;

use std::process::ExitCode;

fn main() -> ExitCode {
    let request = cli::parse_request();
    let current_directory = match std::env::current_dir() {
        Ok(directory) => directory,
        Err(error) => {
            eprintln!("error: could not determine the current directory: {error}");
            return ExitCode::from(2);
        }
    };

    let context = match context::resolve_context(&current_directory, request.package.as_deref()) {
        Ok(context) => context,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };
    println!("Workspace: {}", context.workspace_root.display());
    println!("Scope: {}", context.scope);

    let ros_environment = match environment::resolve_ros_environment() {
        Ok(environment) => environment,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };

    let overlays = environment::resolved_overlay_paths(&ros_environment);

    println!("ROS distribution: {}", ros_environment.distro());

    if overlays.is_empty() {
        println!("Overlays: none")
    } else {
        for overlay in overlays {
            println!("Overlay: {}", overlay.display());
        }
    }

    ExitCode::SUCCESS
}
