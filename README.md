# SC Xeneon Companion

**A Star Citizen dashboard for the CORSAIR XENEON EDGE or a regular monitor.** This standalone Windows app supports touch and mouse input and runs independently of iCUE.

**Every 3D view is generated locally from your own Star Citizen installation.** The companion renders your equipped outfit on foot and the corresponding ship, ground vehicle or powered suit when you board. The installer contains the rendering tools. Your PC builds the [3D visuals](docs/catalogues.md#how-the-3d-views-are-generated) from the game files.

- **Regular monitor** — [Drag the dashboard by its title](docs/dashboard.md#windowed-mode) to move it to another screen. The companion remembers where you put it.
- **XENEON EDGE** — Set Windows to **Extend these displays**. The companion fills the first secondary display at **2560 × 720**. Use the touchscreen while Star Citizen keeps keyboard and mouse focus. See [display and touch settings](docs/installation.md#set-up-the-xeneon-edge).

[**Download the Windows x64 installer**](https://github.com/gaugo87/SC_Xeneon_Companion/releases/latest) · [Changelog](https://github.com/gaugo87/SC_Xeneon_Companion/releases) · [Installation](docs/installation.md) · [Dashboard guide](docs/dashboard.md) · [Voice assistant](docs/assistant.md) · [Local API](docs/local-api.md) · [Build and test](docs/development.md)

[Controls](#right-hand-controls) · [Ships](#ships-and-armor-deflection) · [Contracts and Journal](#during-quantum-travel) · [Mining](#mining-and-radar-signatures) · [UEX](#uex-market-tools) · [Voice](#voice-control-from-the-red-button)

![Journal, equipped outfit, vital signs and personal controls on the XENEON EDGE](docs/images/on-foot-journal.png)

## Ready when you launch the game

**Setup 1.0.1 and later include Python, Node.js and the catalogue libraries.** You can build the 3D views offline. See [Before you install](docs/installation.md#before-you-install) for Windows checks and official download links.

1. On a Windows x64 PC, install **LIVE** with the [RSI Launcher](https://robertsspaceindustries.com/en/download). Windows 11 includes WebView2. If the runtime is missing, install Microsoft's [WebView2 Evergreen Bootstrapper](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).
2. Download the **Setup** executable from [GitHub Releases](https://github.com/gaugo87/SC_Xeneon_Companion/releases/latest). [Verify the checksum](docs/installation.md#verify-the-installer) and run Setup.
3. Close Star Citizen and build the **LIVE** catalogue. [Enable game telemetry](docs/installation.md#connect-to-star-citizen) or try **Demo mode** while the game is closed.
4. In **Advanced settings**, enable **Start with Windows** and **Hide when Star Citizen exits**.

The companion waits in the system tray at sign-in, opens the dashboard when the game starts and hides it when you quit the game. It stays ready for the next session.

Choose English, French, German, Spanish or Simplified Chinese for the interface. Pick **AZERTY** or **QWERTY** separately for the touch keyboard.

![Application settings with automatic startup, game detection, rendering and touch keyboard options](docs/images/settings.png)

## Controls that follow your activity

**On foot**, the Journal on the left shows recent events, contracts and wallet changes. The centre shows your outfit, health, heart rate, oxygen, hydration and nutrition. The right panel puts gestures, tracking, communications, helmet, flashlight and inventory controls within reach.

**In a vehicle**, the dashboard adapts to your seat, location and active operating mode. The same layouts work across vehicles that support the relevant functions. The game determines which actions are available.

### Right-hand controls

The [right-hand panel](docs/dashboard.md#right-hand-controls) changes with your seat and operating mode. It stays in place when you expand the left panel. Check the role at the top and the control status at the bottom.

| Activity | Controls on the right |
| --- | --- |
| On foot or in EVA | Use personal equipment, perform gestures, recenter head tracking or change the voice channel. |
| Piloting | Adjust flight assists, switch modes, ping, scan and manage ship systems and weapons. Emergency controls sit along the bottom. |
| Crew or gunner | Open the map, hail a target or use the weapon controls available at your seat. |
| Mining | Keep flight assists, scanning and ship systems within reach while the centre row handles the laser, module and consumables. |
| Salvage | Use **Salvage tools** to adjust modules, aim, beam spacing and tractor beam distance. Head selection, fracture and disintegration stay in the centre by default. |

### Approaching a station

When the game reports a station or armistice zone, **ATC**, **Cargo ATC** and **Docking** move into the centre row. You can request hangar access without searching the controls panel. Active mining, salvage and refueling modes take priority over the station layout.

![Station layout with air traffic, cargo and docking requests](docs/images/station-controls.png)

### Mining

Switch to mining mode to bring the laser, module and consumable controls under the vehicle display. Use the left panel to look up deposits while the right panel keeps other available systems in reach.

![Mining mode with contextual laser and module controls](docs/images/mining-controls.png)

### Salvage

Select the left, right or both salvage heads, fracture a target or start disintegration from the centre row. The right panel adds module, axis and tractor beam controls where available.

![Salvage controls in the centre and on the right](docs/images/salvage-controls.png)

### Normal flight

Away from stations and armistice zones, the standard flight layout puts power, engines, weapons, shields, landing gear, doors and light amplification on seven touch targets.

![Normal flight layout away from a station](docs/images/flight-controls.png)

### Ships and armor deflection

Open [Ships](docs/dashboard.md#ships) and choose a model to inspect its hull, shields, handling, cargo capacity and stock guns. The centre panel still shows the vehicle you are flying.

At an armed seat, [Deflection check](docs/dashboard.md#deflection-check) compares your weapons against the selected ship’s intact armor. Here, each Gatling round deals **149.7** physical damage, below the Paladin’s **228** threshold.

![Anvil Paladin in Ships with the Relentless L-21 Gatling result marked Deflected](docs/images/ships-deflection.png)

### Seven shortcuts per mode

Open **Advanced settings → Shortcuts**. Choose Normal, Station, Mining, Salvage or Refueling. Drag an action onto a slot, or tap the action and then the slot. Each mode keeps its own layout.

![Pilot shortcut editor with a separate seven-slot row for each mode](docs/images/shortcuts.png)

## Contracts, Journal and blueprints

### During quantum travel

The centre display shows the ship in motion and the remaining travel time when available. You can keep an eye on the countdown as you move between **Contracts** and **Journal**.

**1. Check the tracked contract.** Read the current objective and mission brief. Tap **Objectives** for the step list or **Full briefing** for the full text.

![Tracked contract, current objective and briefing beside the quantum travel countdown](docs/images/quantum-contract.png)

**2. Check possible rewards.** Tap **Blueprints** at the bottom of the contract to see which plans you could earn. A [green check](docs/dashboard.md#reputation-and-rewards) marks plans you already own. Drop chances appear when available. Tap a plan to inspect its recipe.

![Possible blueprint rewards for the tracked contract with a drop chance beside each plan](docs/images/contract-blueprints.png)

**3. Review completed contracts.** In **Journal**, tap **Completed** to see successful contracts across the selected dates and sessions. Tap a row with a chevron to reopen its details. **Wallet Δ** shows a balance change observed around completion. The payment source is unconfirmed.

![Journal filtered to completed contracts with timestamps and observed wallet changes](docs/images/journal-completed.png)

**4. Check what you received.** Tap **Blueprints** in the Journal to see receipt notifications in time order. Tap a linked entry to open its recipe when the catalogue has a unique match.

![Journal filtered to received blueprints with a timestamp for each receipt](docs/images/journal-blueprints.png)

### Journal filters and HOTFIX sessions

Open [**Journal → Event type**](docs/dashboard.md#journal) and choose **Incidents** to review fines and attacks, or **Party & session** to check invitations, connections and membership changes. These events stay in the Journal without interrupting play.

The LIVE Journal marks **HOTFIX** sessions with a badge. Their blueprint rewards count toward **Owned** in LIVE. The companion checks the original launch details to keep PTU history separate after a folder rename.

### Expanded view and owned blueprints

Expand the left panel to read a full briefing and its objectives. The wider view overlays part of the centre while the right panel stays in place. It stays expanded when you switch tabs. Enable **Open new contracts** to show each newly accepted LIVE contract automatically.

![Expanded contract view with the right controls still accessible](docs/images/expanded-contract.png)

In **Blueprints**, check a recipe, its materials and the missions that can reward it. **Owned** combines default blueprints with rewards matched to receipt notifications in your local Journal. **Mission rewards** shows possible rewards, including plans you may still need.

On supported recipes, tap [**Crafting simulator**](docs/dashboard.md#blueprints) below the ingredients. Adjust each material’s quality to see how it affects the result, such as a weapon’s damage, fire rate and recoil. If you built your catalogue before version 1.2, close Star Citizen and rebuild it once under **Updates** to load the quality data.

**New** appears once the companion can compare two different game builds catalogued on the same channel. Tap it to see which blueprints the update added. To find your latest rewards, open **Journal → Blueprints**.

![Mission rewards for a selected blueprint](docs/images/blueprint-rewards.png)

> **Keep your game logs until the first import finishes.** If the game logs were cleared before the companion read them, your list of owned blueprints and your contract history may be incomplete. [How the Journal works](#what-depends-on-game-logs)

## Mining and radar signatures

Search by radar signature (**RS**) to identify possible ores, or select a mineral to see signatures for individual rocks and clusters. Violet marks the primary ore, light blue a substantial secondary amount and grey a small amount. The multiplier shows the estimated rock count. A dotted underline marks a count inferred from the base signature.

![Radar signatures by ore and rock count](docs/images/mining-signatures.png)

Tap one or more signature rows to see their combined sites. Each site appears once. Narrow the list by system, then scan up close in game to confirm the composition.

![Two selected Gold signature rows and their combined sites](docs/images/mining-sites.png)

Tap **Near me** to see minerals near your current location. If only the system is known, the companion can reuse your **Last known area** in that system. Choose **Primary only** to see the main ore for each signature. The filter stays on when you change areas. Tap it again to see all ores.

![Primary ores near Levski with the Primary only filter enabled](docs/images/mining-near-me.png)

### Automatic rock scans

See the likely ore **directly over Star Citizen** while flying a mining ship. In **Advanced settings → Notifications**, turn on **Automatic rock scan**, [frame the signature number](docs/dashboard.md#set-up-automatic-rock-scans) and enable **Detach alerts**. Drag the sample to position the overlay.

[![Star Citizen cockpit with the companion’s Bexalite ×3 overlay above the 10,800 radar signature, listing Borase and Gold](docs/images/mining-scan-overlay.jpg)](docs/images/mining-scan-overlay.jpg)

Here, the purple **10,800** is the in-game radar signature. The overlay above it suggests **Bexalite ×3** with possible **Borase** and **Gold**. Scan up close to confirm the composition.

The alert stays visible while you aim, even in normal flight. Windows reads the selected area locally while Star Citizen is in front. The companion discards each frame after reading it.

### Notifications

Use **Advanced settings → Notifications** to choose rock scans, refinery completions, wallet changes and important errors. A rock stays on screen while you aim at it. Other alerts wait their turn. Enable **Detach alerts** to see them over the game. [Configure notifications](docs/dashboard.md#notifications)

## UEX market tools

The companion uses the [free public UEX Corp API](https://uexcorp.space/api/documentation/) for community-reported market data. Prices, Routes, Equipment and Refineries share a local cache and a request limit. The examples below reflect reports available when the screenshots were taken.

### Compare refinery yields

Select a mineral in Mining and tap **UEX · Refineries** to compare reported yield bonuses. Check the age of each report. Travel time and refining fees can change which station is worth visiting.

![Reported yield bonuses for Aluminum by refinery and system](docs/images/uex-refineries.png)

### Compare prices

Select a commodity and a system. **Sell** puts the highest paying buyers first. **Buy** puts the cheapest sellers first. A green clock marks reports under 24 hours old, yellow covers 24 hours to under five days, and red marks five days or more. Tap a terminal to see what it buys and sells.

![Commodity prices, system filters and the age of each report](docs/images/uex-prices.png)

### Plan a trade route

Routes suggests a departure point from your last known location. Choose another terminal if needed and set your available cargo space. Leave the destination open to compare all routes. Filter by cargo or budget and compare the estimated gross profit before fuel and fees.

![Trade routes ranked by estimated gross profit](docs/images/uex-routes.png)

### Find equipment

Search by item name and filter by system to compare shops and the age of each price. For ship components, filter by category, class, grade and optionally by the selected vehicle.

![Equipment search and shop comparison](docs/images/uex-equipment.png)

## Voice control from the red button

Tap the red core in the centre strip to control the dashboard by voice. The [optional voice assistant](docs/assistant.md) uses the Realtime API from OpenAI, the company behind ChatGPT. It requires a personal API key. The button appears once the assistant is enabled and a key is saved. In-game actions require a separate opt-in.

Use a **display command** to open a view, search for a commodity or filter the results silently. Ask a **question** to hear a short answer, such as which terminal offers the best price or which route has the highest estimated profit for the available cargo space.

Wait for the white waveform before speaking. These previews use simulated audio.

| Ready | Listening | Connecting or processing | Speaking |
| :---: | :---: | :---: | :---: |
| ![Red core](docs/images/voice-idle.png) | ![Red core with a white waveform](docs/images/voice-listening.png) | ![Amber core](docs/images/voice-processing.png) | ![Turquoise waveform](docs/images/voice-speaking.png) |

Open **Advanced settings → AI** to choose a voice, route the audio to a separate output or set a push-to-talk key. See the [voice guide](docs/assistant.md#speak-or-interrupt) for how to finish or interrupt a request.

![Voice assistant settings in English with touch activation, audio output, voice selection and optional game commands](docs/images/voice-settings.png)

## Local data and game updates

The dashboard combines **local telemetry**, **game logs** and **data extracted from your own game files**. These core features can run offline.

The companion detects installations in your StarCitizen directory, including **LIVE**, **PTU** and **HOTFIX**. LIVE and PTU have separate catalogues and telemetry connections. The dedicated HOTFIX folder supports the Journal and uses the LIVE blueprint catalogue. When the game updates, the companion prompts you to refresh the affected catalogue. Close the game and select **Update** to rebuild the [local data and 3D visuals](docs/catalogues.md) for ships, ground vehicles and outfits.

![Build numbers and update controls for the local catalogues](docs/images/updates-live.png)

### What depends on game logs

The companion reads `Game.log` and available `logbackups/Game*.log` files. Events already indexed remain in the local Journal after log rotation. A catalogue rebuild cannot recover events deleted before import.

| Source | What it provides |
| --- | --- |
| Current log and available backups | Contract acceptance, success, failure and abandonment, reported objectives and blueprint receipts used by **Owned**. |
| Current session log | Detected outfit pieces, recent injuries and treatment, and a location hint from a local inventory request. A cleared log can leave these details incomplete. |
| Live telemetry | Pilot vitals, vehicle state, position and wallet changes observed while connected. |
| Extracted catalogue | Default blueprints, recipes, possible mission rewards, mining sites and 3D models. A recipe alone does not establish ownership. |

See the [Journal guide](docs/dashboard.md#journal) for the effects of changing accounts, reinstalling or resetting progress.

### Choose a separate language for mission briefs and objectives

In **Briefs & objectives**, import a translation file or paste a direct link. You can play in English and read mission briefs and objectives in Spanish, French, German or any other language with a compatible translation file. The game text and the companion’s interface language stay as you set them.

To change the text in Star Citizen itself, open **Game translation**. On LIVE, **Use MrKraken link** fills in the direct URL for [StarStrings](https://github.com/MrKraken/StarStrings). You can enable automatic file checks for the current game build. The [installation guide](docs/installation.md#translations) explains how to set up both translations and restore the original game file.

![Game translation settings with hourly updates and a separate Briefs and objectives tab](docs/images/game-translation.png)

### When the companion goes online

The companion checks GitHub for [stable releases](https://github.com/gaugo87/SC_Xeneon_Companion/releases/latest) at startup and every six hours by default. Choose **Advanced settings → Updates** to turn off automatic checks, check manually or [install an update](docs/installation.md#update-the-companion). Downloads require your approval.

The installer includes the tools for local catalogue builds. UEX requests market data, URL-based translations download the files you select, and the optional voice assistant sends audio and relevant context to OpenAI. Local catalogues, preferences and Journal databases stay in your Windows profile.

## Development

The project uses Rust and Tauri 2 in [src-tauri](src-tauri), TypeScript and CSS in [web](web) and local data readers in [extractor](extractor). Tests use simulated data and run without Star Citizen or an API key. Screenshots include live sessions and example settings from several versions.

[Build instructions](docs/development.md) · [Notices](NOTICE.md)

Independent community project, unaffiliated with Roberts Space Industries and Cloud Imperium Games.
