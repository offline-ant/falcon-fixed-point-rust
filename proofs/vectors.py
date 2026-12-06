#!/usr/bin/env python3
"""Digest of the model's acceptance thresholds on a pinned public input set.

src/sampler.rs (test `proposal_matches_model`) recomputes the same digest
with the Rust `proposal`. Agreement ties fxmodel.proposal, which the
sampler-law bounds analyse, to the shipped integer arithmetic on
4104 * 38 inputs, including domain corners. It is a differential test,
not a proof of equivalence on all inputs.
"""
import hashlib
import struct

import fxmodel as fx
from samplerz import ISIGMA_HI, ISIGMA_LO

LABEL = b"falcon-fx512/sampler-model/v1"
CASES = 4096


def cases():
    stream = hashlib.shake_256(LABEL).digest(16 * CASES)
    for i in range(CASES):
        r, s = struct.unpack_from("<QQ", stream, 16 * i)
        yield r, ISIGMA_LO + s % (ISIGMA_HI - ISIGMA_LO + 1)
    for s in (ISIGMA_LO, ISIGMA_HI):
        for r in (0, 1, 1 << 63, (1 << 64) - 1):
            yield r, s


def digest():
    h = hashlib.shake_256()
    for r, s in cases():
        dss, ccs = fx.scale(s)
        for b in (0, 1):
            for z0 in range(19):
                z, t = fx.proposal(b, z0, r, dss, ccs)
                h.update(struct.pack("<iQ", z, t))
    return h.digest(32)


def rust_digest():
    """The digest pinned in the Rust test, read from the source."""
    import re
    from pathlib import Path
    src = (Path(__file__).resolve().parent.parent / "src/sampler.rs").read_text()
    body = src.split("fn proposal_matches_model()")[1].split("assert_eq!(")[1].split(");")[0]
    return bytes(int(x, 16) for x in re.findall(r"0x([0-9a-f]{2})", body))


if __name__ == "__main__":
    d = digest()
    assert d == rust_digest(), "model digest differs from the one pinned in src/sampler.rs"
    print("model threshold digest %s == digest pinned in src/sampler.rs" % d.hex())
