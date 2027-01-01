# Scout

Scout is butai's local gRPC service for browser-based scrapers. The Rust
engine checks [fetch policy](../docs/state-archive.md#fetch-policy), then sends
the document, final URL and User-Agent to Scout. Keep the two components
on the same machine and regenerate bindings when the protocol changes.

Hanjotei uses [the official site](https://www.hanjotei.jp/). Playwright
fulfills the first navigation offline with the engine's HTML and blocks
other requests. A failed navigation returns a scrape error. The handler
does not yet extract events.

## Controlled public schedules

The four Yoshimoto halls are **disabled** after the shared host refused
robots.txt. See the [browser review](../docs/state-archive.md#yoshimoto-browser-review).
Ordinary exports need no Scout service while these venues are off.

The separate `Render` stream starts with the engine's checked document.
Scout fulfills the first navigation once under the original URL. Chromium
runs the page's own JavaScript with a restricted content security policy,
a fresh context, no service workers and the engine's User-Agent. Only the
reviewed stylesheet and six scripts from that hall and one page-initiated
OPTIONS and GET on the shared feed origin are eligible. Images, media,
fonts, frames, analytics, ads, other navigations and redirects are denied.

Chromium's Fetch domain pauses requests, including CORS preflights. Scout
sends the target URL to the engine for robots and rate checks. It waits
for a permit before continuing the original request and reports the HTTP
status before asking for another permit. The engine never sends the
browser request itself. Never record page content, request headers, URLs
with queries or response bodies in diagnostics. Only bounded facts from
visible schedule fields may be returned as listings.

## Build and test

With Bun and `protoc` (including the standard protobuf headers) on PATH,
run these commands from `scout/` after checkout or a protocol change.

```sh
bun install --frozen-lockfile
bun run generate
bun run typecheck
bun test
bun run build
```

With Node and Chrome installed, `bun run smoke` also checks a synthetic
JavaScript-rendered schedule, a denied resource and a block page in an
offline browser context.

Generation reads `../protocol/protobufs/scout.proto`. Bun puts the local
`ts-proto` plugin on PATH. Its `useExactTypes=false` setting matches the
[nice-grpc setup](https://github.com/deeplay-io/nice-grpc/tree/master/packages/nice-grpc#compiling-protobuf-files).
The build writes `dist/server.js` and needs the installed packages at runtime.

## Run locally

Set `BUTAI_CHROME_PATH` to a local Chrome or Chromium executable or use
Playwright's Chromium (`bun run playwright install chromium`).
`bun run start` runs the source and listens on `127.0.0.1:50051`.
Set `BUTAI_SCOUT_PORT` in both processes to change the port.

On Windows, Bun 1.3.14 timed out connecting Playwright to local Chrome
during synthetic testing. Use `bun run start:node` to build with Bun and
run the bundle with Node (tested with 24.19.0). A loopback gRPC check
confirmed offline rendering and rejection of empty documents this way.
