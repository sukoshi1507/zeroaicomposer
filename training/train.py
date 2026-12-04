# SPDX-License-Identifier: MIT
"""Trains the network on pieces of the teacher.

usage: .venv/bin/python train.py [--pieces N] [--epochs N] [--out DIR] [--resume]
"""
import argparse
import math
import multiprocessing
import os
import random
import time

import numpy as np
import torch
from torch.nn import functional as F

import network
import teacher

HERE = os.path.dirname(os.path.abspath(__file__))


def batch_of_pieces(job):
    seed, count = job
    rng = random.Random(seed)
    rows, lengths = [], []
    for i in range(count):
        style = i % len(teacher.STYLES)
        # the mode is picked here so that the network can be told which it is
        s = teacher.STYLES[style]
        m = rng.randrange(len(s.modes))
        only = teacher.Style(**{**s.__dict__, "modes": [s.modes[m]]})
        teacher.STYLES[style] = only
        try:
            p = teacher.piece(style, rng)
        finally:
            teacher.STYLES[style] = s
        teacher.check(p)
        encoded = network.encode(p, m)
        rows.extend(encoded)
        lengths.append(len(encoded))
    return np.array(rows, dtype=np.uint8), np.array(lengths, dtype=np.int32)


class Pieces:
    def __init__(self, count, seed, path):
        if not os.path.exists(path):
            started = time.time()
            jobs = [(seed * 100_000 + i, 800) for i in range(math.ceil(count / 800))]
            with multiprocessing.Pool(os.cpu_count()) as pool:
                parts = pool.map(batch_of_pieces, jobs)
            np.savez(path, rows=np.concatenate([p[0] for p in parts]), lengths=np.concatenate([p[1] for p in parts]))
            print(f"the teacher wrote {sum(len(p[1]) for p in parts)} pieces in {time.time() - started:.0f} s", flush=True)
        data = np.load(path)
        self.rows, self.lengths = data["rows"], data["lengths"]
        self.starts = np.concatenate(([0], np.cumsum(self.lengths)[:-1]))

    def batches(self, size, rng):
        """Pieces of about the same length together, in a new order each time."""
        order = np.argsort(self.lengths + rng.uniform(0, 24, len(self.lengths)))
        groups = [order[i:i + size] for i in range(0, len(order) - size + 1, size)]
        for g in rng.permutation(len(groups)):
            yield self.batch(groups[g])

    def batch(self, which):
        longest = self.lengths[which].max()
        x = np.zeros((len(which), longest, network.COLUMNS), dtype=np.int64)
        for i, p in enumerate(which):
            x[i, :self.lengths[p]] = self.rows[self.starts[p]:self.starts[p] + self.lengths[p]]
        return torch.from_numpy(x)  # padding does not count: its last column is 0


def losses(net, x):
    pitch, duration = net(x)
    n = len(network.INPUTS)
    mask = x[..., n + 2].bool()
    return (F.cross_entropy(pitch[mask], x[..., n][mask]), F.cross_entropy(duration[mask], x[..., n + 1][mask]))


@torch.no_grad()
def validate(net, data):
    net.eval()
    rng = np.random.default_rng(0)
    totals = [losses(net, x) for x in data.batches(128, rng)]
    net.train()
    return tuple(float(sum(t[i] for t in totals) / len(totals)) for i in range(2))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pieces", type=int, default=160_000)
    ap.add_argument("--epochs", type=int, default=12)
    ap.add_argument("--batch", type=int, default=64)
    ap.add_argument("--lr", type=float, default=5e-3)
    ap.add_argument("--out", default=os.path.join(HERE, "out", "net"))
    ap.add_argument("--resume", action="store_true")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    torch.set_num_threads(4)
    torch.manual_seed(2026)
    train = Pieces(a.pieces, 1, os.path.join(a.out, f"train_{a.pieces}.npz"))
    held = Pieces(1600, 2, os.path.join(a.out, "held.npz"))
    net = network.Net()
    print(f"{sum(p.numel() for p in net.parameters())} parameters, {len(train.rows)} notes to learn from", flush=True)
    per_epoch = len(train.lengths) // a.batch
    optimiser = torch.optim.AdamW(net.parameters(), lr=a.lr, weight_decay=0.01)
    schedule = torch.optim.lr_scheduler.OneCycleLR(optimiser, a.lr, total_steps=per_epoch * a.epochs, pct_start=0.05,
                                                   anneal_strategy="cos", final_div_factor=200)
    first = 0
    checkpoint = os.path.join(a.out, "checkpoint.pt")
    if a.resume and os.path.exists(checkpoint):
        state = torch.load(checkpoint, weights_only=True)
        net.load_state_dict(state["net"])
        optimiser.load_state_dict(state["optimiser"])
        schedule.load_state_dict(state["schedule"])
        first = state["epoch"]
    started = time.time()
    for epoch in range(first, a.epochs):
        running, count, since = 0.0, 0, time.time()
        for x in train.batches(a.batch, np.random.default_rng(100 + epoch)):
            pitch, duration = losses(net, x)
            optimiser.zero_grad(set_to_none=True)
            (pitch + duration).backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            optimiser.step()
            schedule.step()
            running += float((pitch + duration).detach())
            count += 1
            if count % 200 == 0 or count == per_epoch:
                print(f"epoch {epoch + 1}/{a.epochs} step {count}/{per_epoch}  loss {running / count:.3f}  "
                      f"{(time.time() - since) / count * 1000:.0f} ms/step  {(time.time() - started) / 60:.1f} min", flush=True)
        pitch, duration = validate(net, held)
        print(f"== epoch {epoch + 1}: unseen pieces, pitch {pitch:.3f}  duration {duration:.3f}", flush=True)
        torch.save({"net": net.state_dict(), "optimiser": optimiser.state_dict(), "schedule": schedule.state_dict(),
                    "epoch": epoch + 1}, checkpoint + ".new")
        os.replace(checkpoint + ".new", checkpoint)


if __name__ == "__main__":
    main()
