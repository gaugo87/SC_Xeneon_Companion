<#
.SYNOPSIS
Query the running local SC Xeneon Companion without activating a window.
.EXAMPLE
.\Companion.ps1 show mining Torite
.EXAMPLE
.\Companion.ps1 show routes Levski -To 'New Babbage' -Budget 500000 -Scu 64 -Expand
.EXAMPLE
.\Companion.ps1 read actor.vitals
.EXAMPLE
.\Companion.ps1 actions
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory,Position=0)]
    [ValidateSet('views','show','read','status','actions','action','inputs','tap','type','key','scroll')][string]$Operation,
    [Parameter(Position=1)][string]$Name = '',
    [Parameter(Position=2)][string]$Query = '',
    [string]$To = '',
    [string]$Ship = '',
    [string]$Category = '',
    [ValidateSet('Nyx','Pyro','Stanton')][string]$System,
    [ValidateSet('Civilian','Military','Industrial','Stealth','Competition')][string]$Class,
    [ValidateSet('A','B','C','D')][string]$Grade,
    [switch]$Shops,
    [Nullable[uint64]]$Budget,
    [Nullable[uint32]]$Scu,
    [switch]$Expand,
    [switch]$Buy,
    [string]$ConfirmAction = '',
    [switch]$Json
)
$ErrorActionPreference = 'Stop'
$session = [Diagnostics.Process]::GetCurrentProcess().SessionId
$running = @(Get-Process -Name 'sc-flight-companion' -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session)
if ($running.Count -ne 1) { throw 'Start SC Xeneon Companion in this session first.' }
if ($Operation -eq 'show') { $Name = $Name.ToLowerInvariant() }
$request = @{
    op=$Operation.ToLowerInvariant();name=$Name;query=$Query;to=$To;ship=$Ship
    system=[string]$System;category=$Category;family=[string]$Class;grade=[string]$Grade;shops=$Shops.IsPresent
    expand=$Expand.IsPresent;buy=$Buy.IsPresent;confirm=$ConfirmAction;budget=$Budget;scu=$Scu
} | ConvertTo-Json -Compress
$pipe = [IO.Pipes.NamedPipeClientStream]::new('.', "SCXeneon.$($running[0].Id)",
    [IO.Pipes.PipeDirection]::InOut, [IO.Pipes.PipeOptions]::Asynchronous,
    [Security.Principal.TokenImpersonationLevel]::Identification)
try {
    $pipe.Connect(3000)
    $utf8 = [Text.UTF8Encoding]::new($false)
    $bytes = $utf8.GetBytes($request + [Environment]::NewLine)
    $pipe.Write($bytes,0,$bytes.Length)
    $reader = [IO.StreamReader]::new($pipe,$utf8)
    $line = $reader.ReadLineAsync()
    $timeoutMs = if ($Operation -eq 'show') { 20000 } else { 9000 }
    if (!$line.Wait($timeoutMs)) { throw 'No response. An action may have been sent. Do not retry automatically.' }
    if (!$line.Result) { throw 'Companion disconnected.' }
    $reply = ConvertFrom-Json -InputObject $line.Result
    if (!$reply.ok) { throw $reply.error }
    if ($Json) { $line.Result } else { $reply.data }
} finally {
    $pipe.Dispose()
}
