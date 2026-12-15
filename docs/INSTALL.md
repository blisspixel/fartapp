# Install F.A.R.T. Lab

[One-line commands](../README.md#install) · [Shell installer](../scripts/install.sh) · [PowerShell installer](../scripts/install.ps1) · [Release files](https://github.com/blisspixel/fartapp/releases/tag/v0.9.0-rc.10)

The one-line commands execute code from the tagged source on GitHub. Read the script first or choose manual verification below.
The scripts check both ZIPs against SHA256SUMS from the same release. This detects damaged downloads. It relies on GitHub and the release account for authenticity.

## Where it goes

- **Linux** needs glibc, curl, unzip and sha256sum or shasum. Run `~/.local/bin/fart-lab`.
- **macOS** uses the system curl, unzip and shasum. Open the link in `~/Applications`. The app has an ad hoc signature and lacks notarization. Gatekeeper may block it.
- **Both Unix systems** store the version under `~/.local/share/fart-lab/v0.9.0-rc.10`. Existing links and files are preserved. After an upgrade, existing shortcuts may still select an earlier version. Run `~/.local/share/fart-lab/v0.9.0-rc.10/cli/fart version` to check the new copy. If the shell cannot find `fart`, use `~/.local/bin/fart tui --live` or the full path printed by the installer.
- **Windows** uses 64-bit PowerShell. Open `%LOCALAPPDATA%\FartLab\v0.9.0-rc.10\desktop\Lab.exe`. Keep Lab.pck beside it. The installer adds the sibling cli folder to the current PowerShell session only. The binaries lack an Authenticode signature.

Use a graphical session with OpenGL compatibility support for the desktop. If platform policy blocks a build, use a trusted local [source build](NATIVE_ENCLOSURE.md#reproduce-the-screenshots).
No installer requires administrator rights. To uninstall, remove only links pointing into the version directory, then remove that directory. Reinstalling into an existing version directory stops without replacing it.

## Manual installation

Pick the suffix for your machine. The desktop and CLI are independently usable.

| System | Desktop ZIP suffix | CLI ZIP suffix |
| --- | --- | --- |
| Linux x86-64 | linux-x86_64 | x86_64-unknown-linux-gnu |
| Linux ARM64 | linux-arm64 | aarch64-unknown-linux-gnu |
| Apple Silicon | macos-universal | aarch64-apple-darwin |
| Intel Mac | macos-universal | x86_64-apple-darwin |
| Windows x86-64 | windows-x86_64 | x86_64-pc-windows-msvc |

[Authenticate the release](RELEASE_AND_COMPATIBILITY.md#verifying-the-rc10-bundles) before extracting each ZIP into a separate folder.
Include the desktop ZIP in the attestation check. Only CLI archives have a companion JSON for offline verification.
Launch the desktop executable or run `fart tui --live` from the CLI folder using `./fart` on Unix or `.\fart.exe` on Windows.
