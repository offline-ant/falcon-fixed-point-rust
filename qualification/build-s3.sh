#!/usr/bin/env bash
# Build only; never opens a serial port. Work outside Lace and the shared SDK.
set -eo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
app=$(realpath -m "${1:?pass an empty build directory}"); mkdir -p "$app"
[[ -z $(ls -A "$app") ]] || { echo "build directory is not empty" >&2; exit 1; }
tc=${LACE_ESP_TOOLCHAIN:-/home/devops/Projects/sn-hardware/prework/emulator}
source "$tc/rust-env.sh"
export CARGO_TARGET_DIR="$app/target" CARGO_WORKSPACE_DIR="$app" CARGO_NET_OFFLINE=true
export ESP_IDF_COMPONENT_MANAGER=false IDF_COMPONENT_MANAGER=0
unset RUSTC_WRAPPER
FALCON_KAT=$(realpath "${FALCON_KAT:-$root/target/corrected/full.kat}")
export FALCON_KAT
(cd "$(dirname "$FALCON_KAT")" && echo "d5857db09cec3fc8cfbb1dc3f6ede8ef69383227affdf33cb7f0d0f0430ed946  $(basename "$FALCON_KAT")" | sha256sum -c -)
cd "$app"
cp -r "$tc/rust-app/.cargo" .; cp "$tc/rust-app/"{build.rs,Cargo.lock} .
cat >Cargo.toml <<TOML
[package]
name="falcon-fixture"
version="0.1.0"
edition="2021"
[[bin]]
name="falcon-fixture"
path="$root/qualification/fixture.rs"
harness=false
[dependencies]
falcon-fx512={path="$root",features=["alloc"]}
esp-idf-sys={version="=0.38.1",features=["native"]}
[build-dependencies]
embuild={version="=0.33.7",features=["espidf"]}
[package.metadata.esp-idf-sys]
esp_idf_components=["main","driver","pthread","esp_psram","esp_timer","vfs"]
[profile.release]
opt-level=3
panic="abort"
TOML
cp /home/devops/Projects/esp-pq/esp/sdkconfig.defaults .
# Keep the versions selected in the pinned app lock; prune unused entries.
cargo metadata --offline --format-version 1 >/dev/null
cargo build --frozen --release -j8
r=$CARGO_TARGET_DIR/xtensa-esp32s3-espidf/release
esptool.py --chip esp32s3 elf2image --flash_size 8MB --flash_mode dio --flash_freq 80m -o "$app/app.bin" "$r/falcon-fixture"
cp "$r/build/"{bootloader.bin,partition-table.bin} "$app/"
