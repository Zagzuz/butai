# butai project state

Current as of 2027-01-01. The current `main` commit is `5df2e00`.

## Live

- The private GitHub Pages test is live at <https://zagzuz.github.io/butai/>.
  Daily Pages export and deploy from `main`; hosted TMDB matching works.
- The catalog has 18 venues. Seven parsers are active; the four Yoshimoto
  halls remain official-link pins with collection disabled after a robots
  refusal. 元町映画館 remains excluded pending linking permission.
- Listings use Asia/Tokyo dates and showtimes. Time filters are 昼 before
  17:00, 夕 from 17:00 through 17:59, and 夜 from 18:00 onward.
- The site provides list, timeline and map views, date/category/time/search
  filters, source links, stale and incomplete-data notices, themes and
  optional validated TMDB posters.
- On phones, the schedule keeps coverage and the last update time visible.
  Swiping inward from a timeline edge changes the day within the available
  range. Touch emulation covered immediate reversals and day limits.
- Shared URLs support `view`, `date`, `cat`, `tod` and `q`. An explicit view
  takes priority over the saved preference. The venue directory includes
  venues without matching listings.

## Operating shape

- `butai.toml` is the venue catalog. The engine exports a static snapshot to
  `data/schedule.json`; the site consumes that snapshot and does not request
  venue pages. Manual facts are read from `data/manual-events.json`.
- Daily Pages runs at 19:17 UTC (04:17 JST the next day) on `main`. It restores
  and validates the published snapshot, exports once, validates output, then
  builds and deploys. Push and pull request workflows run CI only. Keep
  `noindex` and the project robots disallow rule until public opening.
- Collection is opt-in and respects venue terms, robots rules, per-host
  delays and source-link requirements. Never use saved real venue pages in
  tests; fixtures are synthetic.
- For 笑亭, review the confirmed account's public posts weekly and update
  [manual events](data/manual-events.json) with one entry per on-site
  showtime. Link each entry to its post and omit off-site 別席 events.
  See the [manual listing process](docs/state-archive.md#manual-listings).
- The TMDB key covers non-commercial use. Before adding ads, sponsorship
  or paid access, [review poster licensing](RULES-AND-VALIDATION.md#tmdb-film-poster-licensing).
  Obtain a commercial agreement or disable posters and use venue tiles.

## Open items

- Ruslan chose 番組切符. The implementation is on the separate
  `theme-ticket` branch. It is not yet live and awaits integration.
- Resolve the empty 出典 line for 第七藝術劇場 and 京都シネマ.
- Consider an optional venue URL parameter.
- Candidate follow-ups: favorites, `.ics`, month calendar, venue pages and
  GoatCounter. Physical iOS swipe review is also open.

## Next

1. Fix and verify the two empty source lines.
2. Decide whether to implement the optional venue URL parameter.
3. Prioritize candidate follow-ups after those fixes; do not enable Yoshimoto
   collection without policy/permission review and an allowed robots policy.

## Pointers

- [Rules and validation](RULES-AND-VALIDATION.md)
- [Progress log](PROGRESS-LOG.md) for dated milestones
- [Detailed state archive](docs/state-archive.md), including Pages/deploy
  runbook, static-site behavior, export and fetch policies, poster details,
  venue coverage, manual listings and the full roadmap
- [Product facts](PRODUCT.md), [Scout](scout/README.md), and
  [Daily Pages workflow](.github/workflows/pages.yml)
- Manual schedule input: `data/manual-events.json`; catalog: `butai.toml`
