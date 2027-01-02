# Scout

Scout is butai's local gRPC service for browser-based scrapers. The Rust
engine checks [collection rules](../RULES-AND-VALIDATION.md), then sends
the document, final URL and User-Agent to Scout. Keep the two components
on the same machine and regenerate bindings when the protocol changes.

Hanjotei uses [the official site](https://www.hanjotei.jp/). Playwright
fulfills the first navigation offline with the engine's HTML and blocks
other requests. A failed navigation returns a scrape error. The handler
does not yet extract events.

## Controlled public schedules

Daily Pages starts Scout on loopback for five Yoshimoto schedules. Each
export checks robots.txt before fetching a hall's public schedule. A
transient robots failure can trigger one rate-limited retry. With the same
snapshot, later exports that Tokyo day retry only stale Yoshimoto halls.
Fresh schedules and refusals are reused until the next day.

Scout reads the active month and clicks the next month once if offered.
It checks the visible year/month tab and waits for the old day
blocks to disappear before reading dates, starts, titles and cast. A
missing start stays unknown. An explicit empty month or closure notice
is distinct from a failed render, which retains eligible stale listings.

The separate `Render` stream starts with the engine's checked document.
Scout fulfills the first navigation once under the original URL. Chromium
runs the page's own JavaScript with a restricted content security policy,
a fresh context, no service workers and the engine's User-Agent. Only the
reviewed stylesheet and six scripts from that hall and one page-initiated
OPTIONS and GET on the shared feed origin are eligible. Images, media,
fonts, frames, analytics, ads, other navigations and redirects are denied.

Chromium's Fetch domain pauses requests, including CORS preflights. Scout
sends hall asset URLs to the engine for robots and rate checks. For the
page's own feed requests Scout sends only the origin for a shared rate
limit. The engine never contacts that origin, even for robots.txt. Scout
waits for a permit before continuing the original request and reports
the HTTP status before requesting another permit. Never inspect or reuse
feed headers, tokens or response bodies. Never log page content or URLs
with queries. Only bounded facts from visible fields may leave the browser.

## Build and test

With Bun and `protoc` (including the standard protobuf headers) on PATH,
run these commands from `scout/` after checkout or a protocol change.

```sh
bun install --frozen-lockfile
bun run generate
bun run typecheck
bun test
bun run build
bun run smoke
```

The smoke check uses Node and Chrome offline. Synthetic HTML exercises
year rollover, missing starts, empty months, malformed rows, a denied
resource and a block page. Push and pull request CI never collect live data.

Generation reads `../protocol/protobufs/scout.proto`. Bun puts the local
`ts-proto` plugin on PATH. Its `useExactTypes=false` setting matches the
[nice-grpc setup](https://github.com/deeplay-io/nice-grpc/tree/master/packages/nice-grpc#compiling-protobuf-files).
The build writes `dist/server.js` and needs the installed packages at runtime.

## Run locally

For a daily export, run `bun run start:node` here first. Once Scout is
listening, run `cargo run --locked -p engine -- export` at the project root.

Set `BUTAI_CHROME_PATH` to a local Chrome or Chromium executable or use
Playwright's Chromium (`bun run playwright install chromium`).
`bun run start` runs the source and listens on `127.0.0.1:50051`.
Set `BUTAI_SCOUT_PORT` in both processes to change the port.

On Windows, Bun 1.3.14 timed out connecting Playwright to local Chrome
during synthetic testing. Use `bun run start:node` to build with Bun and
run the bundle with Node (tested with 24.19.0). A loopback gRPC check
confirmed offline rendering and rejection of empty documents this way.
