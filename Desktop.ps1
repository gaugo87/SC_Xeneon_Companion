[CmdletBinding()]
param([switch]$Test, [switch]$CatalogTests, [switch]$Run, [switch]$BuildOnly, [switch]$Release, [string]$DevRoot, [string]$Destination)
$ErrorActionPreference = 'Stop'
if (-not $env:LOCALAPPDATA) { throw 'Windows LocalAppData is required' }
$root = Join-Path $env:LOCALAPPDATA 'SC Flight Companion'
if (!$DevRoot) {
    $DevRoot = Join-Path $root 'dev'
    $aliasPath = Join-Path $env:LOCALAPPDATA 'SCFCBuild'
    if ((Test-Path -LiteralPath $aliasPath) -and ((Get-Item -LiteralPath $aliasPath).Target -contains $DevRoot)) {
        $DevRoot = $aliasPath
    }
}
$stage = Join-Path $DevRoot 'desktop'
$source = Join-Path $PSScriptRoot 'src-tauri'
$web = Join-Path $PSScriptRoot 'web'
$dist = Join-Path $stage 'dist'
$rust = Join-Path $stage 'src-tauri'
$icons = Join-Path $rust 'icons'
$previous = @{}
foreach ($key in @('Path','PROTOC','CARGO_HOME','RUSTUP_HOME','CARGO_TARGET_DIR','CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER')) {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
}
function Invoke-DesktopBuildStep {
    param([string]$Tool, [string[]]$Arguments)
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) { throw "Build step failed ($Tool)" }
}
function Copy-DesktopSource {
    param($File, $Dest)
    $out = Join-Path $Dest (Split-Path -Leaf $File)
    if (!(Test-Path -LiteralPath $out) -or ((Get-FileHash -LiteralPath $File).Hash -ne (Get-FileHash -LiteralPath $out).Hash)) {
        Copy-Item -LiteralPath $File -Destination $out
    }
}
function New-DesktopIcon {
    param([string]$File)
    Add-Type -AssemblyName System.Drawing
    $bitmap = [Drawing.Bitmap]::new(64,64)
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.Clear([Drawing.Color]::FromArgb(5,19,32))
    $g.SmoothingMode = 'AntiAlias'
    $pen = [Drawing.Pen]::new([Drawing.Color]::FromArgb(118,228,255),5)
    $g.DrawLines($pen,[Drawing.Point[]]@([Drawing.Point]::new(7,50),[Drawing.Point]::new(32,10),[Drawing.Point]::new(57,50),[Drawing.Point]::new(32,38),[Drawing.Point]::new(7,50)))
    $mem = [IO.MemoryStream]::new()
    $bitmap.Save($mem,[Drawing.Imaging.ImageFormat]::Png)
    $pen.Dispose()
    $g.Dispose()
    $bitmap.Dispose()
    $bin = [IO.BinaryWriter]::new([IO.File]::Create($File))
    try {
        $bin.Write([byte[]]@(0,0,1,0,1,0,64,64,0,0,1,0,32,0))
        $bin.Write([int]$mem.Length)
        $bin.Write([int]22)
        $bin.Write($mem.ToArray())
    } finally { $bin.Dispose(); $mem.Dispose() }
}
try {
    $node = Join-Path $root 'runtime\Lib\site-packages\nodejs_wheel'
    if (Test-Path -LiteralPath "$node\node.exe") { $env:Path = "$node;$env:Path" }
    if (Test-Path -LiteralPath "$DevRoot\cargo\bin\cargo.exe") {
        $env:RUSTUP_HOME = Join-Path $DevRoot 'rustup'
        $env:CARGO_HOME = Join-Path $DevRoot 'cargo'
        $env:Path = "$DevRoot\cargo\bin;$env:Path"
    }
    $gnu = Join-Path $env:LOCALAPPDATA 'SCFCtoolchain\mingw64\bin'
    if ((Test-Path -LiteralPath "$gnu\gcc.exe") -and ((rustc -vV) -match 'host: x86_64-pc-windows-gnu')) {
        $env:Path = "$gnu;$env:Path"
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "$gnu\gcc.exe"
    }
    $env:CARGO_TARGET_DIR = Join-Path $DevRoot 'target'
    if (!$env:PROTOC) {
        $protoc = Join-Path $DevRoot 'protoc\protoc\data\bin\protoc.exe'
        if (!(Test-Path -LiteralPath $protoc) -and !(Get-Command protoc.exe -ErrorAction SilentlyContinue)) {
            $interpreter = Join-Path $root 'runtime\Scripts\python.exe'
            if (!(Test-Path -LiteralPath $interpreter)) { throw 'Run Build.ps1 first, or install protoc.exe.' }
            Invoke-DesktopBuildStep $interpreter @('-m','pip','install','--only-binary=:all:','--no-deps','--target',"$DevRoot\protoc",'protoc-wheel-0==30.2')
        }
        if (Test-Path -LiteralPath $protoc) { $env:PROTOC = $protoc }
    }
    foreach ($dir in @($dist, $icons, "$rust\src","$stage\extractor")) { [IO.Directory]::CreateDirectory($dir) | Out-Null }
    Copy-DesktopSource "$PSScriptRoot\extractor\render.cjs" "$stage\extractor"
    [void][IO.Directory]::CreateDirectory("$stage\ai")
    Copy-DesktopSource "$PSScriptRoot\ai\prompt.md" "$stage\ai"
    foreach ($file in @('build.rs','Cargo.toml','Cargo.lock','tauri.conf.json')) { Copy-DesktopSource "$source\$file" $rust }
    Get-ChildItem -LiteralPath "$source\src" -File -Filter '*.rs' | ForEach-Object { Copy-DesktopSource $_.FullName "$rust\src" }
    foreach ($file in @('index.html','styles.css','voice-capture.js')) { Copy-DesktopSource "$web\$file" $dist }
    if (!(Test-Path -LiteralPath "$icons\icon.ico")) { New-DesktopIcon "$icons\icon.ico" }
    $tsc = Join-Path $DevRoot 'typescript\node_modules\typescript\bin\tsc'
    if (!(Test-Path -LiteralPath $tsc)) {
        Invoke-DesktopBuildStep 'npm.cmd' @('install','--prefix',"$DevRoot\typescript",'typescript@5.9.3','--ignore-scripts','--no-audit','--no-fund')
    }
    Invoke-DesktopBuildStep 'node.exe' @($tsc,'--target','ES2022','--strict','--noEmitOnError','--outDir',$dist,"$web\app.ts")
    $flags = @('--locked','--manifest-path',"$rust\Cargo.toml")
    $profile = 'debug'
    if ($Release) { $flags += '--release'; $profile = 'release' }
    $hostTriple = (rustc -vV | Select-String '^host: ').Line.Substring(6)
    $metadata = & cargo metadata --format-version 1 --filter-platform $hostTriple --locked --manifest-path "$rust\Cargo.toml"
    if ($LASTEXITCODE -ne 0) { throw 'SDK dependency metadata unavailable' }
    $packages = ($metadata | ConvertFrom-Json).packages
    $sdkPackage = $packages | Where-Object name -eq 'sc-telemetry-proto' | Select-Object -First 1
    # MSVC links the loader statically. GNU needs the DLL from the locked
    # dependency, even if Cargo reuses a cached build with a missing loader.
    $loader = $null
    if ($hostTriple -eq 'x86_64-pc-windows-gnu') {
        $webview = @($packages | Where-Object name -eq 'webview2-com-sys')
        if ($webview.Count -ne 1) { throw 'Cannot identify the x64 WebView2 loader dependency.' }
        $loader = Join-Path (Split-Path -Parent $webview[0].manifest_path) 'x64\WebView2Loader.dll'
        if (!(Test-Path -LiteralPath $loader -PathType Leaf)) { throw 'Missing x64 WebView2Loader.dll in the build dependencies.' }
    }
    # Generate the descriptor next to the staged manifest. The same file is
    # embedded by tests and the application regardless of Cargo's OUT_DIR.
    $schemas = Join-Path (Split-Path -Parent $sdkPackage.manifest_path) 'proto'
    $compiler = if ($env:PROTOC) { $env:PROTOC } else { 'protoc.exe' }
    Push-Location -LiteralPath $rust
    try {
        Invoke-DesktopBuildStep $compiler @("--proto_path=$schemas",'--include_imports','--descriptor_set_out=telemetry.pb','sc/game/telemetry/v1/api.proto')
        if (!(Test-Path -LiteralPath 'telemetry.pb' -PathType Leaf) -or !(Get-Item -LiteralPath 'telemetry.pb').Length) {
            throw 'The Star Citizen SDK telemetry descriptor was not generated.'
        }
    } finally { Pop-Location }
    if ($Test) { Invoke-DesktopBuildStep 'cargo' (@('test') + $flags) }
    if ($CatalogTests) { Invoke-DesktopBuildStep 'cargo' (@('test') + $flags + @('local_catalogues','--','--ignored')) }
    Invoke-DesktopBuildStep 'cargo' (@('build') + $flags)
    $exe = Join-Path $env:CARGO_TARGET_DIR "$profile\sc-flight-companion.exe"
    if ($loader) {
        Copy-DesktopSource $loader (Split-Path -Parent $exe)
        if ($BuildOnly) { Write-Verbose 'Keep WebView2Loader.dll beside the executable. Use -Destination to stage both files.' }
    }
    if ($BuildOnly) { Write-Output $exe; return }
    $app = if ($Destination) { [IO.Path]::GetFullPath($Destination) } else { Join-Path $root 'app' }
    $sdkDir = Join-Path $app 'licenses\starcitizen-sdk'
    $sdkRoot = [IO.Path]::GetFullPath((Join-Path (Split-Path -Parent $sdkPackage.manifest_path) '..\..'))
    [IO.Directory]::CreateDirectory($sdkDir) | Out-Null
    foreach ($file in @('LICENSE','NOTICE','THIRD_PARTY_LICENSES.md','THIRD_PARTY_NOTICES.txt')) {
        Copy-DesktopSource (Join-Path $sdkRoot $file) $sdkDir
    }
    Copy-DesktopSource (Join-Path $PSScriptRoot 'NOTICE.md') $app
    [IO.Directory]::CreateDirectory($app) | Out-Null
    if ($loader) { Copy-DesktopSource $loader $app }
    $tools = Join-Path $app 'tools'
    [void][IO.Directory]::CreateDirectory((Join-Path $tools 'extractor'))
    foreach ($file in @('build.py','localization.py','outfits.py','pilot.py','gallery.py','pose.py','requirements.txt','Build.ps1','Update.ps1','Options.ps1','Companion.ps1')) {
        Copy-DesktopSource (Join-Path $PSScriptRoot $file) $tools
    }
    Get-ChildItem -LiteralPath "$PSScriptRoot\extractor" -File | Where-Object Extension -In '.py','.sql','.cjs' |
        ForEach-Object { Copy-DesktopSource $_.FullName "$tools\extractor" }
    Copy-DesktopSource $exe $app
    Write-Output (Join-Path $app 'sc-flight-companion.exe')
    if ($Run) { & (Join-Path $PSScriptRoot 'Start.ps1') }
} finally {
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$previous[$key]) }
}
