# Signs target\aax\unsigned\<name>.aaxplugin with PACE's wraptool, so the retail Pro Tools loads
# it, and writes the signed plugin to target\bundled\. Run aax\build.ps1 first. Windows only.
#
# Needs wraptool (PACE's Eden tools, on PATH or at $env:WRAPTOOL) and, in the environment:
#   PACE_ACCOUNT, PACE_PASSWORD  the PACE developer account that holds the signing licence
#   PACE_WCGUID                  the wrap configuration GUID PACE issued for this plugin
#   AAX_KEYFILE, AAX_KEYPASSWORD a code-signing certificate (.p12 or .pfx) and its password
# WRAPTOOL_EXTRA_ARGS adds arguments, for whatever PACE's current instructions need.
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\.."

foreach ($var in 'PACE_ACCOUNT', 'PACE_PASSWORD', 'PACE_WCGUID', 'AAX_KEYFILE', 'AAX_KEYPASSWORD') {
    if (-not [Environment]::GetEnvironmentVariable($var)) { throw "Set $var to sign the AAX plugin" }
}
$wraptool = if ($env:WRAPTOOL) { $env:WRAPTOOL } else { 'wraptool' }

$bundler = Get-Content "$root\bundler.toml" -Raw
if ($bundler -notmatch '(?m)^\s*name\s*=\s*"([^"]+)"') { throw 'No name in bundler.toml' }
$name = $Matches[1]
$in = "$root\target\aax\unsigned\$name.aaxplugin"
$out = "$root\target\bundled\$name.aaxplugin"
if (-not (Test-Path $in)) { throw "$in is missing. Run: ./aax/build.ps1" }

# On Windows, wraptool signs the DLL inside the bundle, so copy the bundle and sign that file.
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force "$root\target\bundled" | Out-Null
Copy-Item -Recurse $in $out
$dll = "$out\Contents\x64\$name.aaxplugin"

$extra = if ($env:WRAPTOOL_EXTRA_ARGS) { $env:WRAPTOOL_EXTRA_ARGS -split '\s+' } else { @() }
& $wraptool sign --verbose `
    --account $env:PACE_ACCOUNT --password $env:PACE_PASSWORD `
    --wcguid $env:PACE_WCGUID `
    --keyfile $env:AAX_KEYFILE --keypassword $env:AAX_KEYPASSWORD `
    @extra `
    --in $dll --out $dll
if ($LASTEXITCODE -ne 0) {
    Remove-Item -Recurse -Force $out
    throw "wraptool sign failed with exit code $LASTEXITCODE"
}
& $wraptool verify --verbose --in $dll
if ($LASTEXITCODE -ne 0) { throw "wraptool verify failed with exit code $LASTEXITCODE" }
Write-Host "Signed target\bundled\$name.aaxplugin"
