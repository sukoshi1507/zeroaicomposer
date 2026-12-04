# SPDX-License-Identifier: MIT
"""Takes the network the teacher trained and lets it hear the pieces of `import_midi.py` as well. Half of every batch
is still the teacher's, so that the other styles are not forgotten. The epoch kept is the one that does best on the
files set aside, as long as it has not got much worse on the teacher's own pieces.

usage: .venv/bin/python finetune.py --own DIR [--epochs N] [--lr X]
"""
import argparse
import os

import numpy as np
import torch

import network
import train

HERE = os.path.dirname(os.path.abspath(__file__))
BASE = os.path.join(HERE, "out", "net")
MAY_LOSE = 0.25  # of loss on the teacher's pieces, pitch and length together


def style_of(data):
    """The style of each piece, from the mode its first step names."""
    return np.array([network.MODES[data.rows[at, 5]][0] for at in data.starts])


@torch.no_grad()
def all_of(net, data):
    """Loss (pitch and length together) on the pieces set aside: style by style, then the mean of the styles."""
    net.eval()
    styles = style_of(data)
    each = {int(s): float(sum(train.losses(net, data.batch(np.flatnonzero(styles == s))))) for s in np.unique(styles)}
    net.train()
    return sum(each.values()) / len(each), each


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--own", required=True, help="the folder import_midi.py wrote")
    ap.add_argument("--epochs", type=int, default=30)
    ap.add_argument("--lr", type=float, default=5e-4)
    a = ap.parse_args()
    kept = os.path.join(a.own, "checkpoint.pt")
    if os.path.exists(kept):
        os.replace(kept, kept + ".old")  # what a run leaves behind is that run's, or nothing
    torch.set_num_threads(4)
    torch.manual_seed(2026)
    heard = train.Pieces(0, 0, os.path.join(a.own, "midi_train.npz"))
    unheard = train.Pieces(0, 0, os.path.join(a.own, "midi_held.npz"))
    taught = train.Pieces(320_000, 1, os.path.join(BASE, "train_320000.npz"))
    exam = train.Pieces(1600, 2, os.path.join(BASE, "held.npz"))
    net = network.Net()
    net.load_state_dict(torch.load(os.path.join(BASE, "checkpoint.pt"), weights_only=True)["net"])
    (theirs, before), ours = all_of(net, unheard), sum(train.validate(net, exam))
    print(f"before: files set aside {theirs:.3f}, teacher {ours:.3f}", flush=True)
    # a style with few pieces is drawn more often than its share, not as often as the big ones
    styles = style_of(heard)
    count = np.bincount(styles)
    chance = 1 / np.sqrt(count[styles])
    chance /= chance.sum()
    steps = len(heard.lengths) // 32
    optimiser = torch.optim.AdamW(net.parameters(), lr=a.lr, weight_decay=0.01)
    schedule = torch.optim.lr_scheduler.CosineAnnealingLR(optimiser, steps * a.epochs, eta_min=a.lr / 20)
    rng = np.random.default_rng(5)
    best, chosen = theirs, None
    for epoch in range(1, a.epochs + 1):
        for _ in range(steps):
            x = heard.batch(rng.choice(len(heard.lengths), 32, p=chance))
            other = taught.batch(rng.integers(0, len(taught.lengths), 32))
            loss = sum(train.losses(net, x)) + sum(train.losses(net, other))
            optimiser.zero_grad(set_to_none=True)
            (loss / 2).backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            optimiser.step()
            schedule.step()
        (midi, each), own = all_of(net, unheard), sum(train.validate(net, exam))
        keep = midi < best and own <= ours + MAY_LOSE
        print(f"epoch {epoch}: files set aside {midi:.3f}, teacher {own:.3f}{'  kept' if keep else ''}", flush=True)
        if keep:
            best = midi
            torch.save({"net": net.state_dict(), "epoch": epoch}, kept)
            chosen = (epoch, midi, own, each)

    if chosen is None:
        raise SystemExit("no epoch was kept: nothing to export")
    epoch, midi, own, each = chosen
    print(f"kept epoch {epoch}: files set aside {theirs:.3f} -> {midi:.3f}, teacher {ours:.3f} -> {own:.3f}")
    for s in sorted(each):
        print(f"  style {s:2d}: {before[s]:.2f} -> {each[s]:.2f}  ({count[s] if s < len(count) else 0} pieces to learn from)")


if __name__ == "__main__":
    main()
