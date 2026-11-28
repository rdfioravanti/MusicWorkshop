# MusicWorkshop

MusicWorkshop is a native desktop MIDI sequencer written in Rust. It provides multi-track sequencing across Piano, Synth, and Drum tracks, per-measure time signatures (including odd and changing meters), measure insertion and deletion with automatic note shifting, direct left/right note edge dragging, per-note fade-in/fade-out and curve shaping, chord and progression stamping, live play and real-time note recording via UI or computer keyboard, and Standard MIDI File (`.mid`) export.

It builds with no web runtime to a single native binary (`MusicWorkshop` / `MusicWorkshop.exe` from `Cargo.toml`).

**Author:** Richard Fioravanti

**Version:** 0.1.0

**Language:** Rust (edition 2021)

**Platforms:** Windows · Linux · macOS

## Contents

* [What it does](https://www.google.com/search?q=%23what-it-does)
* [Features](https://www.google.com/search?q=%23features)
* [Getting started](https://www.google.com/search?q=%23getting-started)
* [Using the app](https://www.google.com/search?q=%23using-the-app)
* [Transport, measures & time signatures](https://www.google.com/search?q=%23transport-measures--time-signatures)
* [Note grid & editing](https://www.google.com/search?q=%23note-grid--editing)
* [Live play, recording & keyboard shortcuts](https://www.google.com/search?q=%23live-play-recording--keyboard-shortcuts)
* [Chords, progressions & MIDI export](https://www.google.com/search?q=%23chords-progressions--midi-export)


* [Defaults & reference](https://www.google.com/search?q=%23defaults--reference)
* [Project layout](https://www.google.com/search?q=%23project-layout)
* [Under the hood](https://www.google.com/search?q=%23under-the-hood)
* [Building from source](https://www.google.com/search?q=%23building-from-source)
* [Running the tests](https://www.google.com/search?q=%23running-the-tests)
* [Copyright & license](https://www.google.com/search?q=%23copyright--license)

## What it does

MusicWorkshop lets you compose, edit, and audition multi-track sequences on a beat-based timeline:

1. **Sequence multi-track arrangements** — work across Piano, Synth, and Drum tracks with mute/solo controls, voice switching, and customizable drum channels.
2. **Manage measures and per-measure time signatures** — insert measures before or after a measure, append or delete measures, shift downstream notes automatically on insert, and vary numerator/denominator per measure.
3. **Shape notes and play live** — click to place notes, drag left or right edges to resize, adjust velocity and fade-in/fade-out/curve in the Note Inspector or right-click note menu, play instruments from the on-screen keyboard/pads or computer keys, record notes live at the playhead, stamp chords or progressions, and export `.mid` files.

## Features

### Tracks & synthesis

* **Multi-track mixer:** Add Piano, Synth, and Drum tracks, switch voices per track, toggle **Mute** or **Solo**, and delete tracks (with a confirmation prompt when a track already contains notes).
* **Synthesized audio engine:** Real-time `cpal` output supporting `F32`, `I16`, and `U16` sample formats with harmonic Piano synthesis, saw/sub Synth synthesis, and synthesized Drum voices (Kick, Snare, Hi-Hat, High Tom, Floor Tom, Cymbal), falling back to a silent channel if no audio output device is available.
* **Configurable drum channels:** Default channels for Kick (MIDI 36), Snare (38), Hi-Hat (42), High Tom (50), Floor Tom (43), and Cymbal (49), with right-click editing for pad type, MIDI pitch, keyboard shortcut, and adding/removing channels.

### Measures & dynamic time signatures

* **Measure editing:** Insert a measure before (`+ Left`) or after (`+ Right`) the selected measure, append measures (`+ Add Measure`), or delete measures (`Del Measure`, keeping at least one measure). Inserting shifts notes at or after the insertion beat forward by the inserted measure's beat length.
* **Per-measure time signatures:** Set `numerator` and `denominator` (`1..=32`) for the selected measure (`beats_in_measure = numerator * (4.0 / denominator)`), supporting odd and changing meters across measures.

### Note grid, note shaping & live play

* **Interactive Note Grid:** Displays MIDI pitches `48..=71` (`C3`–`B4`) on melodic tracks or configured drum channels on drum tracks, with horizontal scroll zooming (`0.45×`–`3.5×`), vertical scrolling via scrollbar or `Up`/`Down` arrows, measure-header click/drag playhead scrubbing, and grid subdivision snapping (`1/4`, `1/8`, `1/16`).
* **Resize & fade envelope shaping:** Drag a note's left or right edge to resize (snapping to grid subdivisions when snap is enabled), and edit note **Velocity**, **Fade In**, **Fade Out**, and **Curve** (`0.3`–`2.5` in the inspector; `0.25`–`3.0` clamped in envelope math) via the Note Inspector envelope graph or note context menu.
* **Chords, progressions & MIDI export:** Stamp chords (with root note `C3`–`C5`, chord quality, and inversion `0`–`2`) or 3- and 4-step progressions at the playhead or selected measure, and export a Standard MIDI File (`.mid`, 480 PPQ) with tempo and time-signature meta events.
* **Live play & recording:** Play notes from the shaped piano keyboard (MIDI `60..=72`) or shaped drum pads, trigger notes with mapped computer keys (configurable in the UI), and record held notes live into the selected track while the transport runs.

## Getting started

You need the Rust toolchain installed. With it available:

```bash
cargo run

```

There is no installer; build separately on each target operating system. Platform notes:

* **Windows** — audio output uses the system audio stack via `cpal`.
* **Linux** — building requires ALSA and desktop/graphics development libraries (`libasound2-dev`, X11/Wayland/XKB, and OpenGL headers). ALSA and X11/Wayland runtime libraries must also be available on the target machine.
* **macOS** — audio output uses CoreAudio. Separate builds are produced for `x86_64-apple-darwin` (Intel) and `aarch64-apple-darwin` (Apple Silicon).

### Using the app

#### Transport, measures & time signatures

Use **Play (Space) / Pause (Space)** and **Stop** in the top bar to control playback, drag the **Scrub** slider (or click/drag the measure header bar in the Note Grid) to move the playhead, and adjust **BPM** (`40.0`–`240.0`).

Use **+ Left**, **+ Right**, **+ Add Measure**, or **Del Measure**—or right-click a measure header / grid area—to insert or delete measures. Select a measure index and edit its **Time Sig** numerator and denominator (`1..=32`) to change meter dynamically across measures.

#### Note grid & editing

With **Place (P)** enabled, click an empty grid cell to add a note using the selected **Note Size** (`1/16`, `1/8`, `1/4`, `1/2`, `1/1`), **Vel**, and **Snap (G)** subdivision (`1/4`, `1/8`, or `1/16`). Click an existing note to select and audition it, or drag its left/right edge to resize.

Select a note to adjust its **Vel**, **Len**, **Fade In**, **Fade Out**, and **Curve** in the bottom-right **Note Inspector** (drag the fade handles on the envelope graph or use the sliders/drag value), or right-click a note for velocity, fade controls, and deletion. Press `Delete` or `Backspace` to remove the selected note.

#### Live play, recording & keyboard shortcuts

The bottom-left **Live Player** displays a shaped piano keyboard (`C4`–`C5`, MIDI `60..=72`) for melodic tracks or shaped drum pads for drum tracks. Click or drag pads/keys to play live, and right-click drum pads to edit channel type, pitch, keyboard mapping, or add/remove channels.

Toggle **Record** (or **Rec** in the Live Player) to record live notes into the selected track as you play; note lengths expand while held and finalize on release or transport pause/stop.

* **Built-in transport & grid keys:** `Space` toggles play/pause, `G` toggles grid snap, `P` toggles note placing, `Up`/`Down` scroll the grid vertically, and `Delete`/`Backspace` deletes the selected note.
* **Note triggering keys:** Default melodic mappings bind `A W S E D F T G Y H U J K` to MIDI `60..=72`, and default drum mappings bind `1`–`6` to the six default drum channels (`36`, `38`, `42`, `50`, `43`, `49`). Use the **Shortcut Key** selector or drum channel context menu to reassign keys (`A`–`Z` and `0`–`9`).

#### Chords, progressions & MIDI export

On a melodic (non-drum) track, pick a root note (`C3`–`C5`), **ChordQuality** (`Maj`, `Min`, `Dim`, `7`, `Maj7`, `Min7`, `m7b5`, `Sus4`), and inversion (`0`–`2`), then click **Stamp Chord** to insert chord tones at the current playhead beat. Or choose a **ProgressionPreset** and click **Stamp Progression** to stamp consecutive chords starting at the selected measure.

Click **Export .mid...** to open a native save dialog (`rfd`) and write a Standard MIDI File (`music_workshop_song.mid` by default) with tempo, time-signature changes, and per-track MIDI events (drum tracks use MIDI channel 10 / index `9`).

## Defaults & reference

| Setting / Aspect | Default / Behavior | Notes |
| --- | --- | --- |
| Tempo (BPM) | `120.0` | Adjustable `40.0`–`240.0` in the top bar. |
| Initial measures | 8 measures | Two `4/4`, one `3/4`, followed by five `4/4` measures; each measure's numerator/denominator is `1..=32`. |
| Initial tracks | Piano, Synth, Drum | Piano (`C4`, `E4`, `G4`, `C5`), Synth (`C3` notes), and Drum (Kick, Snare, Hi-Hat pattern). |
| Grid subdivision & snap | `1/16` (`step_divisions = 4`), Snap `ON` | Subdivision options are `1/4`, `1/8`, and `1/16`; `1/4` note size (`1.0` beat) and `0.85` velocity. |
| Default note envelope | `fade_in = 0.05`, `fade_out = 0.15`, `fade_curve = 1.0` | `NoteEvent::new` defaults; `shape_gain` and `envelope_at` clamp `fade_curve` to `0.25..=3.0` (`0.3..=2.5` in inspector drag value). |
| Note grid pitch range | MIDI `48..=71` (`C3`–`B4`) | Melodic grid rows show `48..=71`; Live Player keyboard covers `60..=72` (`C4`–`C5`). |
| MIDI export format | Format `Parallel`, `480` PPQ | Writes tempo and time-signature meta events plus track events; drum tracks use channel 10 (0-indexed `9`). |
| CI workflow | `.github/workflows/cross-platform.yml` | Runs `fmt`, `test`, `clippy`, and release builds across Linux, Windows, and macOS (`x86_64` and `aarch64`); `release` job is `if: false` by default. |

## Project layout

| File / Path | Role |
| --- | --- |
| `Cargo.toml` | Package manifest (`MusicWorkshop`, edition `2021`) and dependencies (`cpal`, `eframe`, `midly`, `rfd`). |
| `src/main.rs` | Application entry point, `cpal` audio engine startup with silent fallback, and `eframe` window setup (`1340×840`). |
| `src/audio.rs` | Real-time `cpal` audio stream (`F32`, `I16`, `U16`), `AudioMsg` channel handling, and Piano/Synth/Drum synthesis. |
| `src/music.rs` | Core music types (`VoiceKind`, `DrumPadKind`, `DrumChannel`, `TimeSignature`, `NoteEvent`, `Track`, `ChordQuality`, `ProgressionPreset`) and pitch/chord helpers. |
| `src/session.rs` | `TransportState` and `SessionState` managing playhead timing, note scheduling, mute/solo audibility, scrubbing, and live recording. |
| `src/midi_export.rs` | Standard MIDI File encoder (`export_standard_midi`) using `midly` at 480 PPQ. |
| `src/ui/mod.rs` | `MusicWorkshopApp` state, keyboard shortcut handling, and top/left/bottom/central `egui` panel layout. |
| `src/ui/grid.rs` | Interactive Note Grid rendering, horizontal zoom, measure headers, scrubbing, note placement, and left/right edge drag resizing. |
| `src/ui/transport.rs` | Transport bar, measure insert/append/delete/time-sig controls, chord/progression stamping, and `.mid` export dialog. |
| `src/ui/tracks.rs` | Left track sidebar (`+ Add Track`, selection, Mute/Solo, voice selector, delete) and non-empty track deletion confirmation modal. |
| `src/ui/inspector.rs` | Bottom Live Player (shaped piano keyboard, shaped drum pads, shortcut & drum channel editors) and Note Inspector (velocity, length, fade envelope graph). |
| `.github/workflows/cross-platform.yml` | GitHub Actions workflow for cross-platform `fmt`, `test`, `clippy`, and release artifact builds. |

## Under the hood

MusicWorkshop is organized around a message-driven audio thread and an immediate-mode `egui` UI loop:

1. **Audio engine (`src/audio.rs`):** `spawn_audio_engine` opens the default `cpal` output device and spawns an audio callback that receives `AudioMsg` (`NoteOn`, `NoteOff`, `AllOff`) over an `mpsc` channel, synthesizes active voices per sample (`dt = 1.0 / sample_rate`), applies per-note fade-in/fade-out curve shaping, and soft-clips the mix with `(mix * 1.4).tanh()`.
2. **Session & scheduling (`src/session.rs`):** `SessionState::advance_transport` advances `playhead_beat` from wall-clock elapsed time and `bpm`, wraps at `total_beats()`, respects `muted` and `solo` flags, dispatches `NoteOn` and `NoteOff` messages as notes cross boundaries, and expands notes currently being recorded.
3. **Music model & MIDI export (`src/music.rs`, `src/midi_export.rs`):** `TimeSignature::beats_in_measure` converts `numerator / denominator` to quarter-note beats; `chord_pitches` builds triads, sevenths, and suspended chords with inversions; `export_standard_midi` encodes delta-timed `midly` events at 480 PPQ and writes the file to disk.
4. **UI & interactions (`src/ui/*.rs`):** `MusicWorkshopApp` renders the top transport/edit bar, left track sidebar, central Note Grid, bottom Live Player + Note Inspector, and track-deletion modal via `eframe`/`egui`.

Dependencies: `eframe`/`egui` (desktop UI) · `cpal` (cross-platform audio output) · `midly` (Standard MIDI File encoding) · `rfd` (native save dialog).

## Building from source

Build a native release binary on your target platform:

```bash
cargo build --release

```

Build separately for Windows, Linux, and macOS. On Linux, install the ALSA and desktop development libraries before building; on Debian-based distributions:

```bash
sudo apt-get update
sudo apt-get install --yes pkg-config libasound2-dev libx11-dev libxkbcommon-dev \
  libwayland-dev libxrandr-dev libxinerama-dev libxcursor-dev libxi-dev \
  libxkbcommon-x11-dev libgl1-mesa-dev

```

The resulting binary is placed in `target/release/` (or `target/<target>/release/` when passing `--target`). `.github/workflows/cross-platform.yml` runs formatting, test, clippy, and build checks across Linux, Windows, and macOS (`x86_64-apple-darwin` and `aarch64-apple-darwin`), with the `release` job set to `if: false` by default.

## Running the tests

```bash
cargo test

```

## Copyright & license

Copyright © 2026 Richard Fioravanti. MusicWorkshop is a working name for the project and is not claimed as a registered trademark.

No open-source license is currently specified; the code is provided as-is. To request a license or contribute, please get in touch.