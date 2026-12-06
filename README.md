# Open Loudness Meter

A loudness meter plugin after ITU-R BS.1770-4 and EBU R128, in VST3 and CLAP formats (plus Audio
Unit on macOS, and AAX for Pro Tools once it can be signed), written in Rust with
[nice-plug](https://codeberg.org/RustAudio/nice-plug) and egui.

<img src="docs/screenshots/plugin.png" alt="The meter reading a signal 3.5 LU above a -14 LUFS target, with its loudness history" width="720">

- Momentary (400 ms), short-term (3 s), short-term max and integrated loudness, gated as
  BS.1770-4 specifies.
- Loudness range (LRA) after EBU Tech 3342, drawn as the span it covers.
- Sample peak and 4x oversampled true peak per channel, with the highest since the reset, and
  the peak-to-loudness ratio (PLR).
- Readings relative to a target (LU) or absolute (LUFS), on the EBU +9 or +18 scale, with
  presets for streaming (-14), Apple Music and podcasts (-16), EBU R128 (-23) and ATSC A/85 (-24).
- A history graph of the momentary and short-term loudness over the last 30 seconds to 5 minutes,
  with the integrated loudness so far. It can be paused.
- An output gain, and auto-gain, which sets it so the integrated loudness meets the target.
- Resets when the host starts playing, or with the Reset button.
- Passes audio through with no added latency.

## How it works

`src/meter.rs` does the measurement. It K-weights each channel with two biquads computed for the
session's sample rate, sums the energy in 100 ms steps, and keeps the last 3 seconds of steps for
the momentary and short-term loudness. The integrated loudness and the loudness range come from
histograms of block loudness in 0.01 LU bins, so memory stays fixed however long the measurement
runs. True peak oversamples 4x with a windowed-sinc interpolator.

`src/lib.rs` holds the parameters, applies the output gain and hands the readings to the editor
through atomics, including a five-minute history ring for the graph. `src/editor.rs` draws the
meters and the graph. The meter measures all the time, not only while its window is open,
because integrated loudness has to see the whole programme. Every buffer is allocated before
playback starts, so the audio thread never allocates.

Decisions behind the design, and the alternatives that were turned down, are recorded in
[`docs/adr/`](docs/adr). Check there before changing how something works. An ADR marked
`proposed` isn't built on `main` yet.

## Building

```sh
cargo xtask bundle loudness --release
```

This writes `"target/bundled/Open Loudness Meter.vst3"` and `"target/bundled/Open Loudness Meter.clap"`. On Windows, copy them
to `C:\Program Files\Common Files\VST3` and `C:\Program Files\Common Files\CLAP`, or use the
installer below.

Every push to `main` and every pull request is built for Windows, Linux and macOS
(universal: Apple Silicon and Intel) by `.github/workflows/build.yml`. The bundles are
attached to each run as artifacts. A pull request that only changes the website or documentation (`site/`, `docs/`, `.claude/`,
`.github/workflows/pages.yml` or any `.md` file, such as this README or `AGENTS.md`) skips the
build steps, so its required checks pass at once.

The macOS build also has `Open Loudness Meter.component`, an Audio Unit for Logic, GarageBand and other hosts
that only load Audio Units. It's the CLAP wrapped with
[clap-wrapper](https://github.com/free-audio/clap-wrapper), with the CLAP inside it, so it works
on its own. To build it on a Mac, run `./au/build.sh` after
`cargo xtask bundle-universal loudness --release`. CI checks it with Apple's `auval`.

The macOS builds aren't signed, so macOS blocks them at first. After copying them to
`~/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/CLAP` and
`~/Library/Audio/Plug-Ins/Components`, clear the quarantine flag:

```sh
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/"Open Loudness Meter.vst3" \n  ~/Library/Audio/Plug-Ins/CLAP/"Open Loudness Meter.clap" \n  ~/Library/Audio/Plug-Ins/Components/"Open Loudness Meter.component"
```

There's also a standalone app:

```sh
cargo run --release --bin loudness-standalone -- --input-device ""
```

An empty `--input-device` lists the available inputs. Pass one of the names to measure it.

### AAX for Pro Tools

Pro Tools only loads AAX plugins, so there's an AAX build too: the CLAP wrapped with
clap-wrapper, like the Audio Unit. Releases don't include it yet. Building it needs Avid's AAX
SDK, and the retail Pro Tools only loads an AAX plugin after PACE's `wraptool` has signed it. The
signed plugin will ship in the release zips once the project has both. An unsigned build only
loads in Pro Tools Developer. See [ADR 0011](docs/adr/0011-aax-through-clap-wrapper.md).

Install `Open Loudness Meter.aaxplugin` to:

- Windows: `C:\Program Files\Common Files\Avid\Audio\Plug-Ins`. The Windows AAX loads
  `Open Loudness Meter.clap` from `C:\Program Files\Common Files\CLAP`, so install the CLAP too. The
  installer does both when it has the AAX.
- macOS: `/Library/Application Support/Avid/Audio/Plug-Ins`. The CLAP is inside the plugin.

To build it, download the AAX SDK from [Avid's developer site](https://developer.avid.com) and set
`AAX_SDK_ROOT` to its folder (the one holding `Interfaces/AAX.h`). Bundle the plugin, then run the
build script. It writes `target/aax/unsigned/Open Loudness Meter.aaxplugin`. On Windows, you need Visual Studio
with the C++ workload, because clap-wrapper only builds AAX with MSVC:

```powershell
cargo xtask bundle loudness --release
./aax/build.ps1
```

```sh
cargo xtask bundle-universal loudness --release   # macOS
./aax/build.sh
```

To sign it, `./aax/sign.ps1` or `./aax/sign.sh` runs `wraptool` with the PACE account, the
plugin's WCGUID and a code-signing certificate. Each script's header lists the environment
variables it reads. The signed plugin goes to `target/bundled/`.

CI builds the AAX only when the repository has the secret `AAX_SDK_URL`, a private download of
the SDK zip. It signs the AAX and adds it to the release only when the signing secrets are set
too. Without the signing secrets, the run has an unsigned AAX artifact, which isn't released.
Without `AAX_SDK_URL`, the AAX steps are skipped.

### Installing on Windows with the wizard

Download `open-loudness-meter-<version>-windows-setup.exe` from the
[latest release](https://github.com/hamelatoire-plugins/open-loudness-meter/releases/latest) and run it. It asks for administrator rights, then has a
checkbox for each format: VST3 goes to `C:\Program Files\Common Files\VST3` and CLAP to
`C:\Program Files\Common Files\CLAP`. An installer built with a signed AAX also has an AAX
checkbox. Run it again to update. A host with the plugin loaded
locks its file, so close your DAW first or let the wizard close it. To remove the plugins, uninstall
Open Loudness Meter from Settings > Apps > Installed apps.

The installer isn't signed, so SmartScreen may warn about it. Choose "More info", then "Run anyway".

To build the installer yourself, install [Inno Setup](https://jrsoftware.org/isinfo.php) 6
(`choco install innosetup` or `winget install JRSoftware.InnoSetup`), bundle the plugin, then run
`installer/windows/build.ps1`:

```powershell
cargo xtask bundle loudness --release
./installer/windows/build.ps1
```

It writes the installer to `target/installer/`.

### Installing on macOS with the installer

Download `open-loudness-meter-<version>-macos.pkg` from the
[latest release](https://github.com/hamelatoire-plugins/open-loudness-meter/releases/latest) and open it.
Choose **Customize** to untick formats. The plugin (universal: Apple Silicon and Intel) goes to
`/Library/Audio/Plug-Ins/VST3`, `.../CLAP` and `.../Components` (the Audio Unit),
so the installer asks for an administrator password. Open a newer one to update.

The package isn't signed or notarized yet, so macOS refuses to open it at first:

- **macOS 15 Sequoia and later:** click **Done**, open **System Settings → Privacy & Security**,
  scroll down to the message about the package and click **Open Anyway**, then confirm with your
  password.
- **macOS 14 and earlier:** Control-click (or right-click) the package in Finder, choose
  **Open**, then **Open** again in the dialog.

Plugins installed by the package aren't quarantined, so they load without the `xattr` step the
zip needs. If you copied the plugin to `~/Library/Audio/Plug-Ins` before, delete that copy so
your host doesn't list it twice. macOS has no uninstaller for packages: to remove the plugin,
delete its bundles from the folders above, then forget its receipts:

```sh
pkgutil --pkgs | grep com.hamelatoire.open-loudness-meter
sudo pkgutil --forget com.hamelatoire.open-loudness-meter.vst3   # and .clap, .au
```

To build the package yourself on a Mac, bundle the plugin and the Audio Unit as above, then run
`./installer/macos/build.sh`. It writes the package to `target/installer/`. See
[ADR 0013](docs/adr/0013-macos-installer-with-pkgbuild.md). The script takes the bundle name from
`bundler.toml` and the version from `Cargo.toml`.

### Installing on Linux with a package

Each release has a package for each distribution family, from the
[latest release](https://github.com/hamelatoire-plugins/open-loudness-meter/releases/latest):

- Debian and Ubuntu: `open-loudness-meter-<version>-linux-amd64.deb`, with `sudo apt install ./<file>`
- Fedora: `open-loudness-meter-<version>-linux-x86_64.rpm`, with `sudo dnf install ./<file>`
- Arch: `open-loudness-meter-<version>-linux-x86_64.pkg.tar.zst`, with `sudo pacman -U ./<file>`

The plugins go to `/usr/lib/vst3/Open Loudness Meter.vst3` and `/usr/lib/clap/Open Loudness Meter.clap`,
where hosts look by default. Installing needs root. Remove the plugin with the same package
manager: `sudo apt remove open-loudness-meter`, `sudo dnf remove open-loudness-meter` or
`sudo pacman -R open-loudness-meter`.

Without root, copy the bundles into `~/.vst3` and `~/.clap` from the zip instead. Then your host
may list the plugin twice if the package is installed too.

To build the packages yourself, bundle the plugin, then run `./installer/linux/build.sh`. It
builds whichever of `dpkg-deb`, `rpmbuild` and `makepkg` is installed, and writes to
`target/installer/`. Run `makepkg` as a normal user. See
[ADR 0014](docs/adr/0014-linux-packages.md).

## Tests

```sh
cargo test --lib
```

The tests run the reference cases from EBU Tech 3341 and 3342 on synthetic tones (a -23 dBFS
1 kHz tone reads -23 LUFS, the relative and absolute gates drop quiet parts, two levels 10 dB
apart give a range of 10 LU) at 44.1, 48 and 96 kHz, and check the true peak of a tone sampled
between its crests.

## Releases

To publish a [release](https://github.com/hamelatoire-plugins/open-loudness-meter/releases), add a label to
the pull request before merging it:

| Label           | Example         |
| --------------- | --------------- |
| `release:patch` | 0.1.4 → 0.1.5   |
| `release:minor` | 0.1.4 → 0.2.0   |
| `release:major` | 0.1.4 → 1.0.0   |

A merge without one of these labels publishes nothing. The release has the VST3 and CLAP
bundles for Windows, Linux and macOS attached, the Audio Unit in the macOS zip, and the Windows and macOS installers and the Linux packages (.deb, .rpm and Arch) (plus the
signed AAX in the Windows and macOS zips, once CI can sign it). To publish a specific version, push a tag such as
`v0.2.0`. See [ADR 0008](docs/adr/0008-release-every-merge.md).

After a release, run `/update-website` in Claude Code. The skill in
`.claude/skills/update-website/` compares the site in `site/` with what the release contains, then
opens a pull request for whatever is out of date.

## Licence

GPL-3.0-or-later; see `COPYING`.
