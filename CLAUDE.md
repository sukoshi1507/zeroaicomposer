# ZeroAIComposer - working notes (created 2026-12-03)

Created for the CardputerZero. Sibling of ../zerotier (canvas, font, widgets, input, fb, screenshot copied from it;
gh0st.rs from ../zeroptimize). Since 0.9.1 the parts with nothing of this app (canvas, fb, gh0st, input, screenshot)
are in `crates/zerostack-platform`, meant to become a shared crate; fonts and widgets stay in ui. Melodies are saved as MIDI (export/midi.rs holds the piece in a text event); music.rs
only reads the old `.fmf`. 0.4.0 (2026-12-04) rewrote the inference, the settings and the studio.

- Parts: network.rs (writes over chords) -> song.rs (forms) -> arrange.rs (four one-note parts) -> synth.rs
  (Bontempi/Chip/FM) or export/ (register logs) -> emu/ (console chips fed those logs). What the app plays on a console
  is what the export holds: keep it so.
- After touching export/chips/ or emu/, compare again with independent players (libretro cores in
  /usr/lib/libretro, libgme) on the files of `--example samples`.
- network.bin and network_data.rs are written by `training/export.py`. `training/teacher.py` is our own. After
  retraining: export, `cargo test`, `--example ours` then `training/compare.py`, and pick the help tune's seeds again
  (every section in a minor key; ui/src/tune.rs). Trained net and data: `training/out/net/`. PyTorch (CPU) in
  `training/.venv`.
- `training/midi/` (vgmusic.com samples: copyrighted music; Nottingham, Weimar, Groove: open licences, see
  THIRD_PARTY.md): aggregate statistics only, never training data, never shipped. Do not process The Session data:
  its licence forbids LLM tools.
- network.bin: input tables, then the table of the chosen pitch, then GRU (inputs, memory), pitch, degree and length
  layers, each row-scaled int8 with float bias; network.rs and export.py must agree.
- `training/import_midi.py`, `finetune.py`, `check_copy.py`: fine-tuning on the owner's MIDI (copyrighted game music).
  On 2026-12-04 the owner took responsibility for publishing the network fine-tuned on them (0.4.0): keep README and
  THIRD_PARTY.md truthful about it, and never commit the files themselves. The teacher-only network is
  `training/out/net/checkpoint.pt`.
  Since 0.5.0 the published network is `training/out/pdmx/` (Game Boy, NES and PDMX scores, owner's decision). Before
  quoting a training run, check that the exported checkpoint is that run's.
- `conductor.rs`: the band section by section, by the temper of each style; check console sounds by ear and the size
  of ROM exports after changing it. Consoles ignore `Score::pads` and `risers`.
- `colour.rs`: echoes, arpeggio, second voice, pads and drums of each style. Consoles ignore `sparks` and `shine`.
- `choose.rs`: `song::compose` keeps the best of several pieces; `--example ours -- DIR N T chosen` measures them.
- `core/surf/`: the surf mode. The game and `ui/surf/` know only a `Track` (instants, lanes, intensity), made by
  `Track::from_tune`, which also gives it its world (`Theme`) and its stages; keep it so: a player of sound files (MP3...)
  is meant to fill a `Track` from analysis later. Change `scores.rs` `RULES` when roads or scoring change.
- Resuming: read `REPRISE.md` first (French). Independent-player checks: `tools/verify/`.
- The app (app/) starts no process and no thread: audio.rs plays what `App::audio()` asks for, main.rs writes on a
  thread what `App::take_work()` hands it (saving and exporting).
- `core/tests/golden.rs`: exports and console sounds as they were; change its values only on purpose.
  Format: `cargo fmt` (rustfmt.toml), checked by CI, with `cargo deny` and Rust 1.89. Map: `docs/ARCHITECTURE.md`.
- The help tune (ui/src/tune.rs): lead written by the network with fixed seeds per section; its tests check bar lines
  against the demo's scenes.
- Test: `mise x rust@stable -- cargo test --release`. Package: `mise x rust@stable -- packaging/build-deb.sh`.
- Never put the device address in committed files.
- Released on GitHub (sukoshi1507/zeroaicomposer) and in the Store (first submission, 0.5.0, merged; later versions
  merge by themselves): `~/AppBuilder/czdev publish --deb dist/...` from the root.
