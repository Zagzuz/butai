use clap::Parser;

use crate::{engine::Engine, opts::Opts};

mod browser;
mod calendar;
mod config;
mod consts;
mod engine;
mod error;
mod export;
mod fany;
mod fetch;
mod limiter;
mod log;
mod macros;
mod opts;
mod robots;
mod scraper;
mod site;
#[cfg(test)]
mod test_http;
mod utils;
mod yose;
mod yoshimoto;

fn main() -> std::process::ExitCode {
    let opts = Opts::parse();
    opts.log.init().unwrap();

    let mut builder = tokio::runtime::Builder::new_multi_thread();
    if let Some(workers) = opts.workers {
        builder.worker_threads(workers.get());
    }
    let result = builder
        .enable_io()
        .enable_time()
        .build()
        .expect("runtime failure")
        .block_on(Engine::start(opts));
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Engine failed: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
