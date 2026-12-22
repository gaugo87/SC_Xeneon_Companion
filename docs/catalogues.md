# Local game catalogues

[Home](../README.md) · [Installation](installation.md) · [Development](development.md)

## How the 3D views are generated

The companion generates all 3D visuals on your PC from the geometry in your installed game files. The installer includes the extraction and rendering tools. It ships without the game's 3D assets.

- **Ships, ground vehicles and powered suits** use the meshes and attachment points found during the catalogue build. The renderer assembles the hull or frame, wheels and available exterior equipment. The dashboard selects the matching view from vehicle telemetry or a recognised seat.
- **Player outfits** use a local cache of equipment meshes. When the game logs a change of clothing or armour, the companion assembles the recognised pieces on a reference body. It keeps the [last rendered outfit](dashboard.md#player-outfit) visible during seat transitions.

Some variants share a model. Missing geometry, unresolved attachments or incomplete logs can leave parts out of a view. Rebuild the catalogue after a game update to refresh the models for that installation.

## Installation detection

The companion looks for valid `Data.p4k` and `build_manifest.id` files under the StarCitizen directory. **LIVE** and **PTU** have independent catalogues. With `-Inspect`, the `additional` list reports other installations, including HOTFIX and EPTU. With `-List` and no channel filter, these entries carry `"supported": false`. The builder skips them during extraction.

The [Journal](dashboard.md#journal) can still read HOTFIX logs and match blueprint rewards against the LIVE catalogue. No separate HOTFIX catalogue is needed.

The builder searches common locations on fixed drives. For a custom library, use `-Root` or set `SC_ROOT` locally. If several copies of the same channel are found, select the intended installation directory explicitly. Keep machine-specific paths out of the repository.

## Build the LIVE catalogue

**Installed companion:** close Star Citizen, open **Advanced settings → Updates** and build the LIVE catalogue. Setup 1.0.1 and later include all runtime dependencies. No command line or internet access is needed for local extraction.

**Source checkout:** [install the development tools](development.md), close the game and run PowerShell from the repository root.

```powershell
.\Build.ps1 -Channel LIVE -List
.\Build.ps1 -Channel LIVE -Gallery
.\Build.ps1 -Channel LIVE -Verify
```

The first source build fetches libraries and Node.js from PyPI into a private development environment. Routine rebuilds can run offline. If the Python launcher is missing, pass the path to Python 3.12 with `-Python` when creating the environment.

| Option | Effect |
| --- | --- |
| `-Inspect` | Compare installations and catalogues, then return JSON without rebuilding. |
| `-List` | Detect game installations and report versions without extracting archives. |
| `-Root` | Select a StarCitizen parent directory or a channel directory. |
| `-Channel LIVE` or `-Channel PTU` | Process one channel. By default the builder processes all supported installations. |
| `-Gallery` | Write an offline HTML gallery and print its location. |
| `-Verify` | Check the version, SQLite tables and ship PNG hashes without rebuilding. The outfit cache is checked separately when used. |
| `-Force` | Rebuild even if the build number is unchanged. |
| `-Jobs 2` | Limit parallel renders. The default is three. |

## Storage and access

Each Windows account has its own files under `%LOCALAPPDATA%\SC Flight Companion`. This historical directory name is retained for compatibility.

```text
runtime/
catalogs/
  LIVE/
    current.json
    <build>/<generation>/
      catalog.sqlite
      visuals/
      outfits/
        index.json
      manifest.json
      issues.json
      gallery.html
  PTU/
    current.json
    <build>/<generation>/...
```

The optional `gallery.html` filters images by name, role or class. A single image can represent several classes. Its detail view identifies parts the renderer could not place. The model uses available factory equipment and may show a different pose from the one visible during play.

Read `current.json` and resolve `generation` relative to the channel directory. Open `catalog.sqlite` read-only. Resolve `ships.image` relative to that generation. Check the channel and build in `manifest.json` against the running game and reload the pointer after a successful update.

| Data | Main tables and views |
| --- | --- |
| Provenance | `metadata`, `records`, `raw_records`, `localizations` |
| Vehicles | `ships`, `assemblies`, `vehicle_profiles`, `vehicle_definitions`, `factory_ammo` |
| Equipment | `items`, `loadouts`, `ports`, `ammo_containers`, `kiosks`, `shop_stock` |
| Contracts | `contracts`, `mission_briefs`, `variants`, `contract_results`, `item_rewards`, `legacy_missions` |
| Reputation | `ranks`, `reputation_gains`, `reputation_steps` |
| Blueprints | `recipes`, `ingredients`, `blueprint_rewards`, `mission_blueprints`, `default_blueprints` |
| Mining | `locations`, `mining_locations`, `mining`, `cluster_sizes`, `signatures`, `minerals_by_location` |

## Interpreting the data

- **Vehicles.** Records include technical variants, AI models and templates. The `issue` and `skipped` fields distinguish a missing hull from unresolved parts. Visuals use available meshes and selected exterior parts. Some accessories may be missing.
- **Equipment.** Factory loadouts and container capacities are reference values. Remaining supplies, wallet balances, owned plans and player reputation come from other sources.
- **Contracts.** Variants, restrictions and session variables affect offers. `mission_blueprints` includes possible success rewards and filters entries marked as unpublished. Draw chances and individual pool weights are stored separately. `reputation_steps` estimates successes from zero at a constant gain.
- **Recipes.** `mandatory_cost` and `optional_costs` describe the ingredient structure. Some rows are alternatives. Quantities retain their units and quality requirements.
- **Mining.** Cluster signatures multiply the base signature by cluster sizes found in game data. A `nearby` relationship links areas through location containers. It does not confirm a rock within sensor range. Areas without a verified link remain in the raw table.
- **Shops.** Catalogue prices and inventories are offline reference values. UEX supplies separate community reports. The catalogue excludes personal events and telemetry credentials.

## Sources and dependencies

The Python tools read P4K, DataCore, CryXmlB and location containers. The software renderer uses Node.js and built-in modules. The reader refers to the package format constant from the reader source included from `scdatatools`. Community work by SC Cockpit Relay also informed the mesh format reader. Game archives, textures, extracted models, private settings and installed dependencies stay outside version control.
