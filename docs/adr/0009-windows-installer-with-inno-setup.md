---
status: accepted (built)
---

# A Windows installer built with Inno Setup

So that Windows users don't have to copy bundles into Common Files by hand, CI builds an installer
wizard. It has a checkbox for VST3 and one for CLAP, installs them to
`%COMMONPROGRAMFILES%\VST3` and `%COMMONPROGRAMFILES%\CLAP`, and registers an uninstaller in
Windows' Apps list.

We use Inno Setup rather than WiX. The installer only copies two bundles, which is a short
script in Inno Setup, while WiX needs an MSI database with a component and GUID per file. An
MSI would help with Group Policy or Intune rollouts, which a meter plugin doesn't need. Inno
Setup's `iscc` installs on the CI runner with `choco install innosetup`.

`installer/windows/build.ps1` reads the bundle name from `bundler.toml` and the version from
`Cargo.toml`, so renaming the bundle or bumping the version needs no change to the installer.

## Consequences

- The installer needs administrator rights, because Common Files is only writable by
  administrators.
- The `AppId` in `installer/windows/loudness.iss` must never change. Windows uses it to find the
  installed copy to upgrade or uninstall.
- If the bundle is renamed, installing over an
  older version leaves the old bundle in place next to the new one, and a host may find the
  plugin twice. Uninstalling removes both, because Inno Setup appends each install to the same
  uninstall log. Add the old names to `[InstallDelete]` when renaming.
- The installer isn't signed, so SmartScreen warns before running it.
