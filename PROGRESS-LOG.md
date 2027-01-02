# Progress log

- 2026-12-31 — Established project rules, validation checks, venue roadmap and initial state.
- 2026-12-31 — Added venue/showtime schema, responsible-fetch safeguards, catalog and initial schedule parsers.
- 2026-12-31 — Added daily exports, stale-data recovery, manual listings and the static map site.
- 2026-12-31 — Added cinema coverage, controlled Scout review, Pages deployment and published snapshot validation.
- 2026-12-31 — Added complete Hanjotei tab collection and shared JST filters, timeline and mobile map.
- 2026-12-31 — Added saved themes, dark vector map, fallback attribution and UI validation rules.
- 2026-12-31 — Added venue tiles, optional TMDB posters, Pages matching diagnostics and mobile filter sheet.
- 2027-01-01 — Kept coverage and update time visible on phones, added timeline edge swipes and reviewed touch behavior in emulation.
- 2027-01-01 — Set up the project wiki: concise current state, detailed state archive, agent instructions and milestone log.
- 2027-01-01 — Updated the wiki with the pending 番組切符 integration, weekly 笑亭 listings and TMDB licensing review, corrected milestone dates and repaired links to the archive.
- 2027-01-02 — Recorded the live 番組切符 theme, added desktop layouts and viewport-fitted detail posters on dev, and documented the Japanese light and dark validation matrix.
- 2027-01-02 — Released timeline tile clipping and phone-only carousel edge pulls with reduced-motion support and synchronized Chrome drag checks on main (`6c90622`, `fb299b1`, `169f29d`, `998d624`).
- 2027-01-02 — Added the 午前 filter (`e24b058`), pinned matching-day navigation and full-width desktop list (`a26d44c`), and tightened desktop detail popups with uncropped posters (`44e7863`) on dev.
- 2027-01-02 — Fitted desktop poster and tile dialogs to the widest text (`d5ed3a5`), reduced the phone day strip to 40 px with 44 px targets (`184aca2`), and documented the narrower `tod=noon` range.
- 2027-01-02 — Reproduced the Linux dialog CI failure on Ubuntu 26.04 and corrected the smoke test to measure the widest rendered text while retaining the 1 px alignment limit.
- 2027-01-02 — Recorded the desktop list release on dev and main, its successful Pages deployment and live checks at 1440, 1024 and 390 px, the existing phone date highlight issue, and the requested local CI check and pre-push hook; standalone Chrome smoke passed after earlier fixture-load timeouts.
- 2027-01-02 — Task 34 on `list-narrow` gave desktop 一覧 a full-height 288 px filter panel, wider outer margins and one fluid ticket column. Local validation passed, including Chrome smoke and comparisons with `6950e67` at six widths in both themes.
- 2027-01-02 — Recorded the live narrow desktop list at `50985e9` and successful Pages runs. Enabled the Windows pre-push hook and verified that the full CI script and hook both pass and both stop on a forced Rust failure.
