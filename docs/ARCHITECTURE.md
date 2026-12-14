# How ZeroAIComposer is put together

    settings ──> network ──> song + choose ──> Tune ──> arrange ──> Score
                                                │                     │
                                                │                     ├─> synth ────────────────┐
                                                │                     ├─> export/chips, vgm ──┐ │
                                                │                     │                       │ │
                                                │                     │      files <──────────┤ │
                                                │                     └─> emu <───────────────┘ │
                                                │                           │                   │
                                                │                           └──> sound <────────┘
                                                └─> surf::Track ──> ui/surf

A `Tune` is the melody and how it is to be heard; it is what is saved (a text event in the MIDI file). `arrange` makes
the parts of a band from it (`conductor` section by section, `colour` by style). The sounds of the app go through
`synth`; a console sound goes through the register log an export holds, then through the emulated chip in `emu`, so
that what is heard is what the file plays.

## Crates

| Crate | What is in it |
|---|---|
| `zeroaicomposer-core` | everything that draws nothing: the network, pieces and their files, sound, exports, emulators, the surf game |
| `zeroaicomposer-ui` | the 320x170 screens, fonts, the help demo and its tune, the 3D surf |
| `zerostack-platform` | the CardputerZero with nothing of this app: canvas, framebuffer, keyboard, Gh0st OS shell, screenshots |
| `zeroaicomposer-app` | the binary: state and keys (`app/`), the main loop, audio, command line, captures, benchmarks |

`zerostack-cardputer3d` (pinned by commit) gives the 3D of the help and the synthesiser's sample rate.

## The main loop

`App` holds the state and starts nothing, so that tests drive it key by key with a clock of their own. `main.rs` reads
the keys and hands them over, then does what the app says is wanted: the sound of `App::audio()` (made on a thread,
played through `pw-cat` or `aplay`), the melody of `App::take_work()` (saved and exported on a thread), and a new
picture when `take_dirty()` says so.

## Invariants

- `network.bin`'s layout is written by `training/export.py` and read by `network.rs`; `tests/network.rs` compares with
  PyTorch.
- What the app plays on a console is what the export holds (`tests/golden.rs` notices a change).
- The surf game and its screen know a `Track` only, so that something else than a `Tune` can fill one.
