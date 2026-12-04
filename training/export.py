# SPDX-License-Identifier: MIT
"""Puts the trained network into the app:

  crates/zeroaicomposer-core/src/network.bin       the weights, int8 with one scale per row
  crates/zeroaicomposer-core/src/network_data.rs   the sizes, and the chords and tempos of the teacher
  crates/zeroaicomposer-core/tests/network.txt     steps and what PyTorch finds for them, to check the Rust port

and says how much the rounding to int8 costs.

usage: .venv/bin/python export.py [--net DIR]
"""
import argparse
import os
import random

import numpy as np
import torch

import network
import teacher
import train

HERE = os.path.dirname(os.path.abspath(__file__))
CORE = os.path.join(HERE, "..", "crates", "zeroaicomposer-core")


def quantise(table):
    """Each row in int8, with the factor that brings it back."""
    scale = (np.abs(table).max(axis=1) / 127.0).astype(np.float32)
    scale = np.where(scale > 0, scale, np.float32(1.0))
    return np.rint(table / scale[:, None]).astype(np.int8), scale


def parts(state):
    """The tables in the order the file holds them; the linear layers with their bias."""
    n = lambda key: state[key].numpy().astype(np.float32)
    tables = [f"emb.{name}.weight" for name, _ in network.INPUTS] + ["emb_pitch2.weight"]
    layers = [("gru.weight_ih_l0", "gru.bias_ih_l0"), ("gru.weight_hh_l0", "gru.bias_hh_l0"),
              ("head_pitch.weight", "head_pitch.bias"), ("head_degree.weight", "head_degree.bias"),
              ("head_duration.weight", "head_duration.bias")]
    return [(k, n(k), None, None) for k in tables] + [(w, n(w), b, n(b)) for w, b in layers]


@torch.no_grad()
def reference(net, rows):
    """What PyTorch finds step by step with the rounded weights: the Rust port must find the same."""
    pitch, duration = net(torch.tensor([rows], dtype=torch.long))
    return zip(pitch[0].tolist(), duration[0].tolist())


def rust_chords(progression):
    return "[" + ", ".join(f"({r}, {teacher.KINDS.index(k)})" for r, k in progression) + "]"


def data_rs():
    out = ["// Written by training/export.py: do not edit.", ""]
    out += [f"pub const E: usize = {network.E};", f"pub const HIDDEN: usize = {network.H};", f"pub const EP: usize = {network.EP};",
            f"pub const PITCHES: usize = {network.PITCHES};", f"pub const LOW: i8 = {network.LOW};",
            "/// Number of values of each input of a step.",
            f"pub const INPUTS: [usize; {len(network.INPUTS)}] = [{', '.join(str(n) for _, n in network.INPUTS)}];", "",
            "pub struct Style {", "    pub bpm: (u16, u16),", "    pub swing: u8,", "    /// First of its modes in [`MODES`], and how many.",
            "    pub first_mode: usize,", "    pub modes: usize,", "}", "",
            "/// Chords are (root, kind), the kind as an index into `arrange::KINDS`.", "pub struct Mode {", "    pub tonic: (u8, u8),",
            "    pub a: &'static [[(u8, u8); 8]],", "    pub b: &'static [[(u8, u8); 8]],", "}", "",
            f"pub const STYLES: [Style; {len(teacher.STYLES)}] = ["]
    first = 0
    for s in teacher.STYLES:
        out.append(f"    Style {{ bpm: ({s.bpm[0]}, {s.bpm[1]}), swing: {s.swing}, first_mode: {first}, modes: {len(s.modes)} }}, // {s.name}")
        first += len(s.modes)
    out += ["];", "", f"pub const MODES: [Mode; {len(network.MODES)}] = ["]
    for s, m in network.MODES:
        style, mode = teacher.STYLES[s], teacher.STYLES[s].modes[m]
        t = teacher.tonic_of(style, mode)
        out += ["    Mode {", f"        tonic: ({t[0]}, {teacher.KINDS.index(t[1])}),",
                f"        a: &[{', '.join(rust_chords(p) for p in mode.a)}],",
                f"        b: &[{', '.join(rust_chords(p) for p in mode.b)}],", "    },"]
    out += ["];", ""]
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--net", default=os.path.join(HERE, "out", "net"))
    a = ap.parse_args()
    state = torch.load(os.path.join(a.net, "checkpoint.pt"), weights_only=True)["net"]
    blob, rounded = bytearray(), {}
    for name, m, bias_name, bias in parts(state):
        q, scale = quantise(m)
        blob += scale.astype("<f4").tobytes() + q.tobytes()
        rounded[name] = q.astype(np.float32) * scale[:, None]
        if bias_name:
            blob += bias.astype("<f4").tobytes()
            rounded[bias_name] = bias
    with open(os.path.join(CORE, "src", "network.bin"), "wb") as f:
        f.write(blob)
    with open(os.path.join(CORE, "src", "network_data.rs"), "w") as f:
        f.write(data_rs())

    net = network.Net()
    net.load_state_dict(state)
    held = train.Pieces(1600, 2, os.path.join(a.net, "held.npz"))
    exact = train.validate(net, held)
    net.load_state_dict({**state, **{k: torch.from_numpy(v) for k, v in rounded.items()}})
    after = train.validate(net, held)
    print(f"{len(blob)} bytes of weights")
    print(f"loss on unseen pieces (pitch, duration): float {exact[0]:.4f} {exact[1]:.4f}, int8 {after[0]:.4f} {after[1]:.4f}")

    rng = random.Random(5)
    lines = []
    for style in (0, 7, 15):
        rows = network.encode(teacher.piece(style, rng), 0)[:40]
        lines.append("piece")
        for row, (pitch, duration) in zip(rows, reference(net.eval(), rows)):
            inputs = " ".join(str(v) for v in row[:len(network.INPUTS) + 1])
            lines.append(f"{inputs} | {' '.join(f'{v:.5f}' for v in pitch)} | {' '.join(f'{v:.5f}' for v in duration)}")
    os.makedirs(os.path.join(CORE, "tests"), exist_ok=True)
    with open(os.path.join(CORE, "tests", "network.txt"), "w") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
