# MusicWorkshop

**MusicWorkshop** is a native desktop MIDI sequencer written in Rust. It lets you
compose and audition multi-track arrangements across Piano, Synth, and Drum
tracks, configure per-measure time signatures, insert or delete measures with
automatic note shifting, resize notes and shape fade envelopes, stamp chords and
progressions, play and record live at the playhead, and export Standard MIDI
Files (`.mid`).

It is written in Rust with no web runtime, and builds to a single native binary
(`MusicWorkshop` / `MusicWorkshop.exe` from `Cargo.toml`).

|              |                                             |
| ------------ | ------------------------------------------- |
| **Author**   | Richard Fioravanti                          |
| **Version**  | 0.1.0                                       |
| **Language** | Rust (edition 2024)                         |
| **Platforms**| Windows · Linux · macOS                    |

<!-- TODO: drop a screenshot here, e.g.  ![MusicWorkshop](docs/screenshot.png) -->

## Contents

- [What it does](#what-it-does)
- [Features](#features)
- [Getting started](#getting-started)
- [Using the app](#using-the-app)
  - [Transport, measures & time signatures](#transport-measures--time-signatures)
  - [Note grid & editing](#note-grid--editing)
  - [Live play, recording & keyboard shortcuts](#live-play-recording--keyboard-shortcuts)
  - [Chords, progressions & MIDI export](#chords-progressions--midi-export)
- [Defaults & reference](#defaults--reference)
- [Project layout](#project-layout)
- [Under the hood](#under-the-hood)
- [Building from source](#building-from-source)
- [Running the tests](#running-the-tests)
- [Copyright & license](#copyright--license)

## What it does

Sequence a beat-based arrangement, and MusicWorkshop handles the timeline,
voices, and export together:

1. **Multi-track sequencing** — edit Piano, Synth, and Drum tracks with mute,
   solo, voice switching, and per-track drum channel setups.
2. **Per-measure time signatures & measure edits** — insert measures before or
   after, append or delete measures, shift downstream notes automatically on
   insert, and vary numerator/denominator per measure.
3. **Live play, recording & MIDI export** — place and edge-resize notes on the
   grid, tune velocity and fade curves, audition chords and progressions, play or
   record live from UI controls or computer keys, and export `.mid` files.

Around that core it provides chord and progression stamping, left/right note edge
dragging, and customizable computer-key bindings for melodic pitches and drum
channels.

## Features

**Tracks & synthesis**

- Add Piano, Synth, and Drum tracks, switch voices per track, toggle **Mute** or
  **Solo**, and remove tracks (with a confirmation prompt when a track already has
  placed notes).
- Real-time `cpal` audio synthesis (`F32`, `I16`, and `U16` sample formats) with
  harmonic Piano synthesis, saw/sub Synth synthesis, and synthesized Drum voices
  (Kick, Snare, Hi-Hat, High Tom, Floor Tom, Cymbal), falling back cleanly to a
  silent channel when no audio output device is present.
- Default drum channels for Kick (MIDI `36`), Snare (`38`), Hi-Hat (`42`), High
  Tom (`50`), Floor Tom (`43`), and Cymbal (`49`), with right-click editing for
  channel type, MIDI pitch, keyboard shortcut, and adding or removing channels.

**Measures & time signatures**

- Insert a measure before (`+ Left`) or after (`+ Right`) the selected measure,
  append measures (`+ Add Measure`), or delete measures (`Del Measure`, keeping at
  least one measure).
- Inserting a measure shifts notes starting at or after the insertion beat
  forward by the inserted measure's beat length.
- Edit `numerator` and `denominator` (`1..=32`) for the selected measure,
  supporting odd and changing meters across measures (`beats_in_measure =
  numerator * (4.0 / denominator)`).

**Note grid & shaping**

- Interactive Note Grid showing MIDI pitches `48..=71` (`C3`–`B4`) on melodic
  tracks or configured drum channels on drum tracks, with horizontal scroll
  zooming (`0.45×`–`3.5×`), vertical scrolling via scrollbar or `Up`/`Down`
  keys, and click/drag playhead scrubbing along the measure header.
- Grid subdivision snapping (`1/4`, `1/8`, `1/16`), toggleable **Snap (G)** and
  **Place (P)** modes, selectable **Note Size** (`1/16` to `1/1`), and left/right
  note-edge drag resizing.
- Per-note **Vel**, **Len**, **Fade In**, **Fade Out**, and **Curve** controls
  with an interactive envelope graph in the Note Inspector and a right-click note
  context menu.

**Chords, progressions & export**

- Stamp single chords (root `C3`–`C5`, quality, and inversion `0`–`2`) at the
  playhead or stamp multi-step progressions starting at the selected measure on
  melodic tracks.
- Export Standard MIDI Files (`.mid`, `480` PPQ) via a native save dialog (`rfd`),
  including tempo and time-signature meta events and per-track MIDI events (drum
  tracks on MIDI channel 10 / index `9`).

## Getting started

You need the [Rust toolchain](https://rustup.rs/). With it installed:

```sh
cargo run
```

There is no installer; build separately on each target operating system. Platform
notes:

- **Windows** — audio output uses the system audio stack via `cpal`.
- **Linux** — building requires ALSA and desktop/graphics development libraries,
  e.g. `libasound2-dev` along with X11/Wayland/XKB and OpenGL development
  packages on Debian-based distributions. ALSA and X11/Wayland runtime
  libraries must also be available on the target machine.
- **macOS** — audio output uses CoreAudio. Intel (`x86_64-apple-darwin`) and
  Apple Silicon (`aarch64-apple-darwin`) builds are produced separately.

## Using the app

### Transport, measures & time signatures

Use **Play (Space) / Pause (Space)** and **Stop** in the top bar to control
playback, drag the **Scrub** slider (or click/drag the measure header bar in the
Note Grid) to move the playhead, and adjust **BPM** (`40.0`–`240.0`).

Use **+ Left**, **+ Right**, **+ Add Measure**, or **Del Measure** in the top bar—or
right-click a measure header or grid area—to insert or delete measures. Select a
measure index and edit its **Time Sig** numerator and denominator (`1..=32`) to
change meter across measures.

### Note grid & editing

With **Place (P)** active, click an empty cell in the Note Grid to place a note
using the current **Note Size** (`1/16`, `1/8`, `1/4`, `1/2`, `1/1`), **Vel**, and
**Snap (G)** subdivision (`1/4`, `1/8`, or `1/16`). Click an existing note to
select and audition it, or drag its left or right edge to resize.

Select a note to adjust its **Vel**, **Len**, **Fade In**, **Fade Out**, and
**Curve** in the bottom-right **Note Inspector** (drag the fade handles on the
envelope graph or use the sliders and drag value), or right-click a note for
velocity, fade controls, and deletion. Press `Delete` or `Backspace` to delete the
selected note.

### Live play, recording & keyboard shortcuts

The bottom-left **Live Player** renders a shaped piano keyboard (`C4`–`C5`, MIDI
`60..=72`) for melodic tracks or shaped drum pads for drum tracks. Click or drag
keys or pads to play live, and right-click drum pads to edit channel type, MIDI
pitch, keyboard mapping, or add and remove channels.

Toggle **Record** (or **Rec** in the Live Player) to record live notes into the
selected track while playing; held notes expand as the playhead advances and
finalize on release or transport pause/stop.

- **Built-in transport & grid keys:** `Space` toggles play/pause, `G` toggles grid
  snap, `P` toggles note placing, `Up`/`Down` scroll the grid vertically, and
  `Delete`/`Backspace` deletes the selected note.
- **Note triggering keys:** Default melodic keys map `A W S E D F T G Y H U J K`
  to MIDI `60..=72`, and default drum keys map `1`–`6` to the six default drum
  channels (`36`, `38`, `42`, `50`, `43`, `49`). Use the **Shortcut Key** menu or
  drum pad context menu to reassign keys (`A`–`Z` and `0`–`9`).

### Chords, progressions & MIDI export

On a melodic track, choose a root pitch (`C3`–`C5`), **ChordQuality** (`Maj`,
`Min`, `Dim`, `7`, `Maj7`, `Min7`, `m7b5`, `Sus4`), and inversion (`0`–`2`), then
click **Stamp Chord** to place chord notes at the playhead beat. Or choose a
**ProgressionPreset** and click **Stamp Progression** to place consecutive
chords starting at the selected measure.

Click **Export .mid...** to open a native file-save dialog (`rfd`) and write a
Standard MIDI File (`music_workshop_song.mid` by default) containing tempo and
time-signature meta events and per-track MIDI note events.

## Defaults & reference

| Setting                        | Default                     | Notes                                                    |
| ------------------------------ | --------------------------- | -------------------------------------------------------- |
| Tempo                          | 120.0 BPM                   | Adjustable from 40.0 to 240.0 BPM.                       |
| Initial measures               | 8 measures                  | Two `4/4`, one `3/4`, then five `4/4`; each `1..=32` num/den. |
| Initial tracks                 | Piano, Synth, Drum          | Piano (`C4`, `E4`, `G4`, `C5`), Synth (`C3`), Drum pattern. |
| Grid subdivision               | 1/16 (`step_divisions = 4`) | Options are `1/4`, `1/8`, and `1/16`; Snap defaults to `ON`. |
| Note size & velocity           | `1/4` beat, `0.85` velocity | Note sizes: `1/16`, `1/8`, `1/4`, `1/2`, `1/1`.           |
| Default note envelope          | In `0.05`, Out `0.15`, Curve `1.0` | Curve clamped to `0.25..=3.0` in envelope math (`0.3..=2.5` in inspector). |
| Note grid pitch range          | C3–B4 (MIDI `48..=71`)      | Melodic grid rows; Live Player keyboard is C4–C5 (`60..=72`). |
| MIDI export format             | Parallel SMF, `480` PPQ     | Writes tempo, time signatures, and tracks (drums on ch 10 / `9`). |
| CI release job                 | Disabled (`if: false`)      | `.github/workflows/cross-platform.yml` runs fmt, test, clippy, and builds. |

## Project layout

| File                                      | Role                                                                      |
| ----------------------------------------- | ------------------------------------------------------------------------- |
| `Cargo.toml`                              | Package manifest (`MusicWorkshop`, edition `2024`) and dependencies.      |
| `src/main.rs`                             | Application entry point, `cpal` startup with silent fallback, window setup. |
| `src/audio.rs`                            | Real-time `cpal` stream (`F32`, `I16`, `U16`), `AudioMsg`, and synthesis.  |
| `src/music.rs`                            | Music model types (`VoiceKind`, `DrumPadKind`, `NoteEvent`, `Track`, chords, progressions) and helpers. |
| `src/session.rs`                          | `TransportState` and `SessionState` — timing, scheduling, mute/solo, scrubbing, recording. |
| `src/midi_export.rs`                      | Standard MIDI File encoder (`export_standard_midi`) using `midly`.       |
| `src/ui/mod.rs`                           | `MusicWorkshopApp` state, keyboard handling, and top/left/bottom/central `egui` panels. |
| `src/ui/grid.rs`                          | Note Grid rendering, zoom, measure headers, scrubbing, note placement, edge resize. |
| `src/ui/transport.rs`                     | Transport bar, measure insert/append/delete/time-sig, chord/progression stamping, `.mid` export. |
| `src/ui/tracks.rs`                        | Track sidebar (`+ Add Track`, selection, Mute/Solo, voice selector) and delete modal. |
| `src/ui/inspector.rs`                     | Bottom Live Player (shaped keyboard/pads, shortcuts, drum channels) and Note Inspector envelope graph. |
| `.github/workflows/cross-platform.yml`    | Cross-platform GitHub Actions workflow for formatting, tests, clippy, and builds. |

## Under the hood

Sequencing, audio synthesis, and UI rendering run across clear boundaries:

1. **Audio engine** (`src/audio.rs`) opens the default `cpal` output device,
   receives `AudioMsg` (`NoteOn`, `NoteOff`, `AllOff`) over an `mpsc` channel,
   synthesizes active voices per sample with fade envelope shaping, and
   soft-clips the mix with `(mix * 1.4).tanh()`.
2. **Session & transport** (`src/session.rs`) advances `playhead_beat` from
   elapsed wall-clock time and `bpm`, wraps across `total_beats()`, applies
   mute/solo audibility, emits scheduled `NoteOn`/`NoteOff` events, and expands
   notes currently being recorded.
3. **Music model & MIDI export** (`src/music.rs`, `src/midi_export.rs`) computes
   measure beat lengths and chord inversions, and encodes tempo, time-signature,
   and track note events into a `midly` Standard MIDI File at `480` PPQ.
4. **UI & interactions** (`src/ui/*.rs`) drives the `eframe`/`egui` top bar,
   track sidebar, Note Grid, Live Player, Note Inspector, and track deletion
   dialog.

**Dependencies:** `eframe`/`egui` (UI) · `cpal` (audio output) · `midly` (MIDI export) · `rfd` (native save dialog).

## Building from source

Build a native release binary on the target platform:

```sh
cargo build --release
```

Build separately for Windows, Linux, and macOS. On Linux, install the ALSA and
desktop/graphics development libraries before building; on Debian-based
distributions:

```sh
sudo apt-get install pkg-config libasound2-dev libx11-dev libxkbcommon-dev \
  libwayland-dev libxrandr-dev libxinerama-dev libxcursor-dev libxi-dev \
  libxkbcommon-x11-dev libgl1-mesa-dev
```

The resulting binary is in `target/release/`. GitHub Actions runs formatting,
test, clippy, and release build checks across Linux, Windows, and macOS
(`x86_64-apple-darwin` and `aarch64-apple-darwin`), with the release job set to
`if: false` by default.

## Running the tests

```sh
cargo test
```

## Copyright & license

Copyright © 2026 Richard Fioravanti. *MusicWorkshop* is a working name for the
project and is not claimed as a registered trademark.

No open-source license is currently specified; the code is provided as-is. To
request a license or contribute, please get in touch.