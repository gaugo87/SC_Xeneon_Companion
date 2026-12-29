# Using the dashboard

[Home](../README.md) · [Installation](installation.md) · [Voice assistant](assistant.md) · [Local API](local-api.md)

Use the dashboard with a mouse on a regular monitor or by touch on the XENEON EDGE. Close it to hide it in the Windows system tray. Select its icon to restore the panel or right-click and choose **Quit** to exit. The app checks installed builds every two minutes, even while hidden. Windows can show one notification for each newly detected build per channel and session.

## Windowed mode

**On a regular monitor**, the dashboard opens in a window automatically. Hold the left mouse button on **SC XENEON COMPANION** in the top bar, drag the window to the monitor you want and release. If Star Citizen locks the pointer, open the game menu first.

The window fits the available space and remembers its position across restarts. If the saved monitor is unavailable, the window opens on the primary display.

**With a XENEON EDGE**, the dashboard fills the first secondary display at 2560 × 720 physical pixels by default. To move it, right-click the companion icon in the Windows system tray and select **Windowed mode**. Uncheck it to fill the EDGE again. If no secondary display matches that resolution, **Windowed mode** stays checked and greyed out.

## Navigation

The left panel opens on **Journal**, followed by **Contracts**, **Blueprints**, **Mining**, **UEX** and **Ships**. Swipe the tab strip if it overflows. Tap the expand icon to overlay the wider view on the centre instruments. The width stays the same when you switch tabs. Tap the icon again or tap to the right of the expanded panel to collapse it. That first touch is consumed. Navigation links use icons, an underline and chevrons. Filters have a border.

To check touch input without sending a game command, keep the game in the foreground with menus closed. Open **Contracts**, tap **Objectives** and go back. The game cursor should stay hidden and the camera should respond without another click. Open a game menu to check the cursor returns. The companion uses a transparent cursor when the foreground game confines the mouse outside the panel. The separate advanced settings window takes focus for keyboard entry.

