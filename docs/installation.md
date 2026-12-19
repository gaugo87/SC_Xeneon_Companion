# Install and update SC Xeneon Companion

[Home](../README.md) · [Dashboard](dashboard.md) · [Build from source](development.md)

## Set up the XENEON EDGE

SC Xeneon Companion is a standalone Windows dashboard for the **CORSAIR XENEON EDGE**. It runs independently of iCUE.

1. Connect the display and enable touch input in Windows.
2. Open **Settings → System → Display**, choose **Extend these displays** and set the XENEON EDGE to **2560 × 720** as a secondary display.
3. The companion fills the first secondary display at that physical resolution. If there is no match, it opens a smaller window on the primary display.

## First installation

Use Windows x64, WebView2 and Python 3.12 x64 with the Windows `py` launcher and `venv`. The first catalogue build downloads dependencies from PyPI. The game archive stays on your computer.

1. Close Star Citizen. Open the [latest GitHub release](https://github.com/gaugo87/SC_Xeneon_Companion/releases/latest). Under **Assets**, download `SC-Xeneon-Companion-Setup-<version>.exe` and its matching `.sha256` file. The installer is unsigned. [Verify the checksum](#verify-the-installer) before running the installer. You can also [build it yourself](development.md#package-the-app).
2. Launch the installer, then open the companion from the Start menu. Choose the interface language and select the installation to process. Use **Choose another folder…** if automatic detection misses your StarCitizen directory.
3. Select **Build selected catalogues**. Allow about two to three minutes per catalogue, depending on your PC and any dependency downloads. Keep Star Citizen closed while the companion reads the archive and renders vehicles, the pilot and outfits. The progress screen shows the channel, step and elapsed time.
4. In **Telemetry**, enter the passphrase for the selected channel or skip this step and configure it later.
5. To explore the dashboard before launching the game, enable **Demo mode** in **Advanced settings**.

![First run with a detected installation ready for its first catalogue build](images/first-run.png)

> **Keep the game logs until the initial import has finished.** The Journal reads `Game.log` and available `logbackups/Game*.log` files. Clearing them before import can leave gaps in your contract history and the **Owned** blueprint filter. [See the log retention guide](dashboard.md#journal).

### Verify the installer

Open PowerShell in the download folder. Replace `<version>` with the number in the installer filename. Stop if the check fails.

```powershell
$file = 'SC-Xeneon-Companion-Setup-<version>.exe'
$expected = (Get-Content -LiteralPath "$file.sha256" -Raw).Split(' ')[0]
if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected) {
    throw 'Installer checksum mismatch'
}
```

## Connect to Star Citizen

1. Tap the gear, then **Advanced settings**. The settings window takes keyboard focus for text entry. Choose **LIVE** or **PTU**, enter the telemetry passphrase configured in the game and select **Save & test**. With the game closed, the connection waits for the selected channel to start. **Forget** removes its saved passphrase.
2. Start the game with telemetry enabled. The companion checks the running process, installation directory and build. If the build differs from the catalogue, refresh the corresponding channel before using its models.
3. For game controls, enable **Game Telemetry Actions** in Star Citizen. Close the game menus and return focus to the game. Check **Game focus**, then try a reversible action such as toggling the lights. Compare the displayed state with the game. A server acknowledgement only confirms receipt.
4. Leave the seat. The centre shortcut row disappears and the right panel switches to personal actions, gestures and tracking controls. Your active tab and mining filters stay in place.

## Try the dashboard offline

With the game closed, **Demo mode** marks simulated readings, including the wallet, as **SIMULATION**. Tap the gear to show the connection panel. Tap it again to restore the previous tab and selection. Choose the catalogue and use the arrows to compare preview states. Switch between **Ship** and **On foot**.

Preview controls only affect the simulation. Some switches change their displayed state and other buttons show the action name. If a live connection drops, the dashboard clears the readings and disables commands. Close the game to return to the demo.

## Advanced settings

Open the gear and select **Advanced settings**. The top-right menu switches between English, French, German, Spanish and Simplified Chinese. The interface refreshes immediately. Names and mission content keep their own source language.

![Advanced settings with automatic startup, software rendering and touch keyboard controls](images/settings.png)

| Setting | Behaviour |
| --- | --- |
| Start with Windows | Starts the installed application at sign-in for the current Windows user. Disable it before moving the executable. |
| Hide when Star Citizen exits | Shows the panel when LIVE or PTU starts and hides it once when the game closes. A lost telemetry connection does not hide the panel. |
| Open new contracts | Opens a newly accepted LIVE contract when the game logs it. Disabled by default. |
| Demo mode | Allows simulated data only when the game is confirmed closed. Simulated events never enter the Journal. |
| Rendering | Software is the default. Hardware rendering may lag when cockpit multifunction displays are visible. Quit from the tray and relaunch to apply a rendering change. |
| Touch keyboard | Choose AZERTY or QWERTY independently of the interface language for Blueprints, Mining and UEX. The Windows keyboard layout stays unchanged. |

Enable both startup options for hands-free operation. At sign-in, the companion waits in the system tray if the game is closed. It opens with the game and hides on exit. Opening it manually keeps it visible until you hide it or the game next closes. Closing the dashboard window leaves the application running. Right-click the tray icon and choose **Quit** to stop it.

Settings are stored under `%LOCALAPPDATA%\SC Flight Companion\settings`. The original directory and executable names are retained across upgrades. The startup entry is named **SC Xeneon Companion**. Disabling it only removes an entry owned by this installation.

## After a game patch

The companion looks for installations at startup and checks for changes every two minutes. It recognises subdirectories with a valid `Data.p4k` and `build_manifest.id`. LIVE and PTU each have a separate catalogue and telemetry connection. Additional installations, including HOTFIX and EPTU, appear with their build number for reference.

A yellow dot marks a missing or outdated catalogue. Close the game, then go to **Advanced settings → Updates** and select **Create** or **Update** for that channel. This starts extraction immediately. **Refresh** repeats detection. The indicator clears when the catalogue matches the game build.

![Local catalogue status, translation controls and application updates](images/catalogues.png)

The build reads local game files and reconstructs the catalogue and 3D visuals, including ships, ground vehicles and outfits. It uses a temporary directory, validates the result and switches the active generation only after success. An error or a game update during extraction leaves the previous generation in place. Older generations stay on disk. A per-channel lock prevents concurrent builds.

To update the companion itself, choose **Advanced settings → Updates → Install app update…** and select a newer local installer. The filename and version checks cannot establish the file's origin. Updates preserve existing catalogues, credentials and the Journal.

## Translations

The interface language, Star Citizen text and companion mission text have separate settings. You can keep enhanced English text in game and read mission descriptions and objectives in another language on the dashboard.

### Game text and automatic updates

1. Open **Advanced settings → Updates → Translation…** for the selected game build. You can also configure this during initial setup. Choose **Star Citizen** and verify the destination.
2. For LIVE, **Use MrKraken link** fills the field with the [direct global.ini URL](https://raw.githubusercontent.com/MrKraken/StarStrings/master/src/For_Players/Data/Localization/english/global.ini) from [MrKraken's StarStrings project](https://github.com/MrKraken/StarStrings). This step only fills the field. Alternatively, paste a direct HTTP or HTTPS file URL, preferably HTTPS. The filename may vary. HTML pages are rejected.
3. Check that the file suits the installed build. Close Star Citizen, choose whether to enable **Automatically update this build**, then select **Save & install** or **Save & replace**. This writes the selected file to the game directory. The archive and `user.cfg` remain untouched. Format validation cannot guarantee translation compatibility.
4. While the companion is running and the game is closed, automatic updates check the URL roughly once an hour, even in the tray. Download or validation failures leave the existing file intact. Use **Stop auto-updates** to stop checking.
5. If an original existed, **Restore original** restores the first backup and stops automatic updates. Backups and configuration are stored under `%LOCALAPPDATA%\SC Flight Companion\translations`. The source is specific to the installation, channel, build and game language. Select it again after a build change.

![StarStrings direct URL prefilled in Game translation](images/starstrings.png)

### Translate only the companion's briefs and objectives

Build the selected channel's catalogue, then open **Translation… → Briefs & objectives**. Enter a direct INI link and choose **Use URL**, or select **Import INI…** for a local file. Hourly checks are available for URLs. The game can stay open.

The companion stores the translated text in your Windows profile and refreshes the open contract immediately. Current objectives, completed steps and Journal entries use the same source. The original events, game files, titles and names are preserved. Missing or ambiguous matches fall back to the original text. For older local imports, reimport the file once. Automatic sources are reindexed at the next check.

**Use game text** suspends the companion translation. **Use saved translation** restores it. After a game build change, configure the source once the new catalogue is ready. Community translation files are downloaded or imported separately. [SCEFRA](https://github.com/SPEED0U/Scefra) by SPEED0U is available under [CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/).

### Include local game translations in a catalogue

With **Use local translations** enabled, the builder reads `data/Localization/<language>/global.ini` from the selected installation. It follows `g_language` in `user.cfg` and defaults to `english`. Nonempty entries override extracted text. Missing keys retain the original value. Refresh the catalogue after changing local game text.

For command-line builds, run `.\Build.ps1 -Gallery`. The builder compares the manifest, archive size and modification time, schema and extractor fingerprint. Use `-Force` after restoring an archive with identical metadata. See [Local catalogues](catalogues.md) for all build options.
