# butai project state

January 2, 2027 JST. Task 41 (音楽) is live at `ddaec10` on `main`.
Task 42 started there on `dev` and is local only.

## Local changes

- 演劇 now collects 南座, 梅田芸術劇場, 兵庫県立芸術文化センター,
  フェスティバルホール and なら100年会館. The January 2 local check found
  416 listings including nine month announcements. See the
  [stage review](docs/stage.md) and `target/grokbot/task42-shots/`.
- The catalog has 33 venues, 27 enabled for collection. With 笑亭 manual
  listings, 28 are supported. The other five plus 38 directory entries
  remain grey. No schema, genre, layout or workflow change.

## Operations

- [Daily Pages](.github/workflows/pages.yml) runs on `main` at 04:17 JST.
  Restore and validate the published snapshot, export once, validate,
  build and deploy. Keep noindex and robots disallow during the
  [private test](https://zagzuz.github.io/butai/). Push and PR CI are offline.
- Respect [collection and validation rules](RULES-AND-VALIDATION.md).
  Use loopback Scout for the five Yoshimoto schedules. Only their own
  JavaScript may initiate feed traffic. A refusal clears listings.
  Stage and Yoshimoto retries on the same Tokyo day are for stale venues.
- Check 笑亭 weekly and add on-site shows with source posts to
  [manual events](data/manual-events.json). Keep 元町映画館 excluded.
  TMDB use is non-commercial only. See the [operations archive](docs/state-archive.md),
  [Selebro review](docs/selebro.md) and [progress log](PROGRESS-LOG.md).
- Run `sh scripts/check-ci.sh` before committing. The pre-push hook
  runs it too. Review real data per the [versions checklist](RULES-AND-VALIDATION.md#versions).

## Follow-up

- Check the next live Hyogo calendar for labeled starts after cross-links.
  Umeda permits free links only to its homepage calendar.
- Keep the 14 イオンシネマ sites and 和歌山県民文化会館 unverified after
  robots refusals. MOVIX堺 and 大津 had missing links. びわ湖ホール is
  closed for renovation through February 2028. AiiA 2.5 Theater Kobe
  has a closing notice for April 30, 2027.
- Resolve the empty 出典 lines for 第七藝術劇場 and 京都シネマ. Physical iOS
  swipe review and the 390 px day highlight near list expansion remain open.
- Revisit the list layout and a venue URL parameter with Ruslan.
