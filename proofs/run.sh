#!/usr/bin/env bash
# Re-run every checked bound. Standard-library Python 3 and the installed
# Lean 4 only; no network, no packages. Each step is bounded to 55 s.
# The last two steps need public traces/keys made by scripts/history.sh and
# scripts/oracle.sh + scripts/keys512.sh (under target/); they are skipped
# with a notice when those files are absent.
set -euo pipefail
unset PYTHONOPTIMIZE  # assertions in the interval scripts are proof obligations
cd "$(dirname "$0")"
run() { echo "== $*"; timeout 55 "$@"; }
run python3 iv.py
run python3 samplerz.py
run python3 finite.py
run python3 isochronous.py
run python3 vectors.py
run python3 ranges.py
run python3 embeddings.py
run python3 primitives.py
run python3 uniform.py
run python3 composition.py
if command -v lean >/dev/null; then
    run lean Product.lean
    run lean Reduction.lean
    echo "Reduction.lean accepted by $(lean --version | cut -d, -f1)"
else
    echo "lean not installed: Reduction.lean NOT checked"
fi
if [[ -f ../target/history/rust.bin ]]; then
    run python3 replay.py ../target/history/rust.bin
    run python3 keycert.py ../target/history/rust.bin
else
    echo "no target/history/rust.bin: replay and trace-key certificates skipped"
fi
if [[ -f ../target/corrected/keys512.kat ]]; then
    run python3 keycert.py ../target/corrected/full.kat
    run python3 keycert.py ../target/corrected/keys512.kat
else
    echo "no target/corrected/keys512.kat: 512-key certificates skipped"
fi
