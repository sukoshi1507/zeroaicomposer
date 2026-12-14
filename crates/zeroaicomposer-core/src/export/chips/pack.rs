// SPDX-License-Identifier: MIT
//! The register stream the players read, and how it is packed to fit a cartridge.

use super::*;

pub(super) fn stream(frames: &Frames) -> Vec<u8> {
    let mut out = Vec::new();
    let mut now = 0;
    for (&at, writes) in frames {
        let mut wait = at - now;
        while wait > 0 {
            let w = wait.min(255);
            out.extend([WAIT, w as u8]);
            wait -= w;
        }
        now = at;
        for &(r, v) in writes {
            out.extend([r, v]);
        }
    }
    out.extend([WAIT, BREATH as u8, AGAIN]);
    out
}

/// The shortest repeat worth a call, the longest one a call can say, and how far back candidates are tried.
pub(super) const SHORTEST: usize = 3;

pub(super) const LONGEST: usize = 254;

pub(super) const TRIES: usize = 512;

/// A stream with what comes back said once: a run of entries heard before is replaced by a call to it. `base` is the
/// address of the first byte. A call only ever reaches entries written out in full, so the players need no stack.
pub(super) fn packed(data: &[u8], base: u16) -> Vec<u8> {
    let (pairs, odd) = data.as_chunks::<2>();
    // the entries of the result, two bytes each; a call takes two of them and is not written out in full
    let mut out: Vec<([u8; 2], bool)> = Vec::new();
    let mut seen: HashMap<[[u8; 2]; SHORTEST], Vec<usize>> = HashMap::new();
    let mut i = 0;
    while i < pairs.len() {
        let (mut long, mut from) = (0, 0);
        if let Some(at) = pairs.get(i..i + SHORTEST).and_then(|k| seen.get(k)) {
            for &j in at.iter().rev().take(TRIES) {
                let n = out[j..].iter().zip(&pairs[i..]).take(LONGEST).take_while(|(o, p)| o.1 && o.0 == **p).count();
                if n > long {
                    (long, from) = (n, j);
                }
            }
        }
        if long >= SHORTEST {
            let address = (base + 2 * from as u16).to_le_bytes();
            out.extend([([CALL, long as u8], false), (address, false)]);
            i += long;
            continue;
        }
        out.push((pairs[i], true));
        i += 1;
        if let Some(start) = out.len().checked_sub(SHORTEST) {
            if out[start..].iter().all(|o| o.1) {
                seen.entry(std::array::from_fn(|k| out[start + k].0)).or_default().push(start);
            }
        }
    }
    let mut bytes: Vec<u8> = out.iter().flat_map(|o| o.0).collect();
    // the odd byte at the end: start again
    bytes.extend(odd);
    bytes
}
