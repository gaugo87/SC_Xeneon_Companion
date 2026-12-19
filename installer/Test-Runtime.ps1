# Run in a throwaway profile without access to Python, pip or Node from PATH.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Stage)
$ErrorActionPreference = 'Stop'
$previous = @{}
foreach ($key in @('Path','LOCALAPPDATA','NODE_PATH','NODE_OPTIONS','PYTHONHOME','PYTHONPATH')) {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
}
$stageDir = (Resolve-Path -LiteralPath $Stage).Path
$sandbox = Join-Path (Split-Path -Parent $stageDir) 'offline runtime test'
$runtime = Join-Path $stageDir 'runtime'
try {
    [void][IO.Directory]::CreateDirectory($sandbox)
    $env:LOCALAPPDATA = $sandbox
    $env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
    $env:NODE_PATH = $null
    $env:NODE_OPTIONS = $null
    $env:PYTHONHOME = $null
    $env:PYTHONPATH = $null
    $smoke = @'
import sys, sqlite3, ssl, subprocess
from pathlib import Path
from importlib.metadata import distribution
import numpy, google_crc32c, zstandard
from Crypto.Cipher import AES
import build, localization, outfits, pilot, pose
root = Path(sys.executable).parent
assert sys.flags.isolated and sys.version_info[:2] == (3, 14)
assert all(Path(entry).is_relative_to(root.parent) for entry in sys.path)
assert distribution("scdatatools").locate_file("scdatatools/p4k.py").is_file()
assert numpy.arange(5).sum() == 10
assert sqlite3.connect(":memory:").execute("select 1").fetchone() == (1,)
subprocess.run([root / "node.exe", "-e", "require('node:zlib')"], check=True)
print("Embedded Python and renderer verified")
'@
    $probe = Join-Path $sandbox 'probe.py'
    Set-Content -LiteralPath $probe -Value $smoke -Encoding ASCII
    & "$runtime\python.exe" -B -X utf8 $probe
    if ($LASTEXITCODE) { throw 'Private runtime failed its import check' }
    $shell = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
    $scan = & $shell -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$stageDir\tools\Build.ps1" -Inspect -Root $sandbox
    if ($LASTEXITCODE -or !$scan) { throw 'Offline catalogue inspection failed' }
    $state = ($scan -join [Environment]::NewLine) | ConvertFrom-Json
    if ($state.LIVE.state -ne 'absent') { throw 'Unexpected installation during offline test' }
} finally {
    foreach ($key in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($key,$previous[$key])
    }
}
