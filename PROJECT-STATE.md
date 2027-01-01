# butai project state

Current as of 2027-01-02. `b64bf4e` was fast-forwarded to `dev` and `main`; dev CI passed, and the [Pages deployment](https://github.com/Zagzuz/butai/actions/runs/53179103228) succeeded. The live site was verified at 1440, 1024 and 390 px.

## Local work on `list-narrow`

Task 34 changes 一覧 from 1024 px. A 288 px filter panel runs from the
bottom of the toolbar to 12 px above the viewport edge. The day strip
stays in place as filters scroll. One ticket column fills the remaining
width. Its left margin and the panel’s right margin are 1.5 times the
header inset. The header, tabs and phone layout keep their previous spacing.
Local checks and light and dark comparisons against `6950e67` passed.
This change has not been published.

## Main

- The private [GitHub Pages test](https://zagzuz.github.io/butai/) uses
  番組切符 in light and dark. Hosted TMDB matching works. All views share
  検索・絞り込み and preserve the unofficial label and schedule warnings.
- From 1024 px, 一覧 has one 480–512 px ticket column beside a sticky
  right panel with the day strip, ‹ › navigation and filters. On phones,
  the day strip stays at the top. Matching-day navigation skips gaps,
  reveals later days and respects reduced motion. At 390 px, unusually short
  days near the expansion boundary can leave the highlighted date behind the
  requested date; this predates the release.
- 午前, 昼, 夕 and 夜 split JST starts at 12:00, 17:00 and 18:00.
  `tod=morning,noon` replaces the old before-17:00 `tod=noon` range;
  レイト remains a subdivision of 夜. 地図 uses a results rail and
  タイムライン spans the width under one row of controls. 会場一覧 includes
  venues without matches. Desktop detail dialogs fit their text; posters stay
  uncropped on phones and desktops, with venue tiles as fallback. 情報 retains
  the site's trust and source information.
- Timeline edge touches clip only the pixels under the sticky venue column.
  On phones, an edge pull lazily renders the adjacent matching day and
  moves both grids together 1:1. Pulling at least 60 px changes days.
  Shorter pulls spring back. 初日 and 最終日 resist. Reduced motion swaps
  days on release without sliding. Swiping is phone-only because desktop
  has day chips and navigation arrows. Physical iOS review remains open.
- Asia/Tokyo dates and showtimes apply throughout. Shared URLs support
  `view`, `date`, `cat`, `tod` and `q`. Explicit views override saved
  preferences. 会場一覧 includes venues without matches.

## Operations

- `butai.toml` has 18 venues and seven active parsers. Four Yoshimoto halls
  remain official-link pins after a robots refusal. Review permission and
  robots policy before enabling collection. 元町映画館 remains excluded
  pending linking permission. Respect terms, robots, per-host delays and
  venue source links. Use synthetic test fixtures only.
- Daily Pages runs on `main` at 19:17 UTC (04:17 JST the next day). It
  restores and validates the published snapshot, exports once to
  `data/schedule.json`, validates, builds and deploys. The site reads static
  data and never fetches venue pages. Keep `noindex` and robots disallow
  until public opening. Push and pull request workflows run CI only.
- Review the confirmed 笑亭 account’s public posts weekly. Add one
  [manual entry](data/manual-events.json) per on-site showtime with its
  post link. Omit off-site 別席 events.
- The TMDB key covers non-commercial use. Before ads, sponsorship or
  paid access, obtain a commercial agreement or disable posters.

## Next

1. Resolve the empty 出典 lines for 第七藝術劇場 and 京都シネマ.
2. Add a simple local check that runs the same commands as CI before pushing,
   plus a pre-push hook, and record this as a project rule.
3. Decide on a venue URL parameter. Other candidates include favorites,
   `.ics`, a month calendar, venue pages and GoatCounter.

## Pointers

- [Rules and validation](RULES-AND-VALIDATION.md) and [progress log](PROGRESS-LOG.md)
- [State archive](docs/state-archive.md) for the Pages runbook, fetch and
  export policies, manual listings, poster details, coverage and roadmap
- [Product](PRODUCT.md), [Scout](scout/README.md) and [Daily Pages](.github/workflows/pages.yml)
