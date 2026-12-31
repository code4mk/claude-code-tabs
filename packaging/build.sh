#!/bin/bash
# Build the release archives, checksums and Homebrew formula into dist/.
set -euo pipefail
cd "$(dirname "$0")/.."

version="$(cargo metadata --no-deps --locked --format-version 1 | jq -r '.packages[0].version')"
rm -rf dist
mkdir dist

targets=(aarch64-apple-darwin x86_64-apple-darwin)
cargo build --release --locked "${targets[@]/#/--target=}"

for target in "${targets[@]}"; do
  stage="$(mktemp -d)"
  cp "target/$target/release/cctabs" LICENSE README.md "$stage"
  tar -czf "dist/cctabs-$version-$target.tar.gz" -C "$stage" cctabs LICENSE README.md
  rm -rf "$stage"
done

(cd dist && shasum -a 256 ./*.tar.gz | sed 's|\./||' > SHA256SUMS)
sha() { awk -v f="cctabs-$version-$1.tar.gz" '$2 == f { print $1 }' dist/SHA256SUMS; }
sed -e "s/@VERSION@/$version/g" \
  -e "s/@SHA_ARM@/$(sha aarch64-apple-darwin)/" \
  -e "s/@SHA_INTEL@/$(sha x86_64-apple-darwin)/" \
  packaging/cctabs.rb.in > dist/cctabs.rb
