# SPDX-License-Identifier: MIT
"""Our network and the way a piece is turned into what it reads. It writes one note at a time over chords it is given:
a GRU step, then the pitch, then a duration that depends on the chosen pitch.

The pitch has two heads added together: one over the pitches themselves, one over the distance to the root of the
chord, so that what is learned over one chord holds over the others.
"""
import torch
from torch import nn

import teacher

LOW, HIGH = teacher.LOW, teacher.HIGH
PITCHES = HIGH - LOW + 2  # 0 = rest, then LOW..HIGH
DURATIONS = len(teacher.DURATIONS)
KINDS = len(teacher.KINDS)
MODES = [(s, m) for s, style in enumerate(teacher.STYLES) for m in range(len(style.modes))]

E, H, EP = 48, 160, 24

# the inputs of one step, in this order: name and number of values
INPUTS = (("pitch", PITCHES + 1), ("duration", DURATIONS + 1), ("beat", teacher.BAR), ("bar", teacher.SECTION_BARS),
          ("section", len(teacher.SECTIONS)), ("mode", len(MODES)), ("root", 12), ("kind", KINDS),
          ("next_root", 12), ("next_kind", KINDS), ("degree", 13))
COLUMNS = len(INPUTS) + 3  # then: pitch to write, duration to write, whether it counts


def degree(token, root):
    """Where a pitch token stands above the root of a chord; 12 for a rest or the start."""
    return (token - 1 + LOW - root) % 12 if 0 < token < PITCHES else 12


def encode(piece, mode):
    """One row per note. The first six bars of A' and of the last A are copies of A: they are read, not learned."""
    rows, at, previous, previous_dur = [], 0, PITCHES, DURATIONS
    mode_id = MODES.index((piece.style, mode))
    for pitch, dur in piece.notes:
        bar = at // teacher.BAR
        section, inside = divmod(bar, teacher.SECTION_BARS)
        root, kind = piece.chords[bar]
        next_root, next_kind = piece.chords[min(bar + 1, len(piece.chords) - 1)]
        token = 0 if pitch is None else pitch - LOW + 1
        d = teacher.DURATIONS.index(dur)
        copied = section in (1, 3) and inside < 6
        rows.append((previous, previous_dur, at % teacher.BAR, inside, section, mode_id, root,
                     teacher.KINDS.index(kind), next_root, teacher.KINDS.index(next_kind), degree(previous, root),
                     token, d, 0 if copied else 1))
        previous, previous_dur, at = token, d, at + dur
    return rows


class Net(nn.Module):
    def __init__(self):
        super().__init__()
        self.emb = nn.ModuleDict({name: nn.Embedding(n, E) for name, n in INPUTS})
        for e in self.emb.values():
            nn.init.normal_(e.weight, std=0.3)
        self.gru = nn.GRU(E, H, batch_first=True)
        self.head_pitch = nn.Linear(H, PITCHES)
        self.head_degree = nn.Linear(H, 12)
        self.emb_pitch2 = nn.Embedding(PITCHES, EP)
        nn.init.normal_(self.emb_pitch2.weight, std=0.3)
        self.head_duration = nn.Linear(H + EP, DURATIONS)
        # which of the twelve degrees each pitch token is, for each root
        table = [[degree(t, r) for t in range(1, PITCHES)] for r in range(12)]
        self.register_buffer("degrees", torch.tensor(table))

    def forward(self, x):
        """x: [batch, time, COLUMNS] long. Returns pitch and duration logits."""
        s = sum(self.emb[name](x[..., i]) for i, (name, _) in enumerate(INPUTS))
        h, _ = self.gru(s)
        pitch = self.head_pitch(h)
        by_degree = self.head_degree(h)
        roots = x[..., 6]
        moved = torch.gather(by_degree, 2, self.degrees[roots])
        pitch = torch.cat((pitch[..., :1], pitch[..., 1:] + moved), -1)
        target = x[..., len(INPUTS)]
        duration = self.head_duration(torch.cat((h, self.emb_pitch2(target)), -1))
        return pitch, duration
