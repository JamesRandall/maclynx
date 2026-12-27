#!/bin/sh
# Builds the Rust core as build/lib/liblynx.a (and maclynx-cli).
#   scripts/build-core.sh              this Mac's architecture
#   PROFILE=quick scripts/build-core.sh  the same, in seconds, and a little slower to run
#   UNIVERSAL=1 scripts/build-core.sh  Apple silicon and Intel
set -e
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=26.0
mkdir -p build/lib build/bin
if [ -n "$UNIVERSAL" ]; then
    for t in aarch64-apple-darwin x86_64-apple-darwin; do cargo build --release --target $t -p lynx-ffi -p maclynx-cli; done
    lipo -create target/aarch64-apple-darwin/release/liblynx.a target/x86_64-apple-darwin/release/liblynx.a -output build/lib/liblynx.new
    lipo -create target/aarch64-apple-darwin/release/maclynx-cli target/x86_64-apple-darwin/release/maclynx-cli -output build/bin/maclynx-cli
else
    PROFILE=${PROFILE:-release}
    cargo build --profile "$PROFILE" -p lynx-ffi -p maclynx-cli
    cp "target/$PROFILE/liblynx.a" build/lib/liblynx.new
    cp "target/$PROFILE/maclynx-cli" build/bin/
fi
# SwiftPM doesn't notice when a library it links changes, so make it link again.
if cmp -s build/lib/liblynx.new build/lib/liblynx.a; then
    rm build/lib/liblynx.new
else
    mv build/lib/liblynx.new build/lib/liblynx.a
    rm -f .build/out/Products/*/MacLynx .build/out/Products/*/maclynx-mcp
    rm -rf .build/out/Products/*/*.xctest
fi
