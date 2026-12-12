use std::{
    env,
    io::{self, IsTerminal, Read, Write},
};

use crate::{
    Context,
    api::{self, KEY_PAGE, Secret, duration},
    credentials::{self, VARIABLE},
    error::Error,
};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// Check your API key with Garmin and save it
    Login {
        /// Read the key from standard input
        #[arg(long)]
        with_key: bool,
        /// Save the key in a plain file instead of the system's credential store
        #[arg(long)]
        insecure_storage: bool,
    },
    /// Show where your key comes from and whether it can be used
    Status {
        /// Send a request to Garmin to check that the key works
        #[arg(long)]
        check: bool,
    },
    /// Delete your key and access token from this computer
    Logout,
}

pub fn run(context: &Context, command: &Command) -> Result<(), Error> {
    match command {
        Command::Login {
            with_key,
            insecure_storage,
        } => login(context, *with_key, *insecure_storage),
        Command::Status { check } => status(context, *check),
        Command::Logout => logout(context),
    }
}

fn login(context: &Context, with_key: bool, insecure: bool) -> Result<(), Error> {
    if env::var_os(VARIABLE).is_some() {
        return Err(Error::VariableSet);
    }
    if !insecure {
        credentials::check_store(context)?;
    }
    let text = if with_key {
        let mut text = String::new();
        io::stdin()
            .take(64 * 1024)
            .read_to_string(&mut text)
            .map_err(Error::ReadKey)?;
        text
    } else {
        if !io::stdin().is_terminal() {
            return Err(Error::NoTerminal);
        }
        eprintln!("Create a Personal API key at {KEY_PAGE} and paste it here.");
        rpassword::prompt_password("API key (hidden): ").map_err(Error::ReadKey)?
    };
    // Windows tools often start text with a byte order mark.
    let key = Secret::parse(text.trim_start_matches('\u{feff}'))
        .ok_or(Error::InvalidKey("your input"))?;

    // Save the key only if Garmin accepts it, so that a typo does not replace a good one.
    context.client(key.clone())?.authenticate()?;
    let place = credentials::save(context, &key, insecure)?;
    eprintln!("Logged in. Your key is saved in {place}.");
    Ok(())
}

fn status(context: &Context, check: bool) -> Result<(), Error> {
    let (key, place) = credentials::find(context)?;
    let client = context.client(key)?;
    if check {
        client.get("/userprofile-service/userprofile/settings", &[])?;
    }
    let token = client.token_expires_in().map_or_else(
        || "none, the next command gets one".into(),
        |seconds| format!("expires in about {}", duration(seconds)),
    );
    let mut out = io::stdout().lock();
    writeln!(out, "API key: {place}")?;
    writeln!(out, "Access token: {token}")?;
    if let Some(seconds) = client.blocked_for() {
        writeln!(
            out,
            "Blocked by Garmin: try again in about {}",
            duration(seconds)
        )?;
    }
    if check {
        writeln!(out, "Check: Garmin accepted the request")?;
    }
    Ok(())
}

fn logout(context: &Context) -> Result<(), Error> {
    api::forget_token(context.state_dir.clone())?;
    if credentials::delete(context)? {
        eprintln!("Logged out. The key still works until you delete it at {KEY_PAGE}");
    } else {
        eprintln!("There was no saved key.");
    }
    if env::var_os(VARIABLE).is_some() {
        eprintln!("{VARIABLE} is still set, so commands will keep using it.");
    }
    Ok(())
}
