use clap::{Parser, Subcommand};

use crate::commands;

/// Your Garmin Connect data in the terminal (unofficial, not affiliated with Garmin)
#[derive(Debug, Parser)]
#[command(
    name = "garmin",
    bin_name = "garmin",
    version,
    arg_required_else_help = true
)]
pub struct Cli {
    /// Log each request to stderr
    #[arg(long, global = true)]
    pub verbose: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Log in with your Garmin Personal API key
    #[command(subcommand)]
    Auth(commands::auth::Command),
    /// Work with your activities
    #[command(subcommand)]
    Activities(commands::activities::Command),
    /// Show daily health data. Without dates, the last 7 days
    #[command(subcommand)]
    Health(commands::health::Command),
    /// Totals, heart rate zones and load, from your activities
    #[command(subcommand)]
    Training(commands::training::Command),
    /// Your bests and VO2 max
    #[command(subcommand)]
    Performance(commands::performance::Command),
    /// Your settings in Garmin Connect, such as heart rate zones
    #[command(subcommand)]
    Profile(commands::profile::Command),
    /// Check the key and settings, and show the folders, without sending a request
    Doctor,
    /// Print the completion script for a shell. The README says where to put it
    Completion {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
    /// Keep your history on this computer. The first run fetches the last 365 days
    Sync(commands::sync::Args),
    /// Show or delete the history that sync keeps
    #[command(subcommand)]
    Store(commands::store::Command),
    /// Show or change settings: units and region
    #[command(subcommand)]
    Config(commands::config::Command),
    /// Send a GET request to Garmin's Personal API and print the response
    Api(commands::api::Args),
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory;

    #[test]
    fn definition_is_valid() {
        Cli::command().debug_assert();
    }
}
