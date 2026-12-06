---
status: accepted (built); the framework is superseded by ADR 0012
---

# Rust and nih-plug for the plugin

The loudness meter ships as VST3 and CLAP plugins for Windows, macOS and Linux. We chose Rust with [nih-plug](https://github.com/robbert-vdh/nih-plug) and an egui editor because its owner wanted Rust, and nih-plug builds both formats and a standalone app from one crate with a small API. A meter is a small plugin with no audio processing beyond a gain, so nih-plug's gaps barely matter here.

## Considered Options

- **JUCE (C++):** the industry standard, with AU and AAX and the fewest host surprises, but C++ and a heavy framework for a small plugin.
- **iPlug2 or DPF (C++):** lighter than JUCE, but still C++.
- **GPUI** (the UI framework of the owner's other app): built for apps that own their window, while a plugin's editor has to live in a window the host owns.

## Consequences

- No AU or AAX from nih-plug itself. Both come from wrapping the CLAP with clap-wrapper ([ADR 0010](0010-audio-unit-through-clap-wrapper.md), [ADR 0011](0011-aax-through-clap-wrapper.md)).
- nih-plug isn't on crates.io and its development has slowed, so it's pinned to a git commit in `Cargo.toml`.
- The licence follows from nih-plug's VST3 bindings ([ADR 0002](0002-gpl-licence.md)).
