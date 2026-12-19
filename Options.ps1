[CmdletBinding()]
param([Parameter(Mandatory)][ValidateSet('folder','auto','translations','original')][string]$Choice)
$ErrorActionPreference='Stop'
# The background host may inherit the module paths of another PowerShell edition.
# Resolve the Windows tools from this process without changing the user profile.
if ($PSVersionTable.PSEdition -eq 'Desktop') {
    Import-Module -Scope Local -Name "$PSHOME\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1"
    Import-Module -Scope Local -Name "$PSHOME\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1"
}
$base=Join-Path $env:LOCALAPPDATA 'SC Flight Companion'
[void][IO.Directory]::CreateDirectory($base)
$file=Join-Path $base 'catalog-options.json'
$options=[pscustomobject]@{root=$null;translations=$true}
if(Test-Path -LiteralPath $file){ $options=[IO.File]::ReadAllText($file) | ConvertFrom-Json }
switch($Choice){
    'folder' {
        Add-Type -AssemblyName System.Windows.Forms
        $picker=New-Object Windows.Forms.FolderBrowserDialog
        $picker.Description='StarCitizen  /  LIVE  /  PTU  /  HOTFIX'
        $picker.ShowNewFolderButton=$false
        if($picker.ShowDialog() -ne 'OK'){return}
        $path=$picker.SelectedPath
        function Test-GameFolder([string]$Folder) {
            (Test-Path -LiteralPath "$Folder\Data.p4k" -PathType Leaf) -and (Test-Path -LiteralPath "$Folder\build_manifest.id" -PathType Leaf)
        }
        if(Test-GameFolder $path){$path=Split-Path -Parent $path}
        if(!(Get-ChildItem -LiteralPath $path -Directory | Where-Object { Test-GameFolder $_.FullName } | Select-Object -First 1)){
            throw 'Missing game archive'
        }
        $options.root=$path
    }
    'auto' {$options.root=$null}
    'translations' {$options.translations=$true}
    'original' {$options.translations=$false}
}
$temp=$file+'.new'
[IO.File]::WriteAllText($temp,($options | ConvertTo-Json),[Text.UTF8Encoding]::new($false))
if([IO.File]::Exists($file)){[IO.File]::Replace($temp,$file,$file+'.old')}else{[IO.File]::Move($temp,$file)}
