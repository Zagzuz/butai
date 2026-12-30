# Scout

Scout is butai's Bun gRPC service for browser-based scrapers. The entry point is
`server.ts`. Hanjotei is still a stub and can report success after navigation
fails. Keep live scraping off until the safeguards in [the roadmap](../PROJECT-STATE.md) are in place.

With Bun and `protoc` (including the standard protobuf headers) on PATH,
run these commands from `scout/` after checkout or a protocol change.

```sh
bun install --frozen-lockfile
bun run generate
bun run typecheck
bun run build
```

Generation reads `../protocol/protobufs/scout.proto`. Bun puts the local
`ts-proto` plugin on PATH. Its `useExactTypes=false` setting matches the
[nice-grpc setup](https://github.com/deeplay-io/nice-grpc/tree/master/packages/nice-grpc#compiling-protobuf-files).
The build writes `dist/server.js` and needs the installed packages at runtime.

For local development, `bun run start` runs the source and listens on
`0.0.0.0:50051` by default. Set `BUTAI_SCOUT_PORT` to change the port.
Browser handlers also need Chromium (`bun run playwright install chromium`).
