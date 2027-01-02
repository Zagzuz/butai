# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Conservative Kansai fans of rakugo, manzai, Japanese-language mini-theater cinema and live music. Japanese first: the interface, labels and listings are in Japanese, and many visitors are older and read on a phone. Their job is to find out what is on today, tomorrow or this weekend, at which venue, and at what time, then open the venue's own page to confirm.

## Product Purpose

butai is a free, unofficial map and schedule of Kansai yose (rakugo and manzai), Japanese-language mini-theater screenings and live music. It gathers facts from public venue pages into one list, one daily timeline and one map, and links every listing back to the venue. Success means a few dozen people actually use it to decide where to go. It earns no income.

## Positioning

One place for Kansai rakugo, manzai, mini-theater and live music schedules, with facts only, a link to each venue's own page, and visible marks where the data is incomplete or stale.

## Operating Context

Visitors check the site shortly before going out, often on a phone, sometimes on a laptop. They compare dates, time of day and venues, then follow a source link. The site is a static page on GitHub Pages, updated daily.

## Capabilities and Constraints

- Views: list grouped by date and show slot, daily timeline, and map. Quick filters for date, time of day (午前 / 昼 / 夕 / 夜) and text search. View, filters and date live in the URL.
- Light theme and night theme. The night theme follows the device setting and can be chosen manually.
- Collect only schedule facts from venues. Never collect synopses or venue images. Confident cinema matches may show posters directly from TMDB under the project's non-commercial terms.
- Every listing links back to the venue's own schedule or event page.
- Keep `noindex` and `robots.txt` disallowing all until public opening.
- The daily export reads the five public Yoshimoto schedules in Chromium for the current and next month, linking each show to the hall. 元町映画館 stays out.
- These trust elements must stay visible: the 非公式 label, the last-updated time, stale-data warnings, incomplete-data marks, the correction/removal link, and source links.

## Brand Commitments

Name: butai. Voice: plain, literal Japanese. The site says it is unofficial.

## Evidence on Hand

Real schedule data in the daily export. No testimonials, usage numbers or press. Do not invent any.

## Product Principles

- Trust over decoration: freshness, sources and incomplete-data marks stay visible.
- Facts only, always linked to the source.
- Small and calm: easy to scan on a phone.
- Japanese first.

## Accessibility & Inclusion

Readable type for older visitors, usable at narrow phone widths, and keyboard and screen-reader access to controls, including the hour-range hints on the time-of-day filters.
