# Install and update SC Xeneon Companion

[Home](../README.md) · [Dashboard](dashboard.md) · [Build from source](development.md)

## Before you install

**Use Setup 1.0.1 or later for a self-contained installation.** Python, Node.js and the catalogue libraries are private to the companion. Setup places them under the app folder and leaves Windows PATH and any existing Python or Node.js installations alone. You can build the first catalogue offline once you have downloaded Setup and installed Star Citizen.

| Requirement | What to check | What to do if missing |
| --- | --- | --- |
| Windows x64 | In [Settings → System → About](https://support.microsoft.com/en-us/windows/experience/find-information-about-your-windows-device), look for a 64-bit operating system and an x64-based processor under **System type**. | Use an x64 Windows PC. The installer targets this architecture. |
| Microsoft Edge WebView2 Runtime | This displays the dashboard. [Windows 11 includes it](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution). If the dashboard opens, you have it. | If Windows reports a missing runtime, open [Microsoft's WebView2 download page](https://developer.microsoft.com/en-us/microsoft-edge/webview2/), choose **Evergreen Bootstrapper**, run it and reopen the companion. For offline installation, download **Evergreen Standalone Installer → x64** on a connected PC first. |
| Star Citizen | For local catalogues and live play, install the game on the same PC. The LIVE installation needs a complete game archive and build manifest. | Get the [RSI Launcher](https://robertsspaceindustries.com/en/download), sign in and install **LIVE**. Let the launcher complete its downloads and close the game before building the catalogue. |

Windows 11 also provides [the .NET Framework used by Setup](https://learn.microsoft.com/en-us/dotnet/framework/install/on-windows-11) and Windows PowerShell for the catalogue tools. A normal installation needs neither a developer toolchain nor an iCUE plug-in.

- **Live dashboard:** enable [Game Telemetry](#connect-to-star-citizen) in the game. Reading local telemetry requires no separate SDK, plug-in or online account for the companion.
- **Voice:** optional. To enable it later, see [voice setup](assistant.md#set-up-voice) for microphone permissions, audio output and the OpenAI API key.
- **Online features:** UEX needs a connection for fresh market data. Downloading translations and using the optional voice assistant also require a connection.

> **Upgrading from 1.0.0 or a preview?** Use the [newest installer](https://github.com/gaugo87/SC_Xeneon_Companion/releases/latest) to get the included runtime. Version 1.0.0 relied on a separate Python 3.12 installation. If an earlier preview is running, right-click the companion icon in the system tray and select **Quit**. Closing the window only hides it.

## Use a regular monitor

You can use the dashboard with a mouse on a single screen or a second monitor. For two monitors, choose **Extend these displays** in Windows. After installation, [drag the top bar](dashboard.md#windowed-mode) to position the dashboard. It remembers your choice.

## Set up the XENEON EDGE

SC Xeneon Companion is a standalone Windows dashboard for the **CORSAIR XENEON EDGE**. It runs independently of iCUE.

Connect the EDGE using USB-C with DisplayPort Alt Mode, or use HDMI for video plus USB for power and touch data. See the [CORSAIR quickstart guide](https://www.corsair.com/us/en/explorer/gamer/monitors/corsair-xeneon-edge/).

In Windows 11, open **Settings → System → Display** and select the XENEON EDGE. Keep your gaming monitor as the main display.

| Setting | Recommended value |
| --- | --- |
| Multiple displays | **Extend these displays** |
| Display resolution | **2560 × 720** |
| Display orientation | **Landscape** for a horizontal mount |
| Scale | **100%** as a starting point |
| Advanced display → Choose a refresh rate | **60 Hz** |

The companion fills the first secondary display at that physical resolution. To use another screen, right-click the companion icon in the Windows system tray and select [**Windowed mode**](dashboard.md#windowed-mode).

### Touch settings for Star Citizen

- **If a swipe switches apps or desktops**, open **Settings → Bluetooth & devices → Touch** and turn off **Three- and four-finger touch gestures**. This changes [Windows touchscreen shortcuts](https://support.microsoft.com/en-us/windows/hardware/input-devices/touch-gestures-for-windows) across apps. Multi-touch input stays available.
- **If a tap lands on the wrong monitor**, repeat the [CORSAIR touchscreen setup](https://www.corsair.com/us/en/explorer/gamer/monitors/how-to-setup-the-xeneon-edge/). Press **Enter** until the touchscreen identification prompt appears on the EDGE, then tap it with one finger.
- **If tapping the dashboard takes focus away from the game**, try **Borderless Windowed** in Star Citizen. Use the [dashboard touch test](dashboard.md#navigation) to check that you can still move the camera without clicking back into the game.

## First installation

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

1. Launch the game and go to **Options → Comms, FOIP, VR & Head Tracking**. Set **Game Telemetry** to **Yes**. Copy the **Game Telemetry Passphrase** privately. The companion connects on this PC. Leave network access disabled. See the [RSI telemetry guide](https://developers.robertsspaceindustries.com/sc/sdk/5.0.0/telemetry/).
2. In the companion, tap the gear, open **Advanced settings**, choose the matching channel and paste the passphrase under **Game telemetry**. Select **Save & test**. The companion checks the running game and catalogue build. **Forget** clears the saved passphrase for that channel.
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
| Notifications | Select rock scans, refinery completion notices, wallet changes and important errors. Adjust the scan area and overlay position under [Notifications](dashboard.md#notifications). |

Enable both startup options for hands-free operation. At sign-in, the companion waits in the system tray if the game is closed. It opens with the game and hides on exit. Opening it manually keeps it visible until you hide it or the game next closes. Closing the dashboard window leaves the application running. Right-click the tray icon and choose **Quit** to stop it.

The companion loads WebView2 when you open the dashboard or settings. Once both windows close, it releases WebView2. Game detection and update checks keep running in the tray. Reopening the dashboard starts a fresh view.

Settings are stored under `%LOCALAPPDATA%\SC Flight Companion\settings`. The original directory and executable names are retained across upgrades. The startup entry is named **SC Xeneon Companion**. Disabling it only removes an entry owned by this installation.

## After a game patch

The companion looks for installations at startup and checks for changes every two minutes. It recognises subdirectories with a valid `Data.p4k` and `build_manifest.id`. LIVE and PTU each have a separate catalogue and telemetry connection. Additional installations, including HOTFIX and EPTU, appear with their build number for reference.

If you rename a game folder to switch branches, keep its logs and backups. The [Journal](dashboard.md#journal) checks the original launch details when importing them. Open **LIVE** to find sessions marked **HOTFIX** and their blueprint rewards. Keep the LIVE catalogue up to date to open those recipes. PTU history stays separate.

**HOTFIX / Journal only** is expected when you launch from the dedicated HOTFIX folder. The companion reads the logs and keeps your LIVE telemetry passphrase private. Live telemetry and game controls require a LIVE or PTU installation.

A yellow dot marks a missing or outdated catalogue or an available app update. Close the game, then go to **Advanced settings → Updates** and select **Create** or **Update** for that channel. This starts extraction immediately. **Refresh** repeats detection. Each catalogue indicator clears when the catalogue matches the game build.

![Local catalogue status, translation controls and application updates](images/catalogues.png)

The build reads local game files and reconstructs the catalogue and 3D visuals, including ships, ground vehicles and outfits. It uses a temporary directory, validates the result and switches the active generation only after success. An error or a game update during extraction leaves the previous generation in place. Older generations stay on disk. A per-channel lock prevents concurrent builds.

## Update the companion

With **Auto-check GitHub** enabled, the companion checks the project's public GitHub release information at startup and every six hours. It sends no game data and needs no GitHub account. If a newer stable installer is available, a Windows notification and a yellow dot on the settings button point to **Advanced settings → Updates**. **Later** keeps the indicator without downloading the installer. Windows can suppress notifications during a game.

1. Click the notification or open **Advanced settings → Updates**. Use **Check now** for a manual check, including when automatic checks are off.
2. Close Star Citizen and choose **Download & install**. The companion checks that the release is still current, downloads the Windows installer and verifies its size, SHA-256 digest and product version.
3. Confirm in Setup. It waits for the companion to exit and retries automatically if Windows still has the application folder open. The companion restarts with its existing preferences, credentials, catalogues and Journal.

If Windows keeps the folder busy, close any windows using the application folder and select **Retry**. You can also select **Cancel** and reopen the previous version from the Start menu.

The digest checks that the download matches the asset on GitHub. The installer is unsigned. If the check fails, retry from **Updates**. For a manual update, download the [latest installer](https://github.com/gaugo87/SC_Xeneon_Companion/releases/latest), [verify its checksum](#verify-the-installer) and choose **Local file…**. If your version only offers **Install app update…**, use that option once to upgrade to a build with GitHub checks.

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
