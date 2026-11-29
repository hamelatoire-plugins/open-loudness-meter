# Builds target\aax\unsigned\<name>.aaxplugin, the Windows x64 AAX plugin. Set AAX_SDK_ROOT to
# the AAX SDK from Avid, and have Visual Studio with the C++ workload installed: clap-wrapper
# only builds AAX with MSVC. Windows only (aax/build.sh builds the macOS one).
#
# The plugin loads <name>.clap from the CLAP folders, so `cargo xtask bundle loudness --release`
# and an installed CLAP are needed to use it, though not to build it.
# The result is unsigned, which only Pro Tools Developer accepts. aax/sign.ps1 signs it with
# PACE's wraptool for the retail Pro Tools.
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\.."

if (-not $env:AAX_SDK_ROOT -or -not (Test-Path "$env:AAX_SDK_ROOT\Interfaces\AAX.h")) {
    throw 'Set AAX_SDK_ROOT to the AAX SDK from Avid (the folder holding Interfaces\AAX.h)'
}

$bundler = Get-Content "$root\bundler.toml" -Raw
if ($bundler -notmatch '(?m)^\s*name\s*=\s*"([^"]+)"') { throw 'No name in bundler.toml' }
$name = $Matches[1]
$cargo = Get-Content "$root\Cargo.toml" -Raw
if ($cargo -notmatch '(?ms)^\[package\].*?^version\s*=\s*"([^"]+)"') { throw 'No version in Cargo.toml' }
$version = $Matches[1]

# The newest Visual Studio with the C++ tools, as a CMake generator such as
# "Visual Studio 17 2022". CMAKE_GENERATOR overrides it.
$generator = $env:CMAKE_GENERATOR
if (-not $generator) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (-not (Test-Path $vswhere)) { throw 'Visual Studio not found. Install it with the C++ workload' }
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
        -property catalog_productLineVersion
    $major = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
        -property installationVersion
    if (-not $vs -or -not $major) { throw 'Visual Studio with the C++ workload not found' }
    $generator = "Visual Studio $($major.Split('.')[0]) $vs"
}

$build = "$root\target\aax\build"
cmake -S "$root\aax" -B $build -G $generator -A x64 `
    "-DAAX_SDK_ROOT=$env:AAX_SDK_ROOT" "-DPLUGIN_NAME=$name" "-DPLUGIN_VERSION=$version"
if ($LASTEXITCODE -ne 0) { throw "cmake configure failed with exit code $LASTEXITCODE" }
cmake --build $build --config Release --target loudness_aax
if ($LASTEXITCODE -ne 0) { throw "cmake build failed with exit code $LASTEXITCODE" }

# clap-wrapper lays the bundle out as <name>.aaxplugin\Contents\x64\<name>.aaxplugin.
$plugin = "$build\Release\$name.aaxplugin"
if (-not (Test-Path "$plugin\Contents\x64\$name.aaxplugin")) { throw "$plugin wasn't built" }
$out = "$root\target\aax\unsigned"
New-Item -ItemType Directory -Force $out | Out-Null
if (Test-Path "$out\$name.aaxplugin") { Remove-Item -Recurse -Force "$out\$name.aaxplugin" }
Copy-Item -Recurse $plugin "$out\$name.aaxplugin"
Write-Host "Built target\aax\unsigned\$name.aaxplugin ($version), unsigned"
