use clap::Parser;

use crate::{engine::Engine, opts::Opts};

mod browser;
mod config;
mod consts;
mod engine;
mod error;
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

fn main() {
    let opts = Opts::parse();
    opts.log.init().unwrap();

    let mut builder = tokio::runtime::Builder::new_multi_thread();
    if let Some(workers) = opts.workers {
        builder.worker_threads(workers.get());
    }
    builder
        .enable_io()
        .enable_time()
        .build()
        .expect("runtime failure")
        .block_on(Engine::start(opts))
        .expect("engine failure");
}
