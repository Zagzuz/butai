# butai rules and validation

butai is a free web map of Kansai yose (rakugo and manzai),
Japanese-language mini-theater screenings and live music schedules.
Keep the MVP small. It serves a few dozen people and earns no income.

## Hard rules for collecting and displaying schedules

- Collect only facts from public venue pages, such as dates, times, titles,
  performers and program items (演目). Never collect synopses, images or
  posters. Do not log whole pages or retain arbitrary text from them.
- Always link each listing back to the venue's own schedule or event page.
  A promoter or ticket link cannot replace that source.
- Never copy another aggregator's database, including Tokujoroku, eiga.com
  or Pia.
- Check the venue's terms and respect `robots.txt` and all opt-outs. Stop
  collection and remove affected listings on request. Check Yoshimoto
  (NGK) and Shochiku terms specifically and prefer asking permission.
- Identify every client honestly with a User-Agent naming butai and giving
  the repository URL as contact information, for example
  `butai/0.1 (+https://github.com/Zagzuz/butai)`.
- Keep the request rate low. Use a per-host limiter shared across workers.
  Never scrape behind a login or bypass access controls.

## Why these rules matter in Japan

[Copyright Act art. 47-5](https://www.bunka.go.jp/seisaku/chosakuken/hokaisei/h30_hokaisei)
can allow qualifying locator services to show minor excerpts alongside
links to sources. Use must be incidental, necessary and limited, and must
not unfairly harm the rights holder. [Implementing rules](https://laws.e-gov.go.jp/law/345M50000080026/)
also govern exclusions such as robot directives and opt-outs. A link alone
does not establish permission. butai sticks to facts.

- In [Tsubasa System (Tokyo District Court, 2001)](https://www.courts.go.jp/hanrei/34333/detail7/index.html),
  wholesale copying and commercial reuse of database content amounted to a
  tort in the circumstances of that case.
- In the [Okazaki library incident (2010)](https://www.meti.go.jp/meti_lib/report/2022FY/000525.pdf#page=71),
  the crawler operator was arrested after service outages. A
  [session-management defect](https://www.nic.ad.jp/ja/materials/iw/2010/proceedings/d3/iw2010-d3-03.pdf#page=14)
  contributed to the overload.
- Bypassing logins can implicate the [Unauthorized Access Act](https://laws.e-gov.go.jp/law/411AC0000000128) and,
  for protected data, the [Unfair Competition Prevention Act](https://www.meti.go.jp/policy/economy/chizai/chiteki/pdf/Chikujo.pdf#page=123).

## Git and tests

- Work on `dev`. Commit separate concerns separately using Conventional
  Commits. Include a full `Changes:` body describing what changed and why.
- Stage only the intended files. Never stage local agent configuration,
  IDE folders or original venue page copies. Tests use synthetic fixtures
  only. Never use saved real pages, even if they are ignored by Git.
- Follow “Division of labor” in the shared `codex-dev-supervision` skill.
  Codex on Ruslan's PC does all hands-on work, including coding, debugging,
  testing, scraping, data work and fixes. The supervising bot manages
  prompts, model choice, runs and merges. It reviews diffs, reports and CI,
  maintains state and rules files, and reports to Ruslan. Read-only checks
  and trivial one-line admin steps are fine. If usage limits, capacity or
  the time window block Codex, the supervisor waits or tells Ruslan
  instead of taking over the work.
- Codex commits locally on `dev`. The supervisor handles pushes and promotion.
  The first push needs authorization. Once CI on `dev` has passed at least
  once, the supervisor can push `dev` and promote milestones without asking
  each time.
- At each milestone, the supervisor checks that `main` is an ancestor of
  `dev`. If necessary, rebase `dev` onto `main` first and revalidate the
  resulting tip. Wait for green CI on that exact `dev` commit, then
  fast-forward `main` with `git merge --ff-only dev` while on `main` and
  push `main`. Never create a merge commit.

## Private test on GitHub Pages

- Publish [butai](https://zagzuz.github.io/butai/) through
  [Daily Pages](.github/workflows/pages.yml) on GitHub Actions. The
  schedule is 19:17 UTC daily (04:17 JST the next day). Both jobs
  require `main`. Other refs skip collection and deployment. Keep live
  collection out of push and pull request CI.
- Run the engine export once with loopback Scout. The five Yoshimoto halls
  use one checked public schedule per attempt and at most one in-page
  switch to the next month. Reuse fresh and blocked results for the Tokyo
  day. Only stale halls can retry on a later export that day. Allow one
  rate-limited robots retry for transient errors. Stop on a refusal.
  Read only rendered dates, start times, titles and performers. Only the
  page's JavaScript in Chromium may initiate feed traffic. Never request
  the feed host directly (including robots.txt),
  inspect its headers or tokens, or reuse its requests. Check hall robots
  and rate-limit all hosts. Keep 元町映画館 out of the catalog.
- Restore the published schedule first. Only HTTP 404 allows a first
  run without history. Validate the download and the new output with
  `check-snapshot`. Temporary failures retain eligible listings as
  `stale`. Refusals still clear listings. Stop on other download errors,
  export failure, missing or invalid output, or zero venues. Never commit
  `data/schedule.json`.
- Keep `noindex` and ship `robots.txt` with `User-agent: *` and
  `Disallow: /` until public opening. The project file does not control
  the host root. Neither measure restricts access.
- For a live manual export and deployment, the supervisor opens
  **Actions → Daily Pages → Run workflow**, chooses `main` and clicks
  **Run workflow**, or runs `gh workflow run pages.yml --ref main` from
  the repository. Avoid extra runs. See the
  [hosting notes](docs/state-archive.md#github-pages-private-test).

## Before pushing

Run `sh scripts/check-ci.sh` from the repository root in Git Bash.
Enable the pre-push hook once per clone with
`git config --local core.hooksPath .githooks`. It runs the same script
on every push and stops the push if a check fails.

## Before every commit

Run the same checks as [CI](.github/workflows/ci.yml). Use stable Rust
(edition 2024, tested locally with 1.88), rustfmt, Clippy, Bun 1.3.14 and
`protoc` with the standard protobuf includes. Rust and Scout need `protoc`.
On Ubuntu the package is `protobuf-compiler`.

From the repository root run

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

From `scout/` run

```sh
bun install --frozen-lockfile
bun run generate
bun run typecheck
bun test
bun run build
bun run smoke
```

From `site/` run

```sh
bun install --frozen-lockfile
bun run typecheck
bun test
bun run build --fixture
bun run smoke
bun run parity
```

From the repository root, run the design detector with
`IMPECCABLE_OFFLINE=1 DO_NOT_TRACK=1 npx --yes impeccable@4.13.22 detect --github site --report-unused-ignores`.

The offline Scout and site smoke tests use Node.js and Google Chrome
from the Ubuntu runner. The site test intercepts requests and reads the synthetic
build in `site/dist-test/`. These checks leave the daily export and the real
build in `site/dist/` alone. Never run the daily export as part of CI.

The typecheck scripts run `tsc --noEmit`. Fix failures before committing.
Keep lints enabled and preserve test coverage. No check needs a live venue.


## UI design rules

- UI work follows [docs/deslop-ui.md](docs/deslop-ui.md). The rules in this file and the approved design brief win over it. Skip its step of sketching about 3 options.
- These trust elements must stay: the 非公式 label, the last-updated time, stale-data warnings, incomplete-data marks, the correction/removal link, and source links.
- Impeccable is installed for Codex under `.agents/` without the design hook. Product facts are in [PRODUCT.md](PRODUCT.md). Run it with `IMPECCABLE_OFFLINE=1` and `DO_NOT_TRACK=1`. Priority order: project rules and trust labels, then deslop-ui, then Impeccable.
- Exit code 2 from the design detector means findings. Waive a deliberate choice with `npx impeccable ignores add-value <rule> <value> --reason "..."`, or with an inline ignore comment when a single value cannot be waived in the config. Check a finding against the rendered page before changing anything.

## Versions

- Check widths of 1920, 1440, 1280, 1024, 390 and 320 CSS pixels.
- Cover 一覧 (list), タイムライン (timeline), 地図 (map), 会場一覧 (venue
  directory), listing detail and 情報 (site information).
- Check each view at each width in light and dark. The site is Japanese only.
- For logic-only changes in shared code, require passing tests and spot-check
  one phone and one desktop.
- For layout, text or visual changes, review screenshots of every version
  above in addition to running the tests.

## TMDB film poster licensing

- The TMDB API key is registered for non-commercial use.
- If butai ever goes commercial (ads, sponsorship or a paid tier), review the
  poster licensing first: either get a TMDB commercial agreement or turn
  posters off, with the venue tiles as the fallback.
- Poster images are copyrighted by distributors.
