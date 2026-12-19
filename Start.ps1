$ErrorActionPreference = 'Stop'
$app = Join-Path $env:LOCALAPPDATA 'SC Flight Companion\app'
$exe = Join-Path $app 'sc-flight-companion.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Build SC Xeneon Companion with Desktop.ps1 first.' }
Start-Process -FilePath $exe -WorkingDirectory $app
