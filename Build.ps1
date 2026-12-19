[CmdletBinding()]
param(
    [ValidateSet('all','LIVE','PTU')][string]$Channel = 'all',
    [string]$Root,
    [ValidateRange(1,8)][int]$Jobs = 3,
    [string]$Python,
    [switch]$List,
    [switch]$Inspect,
    [switch]$Translation,
    [switch]$Verify,
    [switch]$Gallery,
    [switch]$Force
)

$ErrorActionPreference = 'Stop'
# The background host may inherit the module paths of another PowerShell edition.
# Resolve the Windows tools from this process without changing the user profile.
if ($PSVersionTable.PSEdition -eq 'Desktop') {
    Import-Module -Scope Local -Name "$PSHOME\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1"
    Import-Module -Scope Local -Name "$PSHOME\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1"
}
if (-not $env:LOCALAPPDATA) { throw 'LOCALAPPDATA is required.' }
$runtime = Join-Path $env:LOCALAPPDATA 'SC Flight Companion\runtime'
$interpreter = Join-Path $runtime 'Scripts\python.exe'
$appRuntime = Join-Path (Split-Path -Parent $PSScriptRoot) 'runtime'
$bundled = ((Split-Path -Leaf $PSScriptRoot) -eq 'tools') -and (Test-Path -LiteralPath $appRuntime -PathType Container)
if ($bundled) {
    $interpreter = Join-Path $appRuntime 'python.exe'
    if (!(Test-Path -LiteralPath $interpreter -PathType Leaf) -or !(Test-Path -LiteralPath "$appRuntime\node.exe" -PathType Leaf)) {
        throw 'Missing private runtime. Run the companion installer again.'
    }
}
$packages = Join-Path $PSScriptRoot 'requirements.txt'
$marker = Join-Path $runtime 'dependencies.sha256'
$node = if ($bundled) { $appRuntime } else { Join-Path $runtime 'Lib\site-packages\nodejs_wheel' }
$spec = (Get-FileHash -LiteralPath $packages -Algorithm SHA256).Hash + '-reader-1.0.4'
$previousPath = $env:Path
$previousBytecode = $env:PYTHONDONTWRITEBYTECODE
$previousUTF8 = $env:PYTHONUTF8
$previousPythonPath = $env:PYTHONPATH

function Invoke-CompanionPython {
    param([string[]]$Arguments)
    & $interpreter -X utf8 @Arguments
    if ($LASTEXITCODE -ne 0) { throw "SC Xeneon Companion failed (exit $LASTEXITCODE)." }
}
try {
    $env:PYTHONDONTWRITEBYTECODE = '1'
    $env:PYTHONUTF8 = '1'
    $env:PYTHONPATH = $null
    if ($Inspect -or $Translation) {
        $inspectArgs = @('-B',(Join-Path $PSScriptRoot 'build.py'),'--inspect')
        if ($Translation) {
            $request = $env:SCFC_TRANSLATION | ConvertFrom-Json
            if ($request.scope -eq 'briefs' -and $request.action -eq 'import') {
                Add-Type -AssemblyName System.Windows.Forms
                $picker = New-Object Windows.Forms.OpenFileDialog
                try {
                    $picker.Filter = 'Star Citizen (*.ini)|*.ini'
                    $picker.CheckFileExists = $true
                    if ($picker.ShowDialog() -ne 'OK') { Write-Output '{"cancelled":true}'; return }
                    $env:SCFC_BRIEF_FILE = $picker.FileName
                } finally { $picker.Dispose() }
            }
            $inspectArgs = @('-B',(Join-Path $PSScriptRoot 'localization.py'))
        }
        if ($Root) { $inspectArgs += @('--root',$Root) }
        if (Test-Path -LiteralPath $interpreter) { Invoke-CompanionPython -Arguments $inspectArgs }
        elseif ($Python) { & $Python @inspectArgs }
        elseif (Get-Command py.exe -ErrorAction SilentlyContinue) { & py.exe -3.12 @inspectArgs }
        else { throw 'Python 3.12 is required.' }
        if ($LASTEXITCODE -ne 0) { throw 'Cannot inspect game installations.' }
        return
    }
    if (!$bundled -and !(Test-Path -LiteralPath $interpreter)) {
        if ($Python) {
            & $Python -m venv $runtime
        } elseif (Get-Command py.exe -ErrorAction SilentlyContinue) {
            & py.exe -3.12 -m venv $runtime
        } elseif (Get-Command python.exe -ErrorAction SilentlyContinue) {
            & python.exe -m venv $runtime
        } else {
            throw 'Install Python 3.12 x64 or pass -Python with its executable path.'
        }
        if ($LASTEXITCODE -ne 0) { throw 'Cannot create private Python environment.' }
    }
    if (-not ($List -or $Verify)) {
        if (!$bundled -and (!(Test-Path -LiteralPath $marker) -or
            (Get-Content -LiteralPath $marker -Raw).Trim() -ne $spec -or
            -not (Test-Path -LiteralPath (Join-Path $node 'node.exe')))) {
            Invoke-CompanionPython -Arguments @('-m','pip','install','--disable-pip-version-check','--only-binary=:all:','-r',$packages)
            Invoke-CompanionPython -Arguments @('-m','pip','install','--disable-pip-version-check','--no-deps','scdatatools==1.0.4')
            Set-Content -LiteralPath $marker -Value $spec -Encoding ASCII
        }
        $env:Path = $node + ';' + $previousPath
    }
    $arguments = @('-B',(Join-Path $PSScriptRoot 'build.py'),'--channel',$Channel,'--jobs',[string]$Jobs)
    if ($Root) { $arguments += @('--root',$Root) }
    if ($List) { $arguments += '--list' }
    if ($Verify) { $arguments += '--verify' }
    if ($Force) { $arguments += '--force' }
    Invoke-CompanionPython -Arguments $arguments
    if (-not $List -and -not $Verify) {
        $pilot = @('-B',(Join-Path $PSScriptRoot 'pilot.py'),'--channel',$Channel)
        if ($Root) { $pilot += @('--root',$Root) }
        Invoke-CompanionPython -Arguments $pilot
        $wear = @('-B',(Join-Path $PSScriptRoot 'outfits.py'),'--channel',$Channel)
        if ($Root) { $wear += @('--root',$Root) }
        if ($Force) { $wear += '--force' }
        Invoke-CompanionPython -Arguments $wear
    }
    if ($Gallery -and -not $List) {
        Invoke-CompanionPython -Arguments @('-B',(Join-Path $PSScriptRoot 'gallery.py'),'--channel',$Channel)
    }
}
finally {
    $env:Path = $previousPath
    $env:PYTHONDONTWRITEBYTECODE = $previousBytecode
    $env:PYTHONUTF8 = $previousUTF8
    $env:PYTHONPATH = $previousPythonPath
}
