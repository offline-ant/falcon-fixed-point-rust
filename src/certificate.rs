//! The C workstream's C512-Q8-v1 post-NTRU certificate (`../c/CONTRACT.md`).
//! Everything here is integer; this test consumes no sampler bytes. The table
//! is the certified output of `python3 ../c/qual/roots.py` (quarter wave,
//! nearest Q24, half-angle integer interval construction). It is indexed
//! only by the public coefficient index and public root number.

const N: usize = 512;
const Q: u64 = 12289;
const S: u64 = 65536;
#[rustfmt::skip]
const COS: [i32; 257] = [
	16777216, 16776900, 16775953, 16774374, 16772163, 16769321, 16765847, 16761743,
	16757007, 16751640, 16745643, 16739015, 16731757, 16723869, 16715352, 16706205,
	16696429, 16686025, 16674992, 16663331, 16651044, 16638129, 16624588, 16610420,
	16595628, 16580211, 16564169, 16547504, 16530216, 16512305, 16493773, 16474620,
	16454846, 16434454, 16413442, 16391812, 16369565, 16346702, 16323224, 16299131,
	16274424, 16249104, 16223173, 16196631, 16169479, 16141719, 16113350, 16084375,
	16054795, 16024610, 15993821, 15962431, 15930439, 15897848, 15864658, 15830871,
	15796488, 15761510, 15725939, 15689776, 15653022, 15615678, 15577747, 15539229,
	15500126, 15460440, 15420172, 15379323, 15337895, 15295889, 15253308, 15210152,
	15166424, 15122124, 15077256, 15031819, 14985817, 14939251, 14892122, 14844432,
	14796184, 14747378, 14698017, 14648103, 14597637, 14546622, 14495059, 14442951,
	14390298, 14337104, 14283370, 14229098, 14174291, 14118950, 14063077, 14006675,
	13949745, 13892291, 13834313, 13775814, 13716797, 13657263, 13597215, 13536656,
	13475586, 13414009, 13351928, 13289343, 13226258, 13162675, 13098597, 13034026,
	12968963, 12903413, 12837376, 12770857, 12703856, 12636378, 12568423, 12499995,
	12431097, 12361731, 12291899, 12221604, 12150850, 12079638, 12007971, 11935852,
	11863283, 11790268, 11716809, 11642909, 11568571, 11493797, 11418590, 11342953,
	11266890, 11190402, 11113493, 11036165, 10958422, 10880266, 10801701, 10722729,
	10643353, 10563577, 10483403, 10402834, 10321873, 10240524, 10158790, 10076672,
	9994176, 9911303, 9828057, 9744441, 9660458, 9576112, 9491405, 9406340,
	9320922, 9235152, 9149035, 9062573, 8975771, 8888630, 8801154, 8713348,
	8625213, 8536753, 8447972, 8358873, 8269459, 8179734, 8089701, 7999364,
	7908725, 7817788, 7726557, 7635036, 7543226, 7451133, 7358759, 7266109,
	7173184, 7079990, 6986529, 6892805, 6798821, 6704582, 6610090, 6515349,
	6420363, 6325135, 6229669, 6133968, 6038037, 5941878, 5845495, 5748893,
	5652074, 5555042, 5457801, 5360355, 5262706, 5164860, 5066819, 4968587,
	4870169, 4771567, 4672785, 4573827, 4474698, 4375399, 4275936, 4176312,
	4076531, 3976596, 3876512, 3776281, 3675909, 3575398, 3474752, 3373976,
	3273072, 3172046, 3070900, 2969638, 2868265, 2766783, 2665197, 2563511,
	2461729, 2359854, 2257890, 2155841, 2053710, 1951503, 1849222, 1746871,
	1644455, 1541976, 1439440, 1336849, 1234209, 1131521, 1028791, 926023,
	823219, 720384, 617523, 514638, 411733, 308814, 205882, 102943,
	0,
];

fn cos(phase: usize) -> i32 {
    let t = phase & 1023;
    let j = t.min(1024 - t);
    if j <= 256 {
        COS[j]
    } else {
        -COS[512 - j]
    }
}

