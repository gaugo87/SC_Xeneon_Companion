# Build and test on Windows

[Home](../README.md) · [Local catalogues](catalogues.md)

## Prerequisites

These tools are for source builds. Players using [the Windows installer](installation.md#before-you-install) can skip this section.

Use Windows x64, PowerShell, Git, Python 3.12 x64, WebView2, Node.js with npm and stable Rust with Cargo. For MSVC, install Visual Studio C++ Build Tools and the Windows SDK. The GNU target requires a full MinGW-w64 installation including GCC and windres.

Run the commands below from the repository root. The desktop app uses Tauri 2 and TypeScript 5.9.3. Cargo resolves the versions in `src-tauri/Cargo.lock`, including the Star Citizen SDK revision listed in [NOTICE.md](../NOTICE.md). The first build requires internet access.

## Test without Star Citizen

Create a virtual environment separate from the installed companion. The interface scenarios require Microsoft Edge and Playwright. They work with synthetic inputs and do not require an API key, telemetry passphrase or game catalogue.

```powershell
py -3.12 -m venv .venv
$python = (Resolve-Path .\.venv\Scripts\python.exe).Path
& $python -m pip install -r requirements-dev.txt
.\Test.ps1 -Python $python
```

The script runs the Python unit tests, Rust tests, dashboard build and headless Edge scenarios. It leaves the installed executable in place. Run `.\Test.ps1 -Python $python -PythonOnly` for a quick check. To rerun a single view after compilation, use `& $python -B tests/blueprint_panel.py`.

The default development directory is `%LOCALAPPDATA%\SC Flight Companion\dev`. SDK files and build tools stay outside the repository. For manual builds, put the native `protoc.exe` on PATH, set `PROTOC` to its full path or let `Desktop.ps1` prepare it using the runtime created by `Build.ps1`. The build generates the telemetry descriptor from the same SDK checkout used by the gRPC client.

## Build and launch

Close the companion from the system tray before replacing the installed executable. Close Star Citizen before extracting a catalogue.

```powershell
.\Build.ps1 -Channel LIVE
.\Desktop.ps1 -Release
.\Start.ps1
```

- `Build.ps1` updates the catalogues and generates the reference character. `pilot.py` extracts the reference model from the game archive. `outfits.py` prepares outfit meshes for each channel.
- `Desktop.ps1` copies the sources into a staging area under AppData. Use `-Test` for offline Rust tests, `-CatalogTests` to check existing local catalogues, `-Release` for an optimised build and `-Run` to launch after compilation. A failed build or test leaves the installed version available.
- `Start.ps1` starts the installed binary in `%LOCALAPPDATA%\SC Flight Companion\app`.

To compile without deploying, use `.\Desktop.ps1 -Release -BuildOnly`. See [Local catalogues](catalogues.md) for extraction options.

For a local test build, use `.\Desktop.ps1 -Release -Destination .\outputs\preview` and keep the resulting files together. The Windows x64 GNU build requires `WebView2Loader.dll` beside the executable, even when the dashboard starts hidden. The script copies the matching loader from the locked dependency. The MSVC build links it statically. If a local GNU build reports a missing loader, rerun the deployment step with the companion closed.

## Optional tests with local data

These tests read already extracted catalogues. Run them on a development PC with the corresponding game data. GitHub Actions skips these tests.

```powershell
.\Build.ps1 -Channel LIVE -Verify
.\Desktop.ps1 -CatalogTests -BuildOnly
$previous = $env:SC_TEST_CATALOGS
try {
    $env:SC_TEST_CATALOGS = '1'
    & $python -B -m unittest discover -s tests -v
} finally {
    $env:SC_TEST_CATALOGS = $previous
}
```

The optional `tests/telemetry_stub.py` scenario uses gRPC on a temporary local port. It needs a prior build and a Cargo environment configured for the SDK. It leaves the Star Citizen port free.

## Package the app

Run `.\Package.ps1` with the build prerequisites and the x64 .NET Framework compiler installed. The script builds the optimised binary, includes the extraction tools and notices, and verifies unpacking in a temporary directory. The default destination is `%LOCALAPPDATA%\SC Flight Companion\packages`. Use `-Output` to select another directory outside the repository. Run the installer with `/verify` to check its payload without installing it.

Packaging uses Python 3.12 on the build machine to prepare a separate embedded CPython 3.14 runtime for players. Use `-Python` to select the build interpreter. The [runtime lock](../installer/runtime-lock.json) pins download URLs and SHA-256 digests for Python, the platform wheels, reader source and Node.js licence. `-RuntimeCache` can point at a directory with previously downloaded files. The same hashes are checked on every build.

The [offline check](../installer/Test-Runtime.ps1) runs with a temporary profile, an empty game folder and a PATH limited to Windows directories. It verifies the embedded interpreter, required libraries, Node.js and catalogue discovery. The installed app uses these tools from its own directory. Keep installers and release archives outside the Git source tree.

## GitHub Releases

The [Windows workflow](../.github/workflows/checks.yml) runs tests and builds the x64 installer in parallel on pull requests and on every push to `main`. A newer push to the same branch cancels a build still in progress. The **windows-x64** artifact contains the verified installer, its SHA-256 checksum and the release notes for seven days.

To publish a new version, update the package version in `src-tauri/Cargo.toml`, the matching application entry in `src-tauri/Cargo.lock` and the version in `src-tauri/tauri.conf.json`. Use the same `major.minor.patch` value in all three files.

Add `docs/releases/<version>.md` with one to three short bullets in English about changes players will notice. See [the 1.2.0 notes](releases/1.2.0.md) for an example. The workflow checks for at least one bullet and adds installation instructions and guide links automatically. Push the changes to `main` and let the workflow create the tag.

After both Windows jobs pass, a separate job on `main` verifies the checksum and creates a [GitHub release](https://github.com/gaugo87/SC_Xeneon_Companion/releases) with the tag `v<version>` on the tested commit. Only that job can write to the repository. Pull requests cannot publish releases. The workflow leaves existing releases intact and stops if it finds an unpublished tag or draft for that version.

Use **Actions → Windows build and release → Run workflow** on `main` to retry a build. The installer is unsigned.
