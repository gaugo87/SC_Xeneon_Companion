[CmdletBinding()]
param([Parameter(Mandatory)][version]$Current)
$ErrorActionPreference='Stop'
# The background host may inherit the module paths of another PowerShell edition.
# Resolve the Windows tools from this process without changing the user profile.
if ($PSVersionTable.PSEdition -eq 'Desktop') {
    Import-Module -Scope Local -Name "$PSHOME\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1"
    Import-Module -Scope Local -Name "$PSHOME\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1"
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
