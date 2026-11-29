---
status: proposed (the build is ready, but it waits on the AAX SDK and PACE signing)
---

# The AAX plugin is the CLAP wrapped by clap-wrapper

Pro Tools only loads AAX plugins, and nice-plug doesn't build them. As with the Audio Unit
(ADR 0010), `aax/CMakeLists.txt` wraps the CLAP with
[clap-wrapper](https://github.com/free-audio/clap-wrapper) v0.18.0's `target_add_aax_wrapper`.
`aax/build.sh` builds a universal `.aaxplugin` on macOS and `aax/build.ps1` builds an x64 one on
Windows. clap-wrapper only builds AAX on macOS and with MSVC on x64 Windows.

Two outside pieces are needed, and neither can live in the repository:

- **The AAX SDK** comes from Avid's developer site, which needs an Avid developer account. Avid
  offers it under GPLv3 as well as its proprietary licence. GPLv3 fits our GPL-3.0-or-later,
  but check the licence files in the downloaded SDK before relying on it. The SDK isn't
  committed: its licence terms come with the download, and it is large. CI downloads it from
  the secret `AAX_SDK_URL`. Without `AAX_SDK_ROOT`, clap-wrapper would fetch an AAX SDK from a
  third-party GitHub mirror (`audiosdk/aax`). `aax/CMakeLists.txt` refuses to configure without
  it, so only Avid's copy is used.
- **Signing.** The retail Pro Tools only loads AAX plugins signed with PACE's `wraptool`.
  Signing needs a PACE developer account, an iLok with PACE's signing licence, a wrap
  configuration GUID (WCGUID) issued by PACE for this plugin, and a code-signing certificate
  (Developer ID Application on macOS). `aax/sign.sh` and `aax/sign.ps1` run it. Unsigned builds
  only load in Pro Tools Developer.

CI runs the AAX steps only when the secrets exist, so the required checks pass without them. With
the SDK alone, it builds an unsigned AAX and uploads it as its own artifact, which the release
skips. With the signing secrets as well, it signs the AAX into `target/bundled/`, so the AAX goes
in the release zips and the Windows installer.

## How the wrapper finds the CLAP

- **macOS:** the CLAP is embedded in `Contents/PlugIns/`, as in the Audio Unit, so the AAX works
  on its own.
- **Windows:** clap-wrapper can't embed it. The AAX DLL searches the CLAP folders
  (`%COMMONPROGRAMFILES%\CLAP`, `%LOCALAPPDATA%\Programs\Common\CLAP` and `CLAP_PATH`) for a
  `.clap` named like itself, so `Open Loudness Meter.aaxplugin` loads `Open Loudness Meter.clap`. The installer installs the
  CLAP whenever the AAX is chosen.

## Identity

clap-wrapper derives every AAX ID by hashing CLAP strings. The manufacturer ID comes from the
CLAP vendor (`hamelatoire`), the product ID from `CLAP_ID` (`com.hamelatoire.loudness`), and each
channel layout's plugin ID from `CLAP_ID` plus the layout's name. Pro Tools saves these IDs in
sessions. Avid asks for manufacturer IDs to be registered. If PACE or Avid assigns one, it can be
set through clap-wrapper's `clap.plugin-factory-info-as-aax` factory extension. That would have
to happen before the first signed release, because the ID can't change afterwards.

The category comes from the CLAP features. `AudioEffect` and `Analyzer` map to Effect and Noise
Reduction.

## Considered Options

- **Avid's AAX SDK directly, in Rust or C++:** a second plugin implementation to maintain, when
  the wrapper reuses the CLAP that's already tested.
- **The AAX SDK mirror that clap-wrapper downloads:** turned down, because we can't verify where
  it came from or what licence terms it carries.

## Consequences

- Never change the CLAP vendor or `CLAP_ID`: they're now the AAX's saved identity too.
- A clap-wrapper upgrade can change how the AAX behaves, so check it in Pro Tools when bumping the
  pinned tag. The same applies to an AAX SDK upgrade.
- On Windows, the AAX breaks if the CLAP is removed or is a different version.
