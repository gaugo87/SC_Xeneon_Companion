[CmdletBinding()]
param(
    [Parameter(Mandatory)][version]$Current,
    [string]$DownloadDirectory,
    [string]$Release,
    [string]$Checksum,
    [switch]$VerifyOnly
)
$ErrorActionPreference='Stop'
# The background host may inherit the module paths of another PowerShell edition.
# Resolve the Windows tools from this process without changing the user profile.
if ($PSVersionTable.PSEdition -eq 'Desktop') {
    Import-Module -Scope Local -Name "$PSHOME\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1"
    Import-Module -Scope Local -Name "$PSHOME\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1"
}
if ($DownloadDirectory -or $Release -or $Checksum -or $VerifyOnly) {
    # Only the native updater supplies this temporary directory and GitHub digest.
    # Keep the verified file locked against writes and replacement until Setup exits.
    $stream=$null
    $launched=$false
    try {
        if ($Release -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+$' -or
            [version]$Release -le $Current -or $Checksum -notmatch '^[0-9a-f]{64}$') { exit 3 }
        $dir=[IO.DirectoryInfo]::new($DownloadDirectory)
        if ($dir.Name -notmatch '^scx-update-[a-zA-Z0-9_-]+$' -or
            $dir.Parent.FullName.TrimEnd('\') -ne [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') -or
            ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) { exit 3 }
        $path=[IO.Path]::Combine($dir.FullName,"SC-Xeneon-Companion-Setup-$Release.exe")
        if ([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint) { exit 3 }
        $stream=[IO.File]::Open($path,'Open','Read','Read')
        if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ne $Checksum) { exit 3 }
        $meta=[Diagnostics.FileVersionInfo]::GetVersionInfo($path)
        if ($meta.ProductName -cne 'SC Xeneon Companion Setup' -or $meta.ProductVersion -cne $Release) { exit 3 }
        if ($VerifyOnly) { exit 0 }
        if ([Diagnostics.Process]::GetProcessesByName('StarCitizen').Length) { exit 2 }
        $start=[Diagnostics.ProcessStartInfo]::new($path)
        $start.UseShellExecute=$false
        $start.WorkingDirectory=$dir.FullName
        $setup=[Diagnostics.Process]::Start($start)
        $launched=$true
        $setup.WaitForExit()
        exit $setup.ExitCode
    } finally {
        if ($stream) { $stream.Dispose() }
        # The companion may already have exited for the update. Never recurse here.
        if ($launched) {
            try { [IO.File]::Delete($path); [IO.Directory]::Delete($dir.FullName) } catch {}
        }
    }
}
Add-Type -AssemblyName System.Windows.Forms
$picker=New-Object Windows.Forms.OpenFileDialog
$picker.Filter='SC Xeneon Companion |SC-Xeneon-Companion-Setup-*.exe'
$picker.CheckFileExists=$true
$picker.Multiselect=$false
if ($picker.ShowDialog() -ne 'OK') { return }
$file=Get-Item -LiteralPath $picker.FileName
$meta=$file.VersionInfo
if($file.Name -notmatch '^SC-Xeneon-Companion-Setup-(\d+\.\d+\.\d+)\.exe$' -or
   $meta.ProductName -ne 'SC Xeneon Companion Setup' -or
   $meta.ProductVersion -ne $Matches[1] -or
   [version]$meta.ProductVersion -le $Current){throw 'Installer mismatch'}
$msg="Only run installers from a trusted source. Check the SHA-256 before continuing."+[Environment]::NewLine+
    $file.FullName+[Environment]::NewLine+(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
if([Windows.Forms.MessageBox]::Show($msg,'SC Xeneon Companion','OKCancel','Warning') -eq 'OK'){
    Start-Process -FilePath $file.FullName -WorkingDirectory $file.DirectoryName -WindowStyle Normal
}
