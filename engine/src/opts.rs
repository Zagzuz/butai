use std::{num::NonZeroUsize, path::PathBuf, str::FromStr, time::Duration};

use clap::Parser;
use tonic::{codegen::http::uri::Scheme, transport::Uri};
use url::Host;

use crate::{browser::BrowserOpts, log::LogOpts};

const DEFAULT_SCOUT_SCHEME: &str = "http";
const DEFAULT_SCOUT_HOST: &str = "127.0.0.1";
const DEFAULT_SCOUT_PORT: u16 = 50051;

#[derive(Parser, Debug)]
pub(super) struct Opts {
    #[command(subcommand)]
    pub(super) command: Option<Command>,
    /// Logging
    #[clap(flatten)]
    pub(super) log: LogOpts,
    /// Browser
    #[clap(flatten)]
    pub(super) browser: BrowserOpts,

    /// Scout service scheme
    #[arg(
        long,
        env = "BUTAI_SCOUT_SCHEME",
        default_value = DEFAULT_SCOUT_SCHEME,
        value_parser = parse_scheme,
    )]
    scout_scheme: Scheme,
    /// Scout service host
    #[arg(
        long,
        env = "BUTAI_SCOUT_HOST",
        default_value = DEFAULT_SCOUT_HOST,
        value_parser = parse_host,
    )]
    scout_host: Host,
    /// Scout service port
    #[arg(long, env = "BUTAI_SCOUT_PORT", default_value_t = DEFAULT_SCOUT_PORT)]
    scout_port: u16,
    /// Number of workers
    #[arg(short, long, env = "BUTAI_ENGINE_WORKERS")]
    pub(super) workers: Option<NonZeroUsize>,
    /// Scraping interval
    #[arg(short, long, default_value = "24h", value_parser = parse_interval)]
    pub(super) interval: Duration,
}

#[derive(clap::Subcommand, Debug)]
pub(super) enum Command {
    /// Validate a published schedule offline, without collecting or writing anything.
    CheckSnapshot { path: PathBuf },
    /// Collect once, replace the static schedule and exit.
    Export {
        /// Previous schedule and destination for the new snapshot.
        #[arg(long, default_value = "data/schedule.json")]
        output: PathBuf,
        /// Local facts supplied by the supervisor. Source links are never requested.
        #[arg(long, default_value = "data/manual-events.json")]
        manual: PathBuf,
    },
}

impl Opts {
    pub(super) fn scout_uri(&self) -> Uri {
        format!("{}://{}:{}", self.scout_scheme, self.scout_host, self.scout_port)
            .parse()
            .expect("scout URI should be valid")
    }
}

fn parse_interval(s: &str) -> Result<Duration, String> {
    let duration: Duration = s
        .parse::<humantime::Duration>()
        .map_err(|e| e.to_string())?
        .into();

    if duration < Duration::from_secs(60) {
        return Err("interval must be at least 1m".to_string());
    }

    Ok(duration)
}

fn parse_scheme(s: &str) -> Result<Scheme, String> {
    Scheme::from_str(s).map_err(|e| e.to_string())
}

fn parse_host(s: &str) -> Result<Host, String> {
    Host::parse(s).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[test]
    fn defaults_to_daily_collection_and_local_scout() {
        let opts = Opts::try_parse_from(["engine"]).unwrap();

        assert_eq!(opts.scout_uri().to_string(), "http://127.0.0.1:50051/");
        assert_eq!(opts.interval, Duration::from_secs(86_400));
    }

    #[test]
    fn scout_uri_uses_custom_parts() {
        let opts = Opts::try_parse_from([
            "engine",
            "--scout-scheme",
            "https",
            "--scout-host",
            "scout.internal",
            "--scout-port",
            "443",
        ])
        .unwrap();

        assert_eq!(opts.scout_uri().to_string(), "https://scout.internal:443/");
    }

    #[test]
    fn scout_scheme_is_validated() {
        let result = Opts::try_parse_from(["engine", "--scout-scheme", "bad scheme"]);

        assert!(result.is_err());
    }

    #[test]
    fn scout_host_is_validated() {
        let result = Opts::try_parse_from(["engine", "--scout-host", "bad host"]);

        assert!(result.is_err());
    }
}
