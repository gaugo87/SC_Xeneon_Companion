# Run the synthetic test suite without installing the companion or reading the game.
[CmdletBinding()]
param(
    [string]$Python = 'python.exe',
    [switch]$PythonOnly
)

$ErrorActionPreference = 'Stop'
$previous = @{}
foreach ($key in @('SC_TEST_CATALOGS', 'SCFC_CATALOG', 'PYTHONUTF8', 'PYTHONDONTWRITEBYTECODE', 'PROTOC')) {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
}

function Invoke-PythonCheck {
    param([string[]]$Arguments)
    & $Python -B @Arguments
    if ($LASTEXITCODE -ne 0) { throw "Python check failed: $Arguments" }
}

Push-Location -LiteralPath $PSScriptRoot
try {
    $env:SC_TEST_CATALOGS = $null
    $env:SCFC_CATALOG = $null
    $env:PYTHONUTF8 = '1'
    $env:PYTHONDONTWRITEBYTECODE = '1'
    Invoke-PythonCheck -Arguments @('-m', 'unittest', 'discover', '-s', 'tests', '-v')
    if ($PythonOnly) { return }

    # protoc-wheel-0 also works when calling a virtualenv by its absolute path.
    if (!$env:PROTOC) {
        $protoc = & $Python -c "import sysconfig, pathlib; print(pathlib.Path(sysconfig.get_path('purelib')) / 'protoc/data/bin/protoc.exe')"
        if ($LASTEXITCODE -ne 0) { throw 'Cannot locate Python packages' }
        if (Test-Path -LiteralPath $protoc -PathType Leaf) { $env:PROTOC = $protoc }
    }
    & "$PSScriptRoot\Desktop.ps1" -Test -BuildOnly
    $scenarios = @(Get-Item -LiteralPath 'tests\assist_feedback.py')
    $scenarios += Get-ChildItem -LiteralPath 'tests' -Filter '*_panel.py' -File | Sort-Object Name
    foreach ($scenario in $scenarios) {
        Write-Host "Running $($scenario.Name)"
        Invoke-PythonCheck -Arguments @($scenario.FullName)
    }
    Write-Host "Passed all $($scenarios.Count) interface scenarios."
} finally {
    foreach ($key in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($key, $previous[$key])
    }
    Pop-Location
}
