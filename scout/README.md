# Scout

Scout is butai's local gRPC service for browser-based scrapers. The Rust
engine checks [fetch policy](../PROJECT-STATE.md#fetch-policy), then sends
the document, final URL and User-Agent to Scout. Keep the two components
on the same machine and regenerate bindings when the protocol changes.

Hanjotei uses [the official site](https://www.hanjotei.jp/). Playwright
fulfills the first navigation offline with the engine's HTML and blocks
other requests. A failed navigation returns a scrape error. The handler
does not yet extract events.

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