// abs(component) <= 512*128*2^24 = 2^40; enclose the true magnitude,
// including table rounding, in squared units of 1/65536.
fn component(x: i64) -> (u64, u64) {
    let v = x.unsigned_abs();
    let lo = v.saturating_sub(32768) / S;
    let hi = (v + 32768).div_ceil(S);
    (lo * lo, hi * hi)
}

// ceil((Q*S)^2/d). This runs at key import (not just one-off keygen),
// so avoid issuing an integer divide with a secret divisor. Fixed long
// division: before incorporating each bit r < d; d <= 4*(2^24)^2.
fn dual_bound(d: u64) -> u64 {
    const NUM: u64 = (Q * S) * (Q * S);
    let (mut t, mut r) = (0, 0);
    for i in (0..60).rev() {
        r = (r << 1) | ((NUM >> i) & 1);
        // Hide the integer bit, not the bool. Without this hint LLVM
        // converted the masked subtraction into jumps (see TIMING.md).
        let ge = core::hint::black_box(u64::from(r >= d));
        r = r.wrapping_sub(d & ge.wrapping_neg());
        t = (t << 1) | ge;
    }
    t + u64::from(r != 0)
}

pub(crate) fn accepts(polys: [&[i8; N]; 4]) -> bool {
    let mut ok = true;
    let mut dual = 0;
    for k in (1..N).step_by(2) {
        let (mut re, mut im) = ([0i64; 4], [0i64; 4]);
        for j in 0..N {
            let phase = k * j;
            let c = i64::from(cos(phase));
            // cos(theta - pi/2) = sin(theta).
            let s = i64::from(cos(phase + 768));
            for i in 0..4 {
                let a = i64::from(polys[i][j]);
                re[i] += c * a;
                im[i] += s * a;
            }
        }
        let (mut lo, mut hi) = ([0; 4], [0; 4]);
        for i in 0..4 {
            let (lr, ur) = component(re[i]);
            let (li, ui) = component(im[i]);
            lo[i] = lr + li;
            hi[i] = ur + ui;
        }
        let dl = lo[0] + lo[1];
        let dh = hi[0] + hi[1];
        // Sums before comparison fit: each upper component is at most
        // (2^24 + 1)^2. In particular 576*dl < 2^60. The lower bound
        // clamp ensures each term <= 16*Q*S, even on rejected inputs.
        // Accumulate failures to avoid exposing the first failing root.
        ok &= (hi[0] <= S * 255 * 255) & (hi[1] <= S * 255 * 255);
        ok &= (hi[2] <= S * 3500 * 3500) & (hi[3] <= S * 3500 * 3500);
        ok &= (16 * dl >= Q * S) & (dh <= 16 * Q * S);
        ok &= hi[2] + hi[3] <= 576 * dl;
        dual += dual_bound(dl.max(Q * S / 16));
        crate::wipe::scrub(&mut re);
        crate::wipe::scrub(&mut im);
        crate::wipe::scrub(&mut lo);
        crate::wipe::scrub(&mut hi);
    }
    ok & (dual <= 256 * 16822 * S)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directional_rounding_edges() {
        for (x, expected) in [
            (0, (0, 1)),
            (32768, (0, 1)),
            (32769, (0, 4)),
            (98303, (0, 4)),
            (98304, (1, 4)),
            (98305, (1, 9)),
        ] {
            assert_eq!(component(x), expected);
            assert_eq!(component(-x), expected);
        }
        for d in [Q * S / 16, Q * S, Q * S + 1, 16 * Q * S] {
            assert_eq!(dual_bound(d), ((Q * S) * (Q * S)).div_ceil(d));
        }
        assert!(!accepts([&[0; N]; 4]));
        assert!(!accepts([&[i8::MIN; N]; 4]));
        assert_eq!(
            [cos(0), cos(256), cos(512), cos(768), cos(1024)],
            [1 << 24, 0, -(1 << 24), 0, 1 << 24]
        );
    }
}
