# Open Loudness Meter

A loudness meter plugin (VST3 and CLAP, plus AU and AAX through clap-wrapper) in Rust, built with nice-plug and egui. It measures to ITU-R BS.1770-4 and EBU R128. `README.md` covers the features, how to build it and the release process. `docs/adr/` records why things are the way they are: read the ADR before changing what it covers. An ADR marked `proposed` isn't built on `main`.

## Commands

```sh
cargo test --lib                         # EBU Tech 3341/3342 cases on synthetic tones
cargo xtask bundle loudness --release    # target/bundled/<name>.vst3 and .clap
cargo run --release --bin loudness-standalone -- --input-device ""
```

Check changes to the editor in a host or the standalone, since the tests only cover the measurement.

## Rules the code depends on

- **Real-time safe `process`:** the meter runs on the audio thread, all the time (ADR 0004). Allocate every buffer in `Meter::new`. `assert_process_allocs` fails debug builds that allocate in `process`, so test with a debug build after touching that path.
- **Standard readings:** the Tech 3341 and 3342 tests in `src/meter.rs` must keep passing (ADR 0003). Don't loosen their tolerances to make a change pass.
- **Saved identities are permanent:** hosts save the parameter `#[id]`s, the `Scale` and `Units` variant `#[id]`s, `CLAP_ID` and `VST3_CLASS_ID` in users' projects. The AU's manufacturer and subtype codes in `au/CMakeLists.txt`, the installer's `AppId` and the macOS package identifiers (ADR 0013) are permanent too. The Linux package names (ADR 0014) are permanent as well, since the package manager upgrades and removes by them. The AAX build hashes the plugin's `VENDOR` and `CLAP_ID` into its Pro Tools IDs (ADR 0011), so those are permanent too. Renaming one breaks every saved session, so add new ones beside the old ones.
- **GPL-3.0-or-later:** the project's licence (ADR 0002). A new dependency needs a GPL-compatible licence.

## Pull requests

- `main` only accepts pull requests, and a ruleset requires the checks `Build windows`, `Build linux` and `Build macos-universal` by name. Renaming the build job in `.github/workflows/build.yml` means updating the ruleset.
- A merged pull request publishes a release only when it has a `release:patch`, `release:minor` or `release:major` label (ADR 0008). Leave the label to the user unless they name one.
- Commit with the GitHub noreply address. The repository is public, so personal email addresses, local paths and credentials stay out of commits.
- Stage files by exact path.
- Show visible changes with screenshots in the pull request description. For changes with nothing visible, say so instead.
- After a release, `/update-website` brings `site/` up to date with it.
