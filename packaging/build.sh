#!/bin/bash
# Build the release archives, Homebrew bottles, checksums and Homebrew formula into dist/.
set -euo pipefail
cd "$(dirname "$0")/.."

version="$(cargo metadata --no-deps --locked --format-version 1 | jq -r '.packages[0].version')"
rm -rf dist
mkdir dist

targets=(aarch64-apple-darwin x86_64-apple-darwin)
cargo build --release --locked "${targets[@]/#/--target=}"

for target in "${targets[@]}"; do
  stage="$(mktemp -d)"
  cp "${CARGO_TARGET_DIR:-target}/$target/release/cctabs" LICENSE README.md "$stage"
  tar -czf "dist/cctabs-$version-$target.tar.gz" -C "$stage" cctabs LICENSE README.md
  mv "$stage/cctabs" "$stage/cctabs.bin"

  # A bottle is the same files, laid out as Homebrew installs them.
  case "$target" in
    aarch64-*) tag=arm64_big_sur ;;
    *) tag=big_sur ;;
  esac
  keg="$stage/cctabs/$version"
  mkdir -p "$keg/bin"
  mv "$stage/cctabs.bin" "$keg/bin/cctabs"
  mv "$stage/LICENSE" "$stage/README.md" "$keg"
  tar -czf "dist/cctabs-$version.$tag.bottle.tar.gz" -C "$stage" cctabs
  rm -rf "$stage"
done

(cd dist && shasum -a 256 ./*.tar.gz | sed 's|\./||' > SHA256SUMS)
sha() { awk -v f="cctabs-$version$1.tar.gz" '$2 == f { print $1 }' dist/SHA256SUMS; }
sed -e "s/@VERSION@/$version/g" \
  -e "s/@SHA_ARM@/$(sha -aarch64-apple-darwin)/" \
  -e "s/@SHA_INTEL@/$(sha -x86_64-apple-darwin)/" \
  -e "s/@BOTTLE_ARM@/$(sha .arm64_big_sur.bottle)/" \
  -e "s/@BOTTLE_INTEL@/$(sha .big_sur.bottle)/" \
  packaging/cctabs.rb.in > dist/cctabs.rb
