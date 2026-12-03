#!/bin/sh
# Builds the test plug-ins as Linux VST3 bundles in target/vst3/:
# OxbeatTestGain.vst3 (an effect) and OxbeatTestSynth.vst3 (an instrument).
# Then run Oxbeat's plug-in tests with
#   OXBEAT_TEST_VST3=$PWD/tools/test-vst3/target/vst3 cargo test plugin
set -e
cd "$(dirname "$0")"
for kind in Gain Synth; do
    if [ "$kind" = Synth ]; then features="--features synth"; else features=""; fi
    cargo build --release $features --target-dir "target/$kind"
    dir="target/vst3/OxbeatTest$kind.vst3/Contents/x86_64-linux"
    mkdir -p "$dir"
    cp "target/$kind/release/liboxbeat_test_vst3.so" "$dir/OxbeatTest$kind.so"
done
echo "$PWD/target/vst3"