If swipes switch apps or taps land on another display, check the [Windows touch settings for Star Citizen](installation.md#touch-settings-for-star-citizen).

## Journal

The background reader opens `Game.log` and available `logbackups/Game*.log` files read-only. Initial indexing can take several minutes. Lines still being written are checked again on the next pass. Search by date, session and event type to review contract activity, objective changes and blueprint receipts.

The Journal checks **LIVE**, **HOTFIX** and **PTU** folders in the same game library, including backups moved when renaming a folder. The original launch environment, executable path and build branch determine which history a log belongs to. Copies of the same event count once. A log with conflicting environment tags stays out of the import.

**LIVE** includes public HOTFIX sessions, marked **HOTFIX** on event rows and in the session picker. **PTU** has its own history and owned blueprints. When the game runs from the dedicated HOTFIX folder, the companion shows HOTFIX and reads the Journal using the LIVE blueprint catalogue. Telemetry and game controls require a supported LIVE or PTU installation.

| Source | What can be recovered |
| --- | --- |
| Game log and backups | Contract acceptances, completions, failures, abandonments, mission markers, objectives, received blueprints, refinery completion notices, fines, attacks against your character, and party and session events. |
| Current game log | Detected outfit attachments, recent injuries and healing, respawns and the last usable location hint from an inventory request. |
| Live telemetry | Current player and vehicle state, observed location changes and wallet deltas while connected. |
| Local catalogue | Definitions, recipes, possible mission rewards and default blueprints. |

Choose **Refining completed** under **Event type** to see the local time and station for each completion notice. A grouped notice also shows the number of orders. The game notification does not identify individual lots. The **Completed** shortcut still lists successful contracts only.

Use **Incidents** to review fines and attacks against your character. Fines show the amount and currency reported by the game. A fine alone does not confirm a wallet deduction. Grievous bodily harm and homicide appear separately, with the attacker's name when available.

Use **Party & session** for membership changes, connections, invitations, group launches, failed joins, friends and incoming calls. A disconnect and leaving the party are separate events. **Channels** shows when other members join or leave a channel. These entries and incidents stay in the Journal. The companion checks available log backups once for older entries after the update.

Tap a contract row marked with a chevron to open its details. Tap a linked blueprint receipt to open the matching recipe. If the name has no unique match, check the search results in **Blueprints**.

![Journal showing the Blueprints filter and linked receipt entries](images/journal-blueprints.png)

### What happens if logs are cleared?

**Before indexing**, deleting the logs can permanently remove the companion's only evidence of a past event. A blueprint may still appear in the full catalogue but be absent from **Owned**. Rebuilding the catalogue cannot recreate an unobserved reward.

**After indexing**, imported events survive game log rotation and catalogue rebuilds. The companion stores them in `%LOCALAPPDATA%\SC Flight Companion\journal\LIVE.sqlite` or `PTU.sqlite` and associated SQLite files. An installation with neither the old database nor the source logs cannot reconstruct that history. Current-session indicators can remain incomplete until the game reports fresh events.

**Shared installations and resets** can produce a mismatch with the account currently in play. History belongs to the channel and Windows profile. It can cover several game accounts. A missing session, changed log format or different notification language can also affect the import.

### Wallet changes

The Journal records observed wallet changes and location changes from real telemetry. It does not store the absolute balance or raw frames. Simulation produces no Journal entries. **Completed** can show **Wallet Δ** when a single balance increase occurs within two seconds of a single contract ending. This is a timing correlation. The payment source remains unconfirmed. A dash means the association is unknown or ambiguous.

![Completed contracts and observed wallet changes in the Journal](images/journal-completed.png)

## Contracts

**Tracked** follows the contract pinned in mobiGlas. The official stream supplies the title, issuer, current objective, count of visible objectives and any reported deadline. Contract details are cached for the same revision and hidden when the live signal disappears.

- **Open new contracts** in **Advanced settings → Application** opens newly accepted LIVE contracts. It is off by default. Importing past events at startup leaves your view unchanged. The selection tracked in the game stays intact.
- **Accepted** lists contracts with no recorded end in the current log. With the game closed, it uses the latest session that recorded acceptances. Repeated notices for the same instance are grouped. An absent ending does not prove a contract is still active.
- **History** opens earlier records. Choosing another contract shows **Viewing**, the last recorded objective and the relevant brief. Tap **Tracked** to return to the live selection.
- **Objectives** lists steps in observed order. The companion can retain a completed title when one objective was active and exactly one step completed. Unknown titles and future steps stay unknown. The total can grow and a contract can continue after every visible objective is done.
- **Full briefing** uses the [companion translation](installation.md#translations) when available, falling back to catalogue text. The summary and full view recognise section headings between `//` or `///`. Scroll the summary to read more while keeping the objective visible.

![Tracked contract beside the ship and remaining travel time during a quantum jump](images/quantum-contract.png)

### How the brief is filled in

Mission markers connect a logged contract instance to its definition in the active channel and build. Only unique matches supply details. A similar title alone is insufficient. Known values in the summary and briefing are highlighted in amber.

For bounties, the mission template helps extract the target and risk from the received title. Fixed, unique parameters can provide system and risk. The destination comes from the contract's own objectives. Your current position is never substituted for it. In ambush missions the current and past objectives can identify the target or rendezvous point. Ambiguous targets retain a generic label. Unknown approval codes are hidden.

Cargo limits and bonus amounts can appear when a definition gives one fixed value. Some objective recognition depends on English catalogue wording. Remaining bracketed details need verification in game. A displayed deadline applies to the whole contract.

### Reputation and rewards

**Base rep** appears when the catalogue provides a positive gain and an unambiguous faction. Tap it for estimated successes per rank from zero, assuming constant gains. The minimum contract rank is a requirement rather than a reading of personal reputation.

Tap **Blueprints** on a contract to open **Possible blueprints**. A green check marks each plan listed under [**Owned**](#blueprints), including default plans. If you earn a plan while the list is open, the check appears as soon as the Journal recognises the receipt. Tap a linked plan to inspect its recipe, then return to **Contracts** to see the list again.

![Foxwell contract with green checks beside the Bulldog, Badger and Galdereen blueprints](images/contract-owned-blueprints.png)

An unchecked plan may still be yours if [older receipts are missing](#what-happens-if-logs-are-cleared). The companion shows [drop chances](images/contract-blueprints.png) when the catalogue provides a single complete reward pool, a draw chance and relative weights. In demo mode the contract progress is simulated. The brief, reputation and rewards come from the selected catalogue.

## Blueprints

Search the active catalogue by part of a plan name, the resulting item or its internal code. Spaces and hyphens are optional. Tap a suggestion or **Show matches** for the full list. Tap the name at the top of a recipe to change plans.

| Filter | Contents |
| --- | --- |
| All | Every matching catalogue recipe, including those with no known source. |
| Mission rewards | Plans identified as possible rewards for successful contracts. |
| Owned | Default blueprints plus receipts matched to a single catalogue entry. LIVE includes HOTFIX receipts, even when a different session is selected in the Journal. |
| New | Blueprints added since the previous game build catalogued on the same channel, whether you own them or not. |

**New** appears when two different builds are available on the same channel. A LIVE catalogue and a PTU catalogue cannot be compared. Rebuilding the same game version or changing language keeps the original baseline. The button stays visible even when the update adds zero blueprints. If you skip an update, the count includes all additions since your last catalogued build. Open **Journal → Blueprints** to see your latest receipts.

![Example of the New filter showing eight simulated additions and the game version](images/blueprints-new.png)

*The eight additions shown here are sample data.*

A check mark indicates recognised ownership in lists and details. The filter remains in effect during a search. Duplicate receipts count once. If a catalogue label names the wrong armour part, the companion can recover its name when the three other pieces of the same variant and tier agree. **Unmatched** lists notifications without a unique catalogue match and excludes them from the count. Ownership is a local estimate subject to [log retention](#what-happens-if-logs-are-cleared), shared installations and resets.

Recipes show crafting time, materials, quantities, minimum quality and how many alternatives to select. **Incomplete recipe** indicates missing or inconsistent cost data. An internal code may stand in for a missing name.

Tap **Crafting simulator** below the ingredients on a supported recipe. Move a slider for each material or tap its quality to use the keypad. **Next** saves the value and opens the next material. **Apply** returns to the results. **Reset to Q 500** respects any higher minimum. Values are entered manually and apply to one material slot at a time.

The simulator estimates changes from the quality ranges in the selected build. It multiplies factors for the same property and sums additive bonuses. A dash means no range covers the selected quality. Absolute weapon values use the primary fire mode and nominal damage per projectile where available, before range loss or target protection. Other values show the multiplier or change. Results do not reflect your inventory or initiate crafting.

Rebuild an older catalogue to include the quality index. Recipes with no supported effects or unresolved ingredient choices keep the regular recipe view.

**Mission rewards** counts distinct issuer and title pairs in `mission_blueprints`, grouping variants. Tap it for available titles, issuers, minimum ranks and pool sizes. Tap again to return to the recipe. A possible reward does not guarantee a current mission or a drop. **No linked mission** means no usable link was found in the selected build. Reputation is highlighted in amber and blueprint tags in cyan. Original asterisks are preserved.

Tap a material marked with a chevron to open a matching **Mining** search. This resets the mining method and area filters. Refining may still be required. Return to Blueprints to reopen the recipe. Changing channel or build clears the selection.

## Mining

Mining searches work offline. In game the companion checks the channel and build before reading the catalogue. Refresh the relevant catalogue if they differ. The gear provides connection settings, catalogue selection in demo mode and reconnection.

1. Tap **Ore name or RS** to enter a partial mineral name or numeric radar signature. Select a suggestion or **Show matches**. Filter by ship, ground or hand mining. Scroll with a finger, scrollbar or mouse wheel.
2. Select a mineral to see signatures and possible sites. Tap the mineral name to switch. Tap anywhere on a signature row to select all its rock counts. Select more rows to combine their sites. Each site appears once. Tap a selected row again to remove it. Clearing the last selection shows all sites in the current area or system. **Find site** searches within these results.
3. Choose an area to see the associated minerals. **All areas** removes the geographic filter.
4. **Near me** uses the most precise recognised location in the player hierarchy. The companion saves the last unambiguous mining area locally for each game channel. If telemetry only identifies the system, **Near me** reuses the saved area within that system and marks it **Last known area**. Otherwise it offers an area picker. The selected area stays fixed until you change it or tap **Near me** again. Manual selections never overwrite the location reported by the game.
5. **Near me** lists primary minerals first (violet), then substantial secondary amounts (light blue), then small amounts (grey). Each mineral is ranked by its best matching local signature, with names in alphabetical order within each group. The colour reflects the expected share per rock and stays the same across group sizes. **Primary only** keeps signatures where the mineral is the main constituent.

A logged inventory location can provide a hint. A quantum destination followed by cooldown can also suggest a search location. Neither establishes that the player is still there. A dotted underline marks intermediate ship signature multiples inferred from the base value up to the largest listed group. A question mark marks those estimates in scan alerts. Verify the actual deposits in game.

### Notifications

Choose **Advanced settings → Notifications**. Each switch saves immediately.

![Notification choices for rock scans, refinery completions, wallet changes and important errors, with the position control for detached alerts](images/notifications.png)

| Switch | What appears | Default |
| --- | --- | --- |
| Automatic rock scan | Primary ore, rock count, radar signature and possible secondary ores while you aim at a rock. Turning it off stops automatic reading. | Off |
| Refining completed | Station and, for a grouped notice, the number of completed orders reported in the game log. | On |
| Gains | A signed amount for each observed increase or decrease in aUEC. The first balance after connecting sets the baseline. | Off |
| Important errors | Telemetry and rock scanner problems. | Off |

Notifications normally appear on the dashboard. Turn on **Detach alerts** and drag the sample to position the overlay over the game. Clicks pass through to the game. Turn it off to return to the dashboard.

The current rock takes priority for as long as its signature remains in view. Brief recognition gaps are tolerated. If a scan interrupts another alert, that alert returns first when you look away. Other notifications follow in the order received.

Refinery notifications work without OCR. The game log identifies the station but does not identify the individual lots. Use **Journal → Event type → Refining completed** to review them even if the notification switch is off.

#### Set up automatic rock scans

1. Open **Advanced settings → Notifications**, turn on **Automatic rock scan** and select **Scan area**.
2. With a distant signature visible, tap **Preview in 4 s** and switch back to Star Citizen before the countdown ends.
3. In the preview, drag the frame over the number above the reticle. Resize it from the lower right corner. Include all the digits and leave the icon outside the frame where possible. Any HUD colour works.
4. Release the frame to save it for this resolution. Close settings and return to the game. Normal flight works even with another dashboard tab open.

![Rock signature settings with the four-second preview and reset buttons](images/mining-scan-settings.png)

Windows reads only the framed area during automatic scans. The companion needs live telemetry, a ship the catalogue recognises as a mining ship and Star Citizen in the foreground. Scanning pauses on foot, in other vehicles, in menus and when you switch away from the game. The companion saves the frame coordinates locally and discards the preview and automatic scan images.

#### Read a scan alert

By default, the result appears on the dashboard. To see it **over Star Citizen**, enable **Detach alerts** in **Advanced settings → Notifications** and drag the sample to a clear spot above the reticle. The overlay stays visible while you aim and lets clicks pass through to the game.

[![In-game view with the companion’s Bexalite ×3 overlay above the purple 10,800 radar signature](images/mining-scan-overlay.jpg)](images/mining-scan-overlay.jpg)

In the cockpit above, **10,800** is three times the Bexalite signature of **3,600**. The companion shows **Bexalite ×3** above the in-game number. Select the image to see the overlay at full size.

Here is a second example at **RS 7200**, which suggests two rocks.

<img src="images/mining-scan-bexalite.png" width="420" alt="Rock scan notification showing Bexalite ×2 above RS 7200, with Borase and Gold on the last line">

The purple line shows the likely primary ore and estimated rock count. The last line lists other ores the rocks could contain, here **Borase** and **Gold**. It disappears when the catalogue lists no secondary ores. Scan up close in game to confirm composition, quality and fracture difficulty.

The alert appears once while the signature stays in view. Two matching contrast readings can trigger it immediately. A single reading needs confirmation on the next frame. Conflicting digits, unknown signatures and ambiguous matches stay silent.

If a known signature stays silent, check that **Automatic rock scan** is on and preview the frame again at the current resolution. Keep the digits inside the frame and the icon outside. Turn on **Important errors** to see whether Windows OCR is unavailable. You can always type the number into **Ore name or RS**.

## UEX

**Prices**, **Routes**, **Equipment** and **Refineries** query the [free public UEX Corp API](https://uexcorp.space/api/documentation/) on demand. Filtering and profit calculations run locally. The four views share a cache and a rate limit stored in your Windows profile. Requests are spaced at least 1.05 seconds apart, with any longer retry delay requested by UEX respected. Messages distinguish local limits, server limits and network errors.

### Refineries

On the current mineral in Mining, **UEX · Prices** opens the sale locations. **UEX · Refineries** ranks stations for that mineral by reported yield bonus. A dash means the bonus is unknown. The ranking excludes travel, processing fees and waiting time. Select **← Mining** to return to the same mineral.

![Aluminum yield bonuses and the age of each UEX report](images/uex-refineries.png)

### Prices

Use one field to search by resource, city, station or terminal. The system filter also applies to location suggestions. A city can group several terminals. Selecting a specific terminal opens its own listing.

**Sell** and **Buy** use the player's perspective. Sell ranks buyers from highest to lowest, while Buy ranks sellers from lowest to highest. Tap an offer for the terminal's **Terminal buys** and **Terminal sells** lists. Zero demand may prevent a sale. **Back** restores the commodity, raw or refined variant, filters and scroll position. From Mining, tap UEX for ore sale locations.

A green clock means the report is less than 24 hours old. Yellow means 24 hours to under five days, red means at least five days and a dash indicates unknown age.

### Routes

The departure field uses the last precise location reported by LIVE. A unique matching terminal is selected automatically. If several match, choose one from the top of the list. A manual selection takes priority until you choose **Last known area** in the departure list.

Use a selected ship's nominal capacity or enter the space actually available. A departure point and free capacity are enough. Leaving the destination empty includes every destination. Omitting the budget removes the spending limit. You can also choose **Unlimited** on the keypad.

Tap **⇄** to reverse the route when the destination is a valid departure terminal. The list puts the highest estimated gross profit first, with shorter distances breaking ties. Fuel and fees are excluded.

Open a route to compare the purchase and sale prices per SCU, totals and the age of each price report when known. The detail view shows how many whole SCU fit, how much space and budget remain and whether cargo space, budget or reported supply and demand limited the load.

After an empty response, the app retries once after three seconds and keeps previous results when available. Further retries are manual.

### Equipment

Search for an item by name, filter by system and compare shops. For components, narrow the list by type, class and grade. Apply a ship filter only when you want to check its slots. The current vehicle, last known vehicle and manual selection are distinct. **Stock** indicates a factory fit. **Unverified** means the available slot data cannot confirm compatibility. A matching size alone is insufficient. **Browser** opens the UEX entry in your default Windows browser.

## Ships

Open **Ships**, search for a model and tap its name. The projection and factory specifications come from the selected channel’s local catalogue. You can inspect any model while the centre panel continues to show your own vehicle.

On foot, the flight figures, cargo capacity, signatures and stock weapons span the full width of the panel.

![Anvil Paladin on foot with flight figures, radar signatures and stock guns across the full panel](images/ships-on-foot.png)

- Tap **Parts** to see which sections can trigger destruction. **Hull HP** already includes **Vital HP**.
- **Shield HP** combines the capacity of the stock shield generators.
- Tap **Stock guns** to see the selected model’s factory weapons across all mounts.

### Deflection check

When your current seat reports weapons, **Deflection check** appears on the right. It uses the guns at your seat, even in a ground vehicle that reports weapons without full vehicle data. The ship you selected in **Ships** supplies the armor thresholds.

The cyan bar shows damage from **one projectile**. The gold marker shows the energy or physical threshold at 100% armor. In this example, a Relentless L-21 Gatling round deals **149.7** physical damage against the Paladin’s **228** threshold. The margin is **−78.3**, so the result is **Deflected**.

![Paladin deflection check with the cyan damage bar ending 78.3 points below the gold threshold marker](images/ships-deflection.png)

A positive margin means the projectile exceeds the threshold. The companion cannot see the target’s current condition. Shields, range, damaged armor and weak points can change the outcome in game.

### Signatures · SCM

The panel compares factory loadouts under the same reference conditions. **≈** marks an estimate. Actual power allocation, heat and emissions can differ in flight.

- **EM** uses nominal emissions from online power plants, guns and coolers. Shields run at 75%, each radar gets two power segments and each life support generator gets one, subject to component minimums. The quantum drive is off.
- **IR** assumes a fixed cooling load of 28/68 (about 41%) across the stock coolers.
- **CS Z** is the Z-axis radar cross section recorded in the game files.

A dash means the catalogue lacks the necessary data. If you have an older catalogue, rebuild it to populate the new fields.

## Right-hand controls

Check the role in the top-right corner when you board a vehicle or change seats. The companion builds the controls for that role from the actions the game reports. The panel updates independently of the left tab, so you can keep a contract or a mining search open. The status line at the bottom tells you when controls are ready or the game needs focus.

### On foot and in EVA

The health cross loses pixels as health drops and reforms as you recover. The percentage and the outer ring show your remaining health.

The personal gauges and the bottom row in a vehicle share the same alerts. Water and food turn yellow at 40% and red at 25%. Oxygen turns yellow at 33% and red at 13%. Body temperature turns yellow outside 36.5–37.5 °C and red outside 34–39 °C. These thresholds apply to the player even while the ship instruments are visible.

Critical water and food readings pulse gently in both views. On foot, the water animation stays inside the measured fill level. The lung icon moves faster as oxygen drops and stops at zero or when the reading is missing. This animation illustrates the oxygen reserve. Only the pulse uses the heart rate reported by the game. These effects respect reduced motion.

- **Personal** gives you the helmet, flashlight, visor wipe, mobiGlas, star map and inventory.
- **Gestures** lets you wave, point, salute, sit and perform other emotes.
- **Tracking & comms** includes head tracking, recentering, VR controls, voice channel selection and FOIP.

![Personal controls, gestures and tracking beside the player outfit and vitals](images/on-foot-journal.png)

### Pilot, crew and gunner seats

As a **pilot**, use **Flight assists** to adjust G-Safe, ESP, decoupled flight or the speed limiter. **Modes & scanning** lets you switch between SCM and NAV, send a radar ping or adjust scan focus. **Quantum** selects the mode. **Jump** engages travel and requires a two-second hold followed by release.

**Systems & weapons** groups lights, door and port locks, communications, gimbal settings and aiming indicators. Look here for **ATC** when it is available outside the centre row. The **Emergency** controls along the bottom require a two-second hold and release.

![Flight assists, scanning, ship systems, weapons and emergency controls on the right](images/flight-controls.png)

In a **crew** or **gunner** seat, look for **Seat controls** to open mobiGlas, use the star map or hail a target. For [ground vehicles](#ground-vehicles-and-powered-suits), recognising the model from a seat alone cannot enable controls.

### Turret mode

When the game reports turret control and weapon settings, the centre row shows gimbal lock, staggered fire, single PIP, lag PIP, PIP fading, precision lines and UI magnification. The right panel also offers light amplification when the turret provides it. **Hull** still shows overall vehicle health. Mining and salvage modes keep their own centre rows.

### Mining mode

Activating mining at the pilot seat changes the heading to **Mining mode**. The right panel keeps **Flight assists**, **Modes & scanning** and **Ship systems** available. You can ping, adjust scan focus or call ATC without giving up a laser or consumable shortcut in the centre. The **Mining** tab on the left lets you browse resources without changing the vehicle's operating mode.

![Mining mode with a laser, module and consumables in the centre and ship controls on the right](images/mining-controls.png)

### Salvage mode

Look for **Salvage tools** at the top of the right panel. Cycle modifiers for the left, right, focused or structural tool. Use **Gimbal** and **Recenter** to aim, **Axis** and **Space − / +** to set beam spacing and **Tractor − / +** to change tractor beam distance. The default centre row selects the heads and controls fracture and disintegration.

![Salvage tools at the top right with head selection and structural actions in the centre](images/salvage-controls.png)

When you [customise the seven shortcuts](#pilot-shortcuts), a displaced action stays available on the right if the game allows it. Changing the layout cancels a touch already in progress. Hold times follow the action. See [game controls](#game-controls) for touch timing and state feedback.

## Pilot shortcuts

Open **Advanced settings → Shortcuts**. Each mode has seven slots. The library remains available with the game closed.

1. Filter by action group or search in English or the current interface language.
2. Drag an icon onto a slot, or tap the action and then the slot. Dragging between assigned slots swaps them. Swipe on the labels to scroll.
3. **Reset mode** restores just the active row. **Save changes** saves all five rows. **Cancel** discards the current edits.

Selections are stored locally in `settings/shortcuts.json`. Unavailable actions stay dimmed and long presses follow their assigned actions. The editor sends no game commands.

### Default layouts

| Context | Centre controls |
| --- | --- |
| Normal flight outside station and armistice areas | Power, Engines, Weapons, Shields, Gear, Doors, Light amp |
| Recognised station, armistice zone or missing location | Power, Engines, Gear, Doors, ATC, Cargo ATC, Docking |
| Mining mode | Power, laser type, module, three consumables and jettison |
| Salvage mode | Power, Engines, left head, right head, fracture, disintegrate and all heads |
| Refueling mode | Power, Engines, Weapons, Shields, Gear, Doors, Docking |

Industrial modes follow the active seat's operating mode without switching the left tab. The right panel groups secondary controls, including module, aiming, spacing and tractor beam adjustments. The game may not report the selected salvage heads. Station detection uses place names and identifiers, so the row can stay visible while hovering inside a hangar or leaving its area. If the centre row lacks ATC, look on the right when the game offers it.

## Game controls

The seat, game mode, equipment data and `ListTriggerableActions` response determine which controls appear. Only the game can verify some equipment, range and targeting requirements.

- **Flight assists** follow the selected `enabled` setting. A disabled setting remains selectable when the action is available. The `active` flag can vary with flight conditions. See the [StarDeck state tests](https://github.com/cig-oss/sc-stardeck-plugin/blob/main/crates/sc-streamdeck/src/keys/state_toggle.rs#L567-L590).
- **State feedback** waits for telemetry. **Confirmed** means an observed change. **No change reported** means no change was seen within 1.7 seconds. **Status unavailable** means the state disappeared while waiting. A lost stream cancels pending confirmation. Some actions, including [ESP](https://github.com/cig-oss/sc-stardeck-plugin/blob/main/crates/sc-field-catalog/fields.toml#L296-L310), may be accepted without a visible state change.
- **Touch input** sends at most one action per touch. Tap to turn on Power or Engines. To turn either off, hold for one second and release over the same button. Quantum engagement, mining cargo jettison and emergency controls require two seconds. Release elsewhere to cancel. A hold expires after 6.5 seconds.
- **Initial power state** waits for a new reading after 650 ms when entering the seat. A cockpit indicator showing power off takes precedence over a generator reported as active.
- **Connection checks** verify the seat, action, state, data freshness and foreground window immediately before sending. A context change or lost signal blocks the action. Repeating the same sequence number does not extend freshness. The companion never simulates Windows keystrokes or retries a refused order automatically.

For a live check, start with lights or a reversible flight assist and compare the panel with the in-game setting. Keep emergency-control testing in simulation.

The Rust client uses `sc-telemetry-client` and `sc-telemetry-proto` over local gRPC. It requests available actions when entering the game and whenever the role, seat or vehicle changes. Empty or unavailable action lists trigger another read after delays ranging from two to 30 seconds. Only the list request is retried. After an authentication failure, correct the passphrase or select **Reconnect**.

## Ground vehicles and powered suits

The catalogue renders ground vehicles from local 3D meshes, including wheels. Powered suits use their articulated structure and available factory equipment. **From seat** means only the seat was identified. Tap **Model** to cycle through variants sharing that seat. This changes only the displayed image and name. The choice resets on seat or session changes. A model reported by the game takes precedence.

If vehicle telemetry is missing, the dashboard shows available driver and environment readings. Seat identification alone cannot enable vehicle controls. Rebuild older catalogues if these visuals are missing.

## Player outfit

The companion keeps the last successfully rendered outfit in memory while loading a fresh image when you leave a seat. It clears this cache on player, build or channel changes and on disconnection.

The outfit reader uses persistent `AttachmentReceived` events from the current `Game.log` for the active installation and build. It checks roughly every five seconds on foot and every 30 seconds in the demo. In live play it uses the character identified by telemetry. The demo ignores logs containing multiple players. This view does not read rotated logs.

![A helmetless pilot with short hair and a beard in the companion hologram](images/player-without-helmet.png)

*Take off your helmet and you might recognise your haircut and beard in the hologram.*

**Last logged** shows the UTC time of the last recorded outfit piece. The hologram uses the base head without custom facial adjustments. Refresh an older outfit catalogue to add head meshes.

Some removals and changes can be missing. **Partial outfit** means a known piece lacks usable geometry. The reference model appears without a timestamp if the undersuit or required head or helmet mesh is unavailable. Demo vitals and wallet readings remain simulated even if the image is based on a real log.

The active generation's `outfits` cache stores compressed meshes and an index containing the local installation path. The renderer uses a standard male body in monochrome, without custom body shape, colours or weapons. `pose.py` uses joints and mesh weights for a static pose with lowered arms and slightly bent elbows. Rigid items can overlap. The app keeps the index and meshes in AppData and does not persist the player's name or outfit composition.

## Instruments

| Instrument | How to read it |
| --- | --- |
| Quantum travel | During an active jump the dashboard shows the destination, animated motion and the SDK's `eta_seconds`. A dash means no ETA. Rotation does not represent trip completion. |
| Missile warning | A red glow pulses around your ship and takes priority over the radar animation. The banner reads **Missile incoming** for a flashing major missile warning. Other missile warnings read **Missile alert**. |
| Radar alert | Two amber waves and a label appear for 1.5 seconds when the signal starts. The small indicator remains while the warning is active. The waves carry no direction or target information. |
| System alerts | Orange indicates a minor alert and red a major one. Power, weapons, thrusters, shields, cooling and quantum alerts identify affected systems. The radar alert can indicate a lock. Target, direction, exact fault and part-level damage may be unknown. |
| CrimeStat | A check represents zero, with a number and five progress marks for levels one through five. The companion draws the badge using its own artwork. Without a reading, the badge disappears. |
| Injuries | Markers show approximate body regions. T1 is severe, T2 moderate and T3 minor. Detection relies on English injury notices, treatment and respawn events in the current log. Missing or translated notices can leave gaps. |
| Health and hull | The gauges use a green-to-red scale. The vehicle silhouette changes from blue at full hull through yellow to red as global health falls. |
| Heart rate | Blue below 90 bpm, yellow from 90 to 170 inclusive and red above 170. The illustrative trace follows BPM and disappears without a valid reading. |
| Temperature | The scale covers 30–44 °C. The number shows the value reported by the game. |
| Boost | Red below 25% and flashing below 20% unless Windows reduces motion. The normal colour returns at 25%. |
| Shields | The Halo arcs shorten and change from cyan through amber to red as charge falls, without flashing. An empty face leaves a faint outline. Four faces show front, rear, left and right. Two faces split the halo into front and rear halves. A single bubble or aggregate value changes all arcs together. Missing data hides the halo. |
| Countermeasures | An amber effect marks decoy use. A blue wave marks noise use. The count is the change between consecutive readings on the same vehicle and can combine several bursts. |
| Flight tapes | Speed marks are spaced by 5 m/s and altitude by 20 m. North is 0°. Vertical speed spans both sides of zero. Current and peak acceleration share an adaptive scale. |

Live stocks show the values received. The preview uses documented factory capacities where available. The panel does not estimate remaining missiles or shots per burst. In the demo you can tap boost and countermeasure gauges or toggle shields. Missing scales disappear outside simulation. On foot the gauges use individual icons and level markers. Control colours distinguish functions, selected states, holds and emergency actions.

## Local connection

Before authenticating to `127.0.0.1:2942`, the Rust client verifies that the recognised Star Citizen process owns the port. It uses the passphrase entered in settings. LIVE and PTU credentials have separate entries in Windows Credential Manager for the current Windows user. The dashboard receives only their configuration status. Raw telemetry frames, account balances and personal history are excluded from the extracted catalogues.
