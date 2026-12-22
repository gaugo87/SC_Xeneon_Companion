# Local Windows API

[Home](../README.md) · [Dashboard](dashboard.md) · [Voice assistant](assistant.md)

The companion installs a PowerShell client. Run it while the application is open to navigate, inspect telemetry and query available actions without moving the mouse or switching foreground windows.

When the companion is in the system tray, **show** wakes the dashboard and waits for it to load. Status and telemetry queries keep it asleep. Open the dashboard before sending input or game actions.

## Read and navigate

```powershell
$sc = Join-Path $env:LOCALAPPDATA 'SC Flight Companion\app\tools\Companion.ps1'
& $sc views
& $sc inputs
& $sc status status
& $sc read actor.vitals -Json
& $sc show blueprints -Json
& $sc show ships Corsair -Json
& $sc actions
```

Use `& $sc show new_blueprints -Json` to see additions since the previous game build catalogued on the same channel. The command returns the game version and a count, which can be zero. If the **New** button is hidden because there is no comparison yet, the command reports the view as unavailable.

Read the search values from the operator. Select the relevant commands for the view you want to open.

```powershell
$resource = Read-Host 'Resource name'
$system = Read-Host 'System name'
& $sc show mining $resource -System $system
& $sc show prices $resource -System $system

$terminal = Read-Host 'Terminal name'
& $sc show prices $terminal -Expand
& $sc show prices $terminal -Buy

$departure = Read-Host 'Departure terminal'
$capacity = [int](Read-Host 'Free cargo space in SCU')
& $sc show routes $departure -Scu $capacity -Expand

$item = Read-Host 'Equipment name'
& $sc show equipment $item -Shops
```

Use `-Ship` to select a ship explicitly. Without it, Equipment searches all ships. Routes needs cargo capacity from a ship, the panel or `-Scu`. Use `-To` and `-Budget` to narrow the results. The two sections maintain independent selections. The current and last known vehicles remain available through the selector.

`show` confirms navigation. Network data may still be loading. `read` returns values from the most recent fresh SDK frame using the original field names. Paths use dots and zero-based indices. `status` exposes dashboard state. The results can contain personal game data. Keep them private.

## Interact with the current view

| Operation | Behaviour |
| --- | --- |
| `inputs` | Lists mounted buttons, scrollable areas and the touch keyboard state in the left panel. |
| `tap` | Accepts a control ID or unique label in the displayed language. Rejects disabled or ambiguous targets. |
| `type` | Replaces the contents of the active touch keyboard. |
| `key` | Selects a keyboard key or a supported command such as `Enter`, `Backspace` or `Escape`. |
| `scroll` | Accepts `up`, `down`, `top`, `bottom` or an offset. |

These operations work inside the dashboard. They generate no synthetic Windows input and provide no access to advanced settings, credentials or flight controls.

## Game actions

`action` requires an exact action name advertised by the game, a live connection and the game in the foreground. Protected actions and actions without a visible button require repeating the exact name with `-ConfirmAction` and keeping the context unchanged throughout the confirmation period.

An accepted request may have no observable effect. Never retry a game action automatically. The local interface accepts clients running under the same Windows account and opens no network listener.
