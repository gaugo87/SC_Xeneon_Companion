[CmdletBinding()]
param([string]$Output, [string]$DevRoot, [string]$Python = 'python.exe', [string]$RuntimeCache)
$ErrorActionPreference='Stop'
$root=Join-Path $env:LOCALAPPDATA 'SC Flight Companion'
if (!$Output) { $Output=Join-Path $root 'packages' }
$Output=[IO.Path]::GetFullPath($Output)
[void][IO.Directory]::CreateDirectory($Output)
$package=Join-Path $root ('package-'+[Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($package)
$previous=$env:CARGO_ENCODED_RUSTFLAGS
try {
    $env:CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$env:USERPROFILE=build"
    $stage=Join-Path $package 'app'
    & "$PSScriptRoot\Desktop.ps1" -Release -DevRoot $DevRoot -Destination $stage
    $runtimeArgs = @('-B', "$PSScriptRoot\installer\prepare_runtime.py", $stage)
    if ($RuntimeCache) { $runtimeArgs += @('--cache', $RuntimeCache) }
    & $Python @runtimeArgs
    if ($LASTEXITCODE -ne 0) { throw 'Private runtime preparation failed' }
    & "$PSScriptRoot\installer\Test-Runtime.ps1" -Stage $stage
    $version=(Get-Item -LiteralPath "$stage\sc-flight-companion.exe").VersionInfo.ProductVersion
    if($version -notmatch '^\d+\.\d+\.\d+$'){throw 'Invalid application version'}
    $file=Join-Path $Output "SC-Xeneon-Companion-Setup-$version.exe"
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($stage,"$package\app.zip")
    $attributes="[assembly: System.Reflection.AssemblyVersion(""$version"")] [assembly: System.Reflection.AssemblyInformationalVersion(""$version"")]"
    [IO.File]::WriteAllText("$package\Version.cs",$attributes)
    $compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
    & $compiler /nologo /target:exe /main:UpgradeTests /platform:x64 /optimize+ /codepage:65001 /reference:System.IO.Compression.dll /reference:System.Windows.Forms.dll /reference:Microsoft.CSharp.dll "/out:$package\UpgradeTests.exe" "$PSScriptRoot\installer\Setup.cs" "$PSScriptRoot\installer\UpgradeTests.cs" "$package\Version.cs"
    if ($LASTEXITCODE -ne 0) { throw 'Upgrade test compilation failed' }
    & "$package\UpgradeTests.exe"
    if ($LASTEXITCODE -ne 0) { throw 'Installer upgrade tests failed' }
    & $compiler /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 /reference:System.IO.Compression.dll /reference:System.Windows.Forms.dll /reference:Microsoft.CSharp.dll "/resource:$package\app.zip,Payload" "/out:$file" "$PSScriptRoot\installer\Setup.cs" "$package\Version.cs"
    if($LASTEXITCODE -ne 0){throw 'Installer compilation failed'}
    $check=Start-Process -FilePath $file -ArgumentList '/verify' -WindowStyle Hidden -Wait -PassThru
    if ($check.ExitCode -ne 0){throw 'Package verification failed'}
    Get-FileHash -LiteralPath $file -Algorithm SHA256
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS=$previous
    $parent=[IO.Path]::GetFullPath((Split-Path -Parent $package))
    if($parent -eq [IO.Path]::GetFullPath($root) -and (Split-Path -Leaf $package) -match '^package-[0-9a-f]{32}$'){
        Remove-Item -LiteralPath $package -Recurse -Force
    }
}
