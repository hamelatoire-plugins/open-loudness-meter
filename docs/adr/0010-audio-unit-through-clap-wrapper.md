---
status: accepted (built)
---

# The Audio Unit is the CLAP wrapped by clap-wrapper

Logic and GarageBand only load Audio Units, and nice-plug doesn't build them. On macOS, CI wraps the CLAP as an AUv2 `.component` with [clap-wrapper](https://github.com/free-audio/clap-wrapper), pinned to v0.18.0, and embeds the CLAP inside it so the AU needs nothing else installed. `au/CMakeLists.txt` holds the AU's identity: an effect (`aufx`) with manufacturer code `Hmlt` and subtype `Ldns`. CI runs Apple's `auval` on every macOS build.

## Considered Options

- **Writing the AU in Rust:** no maintained Rust AU framework exists, and the AU API is Objective-C and C++.
- **A wrapper that loads the installed CLAP at runtime:** a smaller download, but the AU breaks whenever the CLAP is missing or a different version.
- **VST2 through the same wrapper:** turned down. Steinberg no longer licenses the VST2 SDK, its licence conflicts with the GPL, and every host that loaded VST2 now loads VST3.

## Consequences

- The AU is macOS only, like every Audio Unit.
- Never change the manufacturer or subtype code: hosts save them in projects to find the plugin again.
- A clap-wrapper upgrade can change how the AU behaves, so bump the pinned tag deliberately and check `auval` and Logic.
