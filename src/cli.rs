use clap::Parser;

/// Your Garmin Connect data in the terminal (unofficial, not affiliated with Garmin)
#[derive(Debug, Parser)]
#[command(
    name = "garmin",
    bin_name = "garmin",
    version,
    arg_required_else_help = true
)]
pub struct Cli {}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory;

    #[test]
    fn definition_is_valid() {
        Cli::command().debug_assert();
    }
}
