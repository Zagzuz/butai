#!/bin/sh
set -e
cd "$(git rev-parse --show-toplevel)"

echo "Rust"
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features

echo "Scout"
cd scout
bun install --frozen-lockfile
bun run generate
bun run typecheck
bun test
bun run build
bun run smoke

echo "Site"
cd ../site
bun install --frozen-lockfile
bun run typecheck
bun test
bun run build --fixture
bun run smoke
bun run parity

echo "Impeccable design detector"
cd ..
IMPECCABLE_OFFLINE=1 DO_NOT_TRACK=1 npx --yes impeccable@4.13.22 detect --github site --report-unused-ignores
