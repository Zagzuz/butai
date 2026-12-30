# butai project state

The Rust workspace contains common types, the engine, scrapers, the gRPC
protocol and a vision stub. `butai.toml` configures Orix Theater and
Hanjotei. The engine keeps runtime hints in memory. The browser-backed
Orix parser groups events by date and has synthetic tests. Schedules
are not yet persisted or displayed.

**Next step — task 2.** Define the event schema and implement the
[scraping safeguards](RULES-AND-VALIDATION.md) before live runs.
There is no robots.txt check or working limiter. The Bun/Playwright
Hanjotei stub swallows navigation errors and can return an empty success.

## MVP roadmap

1. **Done locally.** Commit the rules, project state, June review and CI.
   Hosted CI awaits the supervisor's push to `dev`.
2. Add performers, program (演目) and venue ID to events. Send an honest
   User-Agent, check robots.txt and enforce per-host rate limits. Verify
   which Hanjotei domain is correct and align config (`hanjotei.jp`) and
   Scout (`hanjotei.co.jp`). Propagate navigation errors.
3. Hand-pick about 20 Kansai venues with fixed coordinates in config.
   Start with plain HTML scrapers for two or three. Use a browser or
   Scout only when a real venue requires it.
4. Run daily and write static JSON.
5. Build one MapLibre page with free tiles, “tonight” and “this weekend”
   filters, and links to venue pages.
6. Launch the free map.
