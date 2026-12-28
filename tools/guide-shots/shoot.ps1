<#
.SYNOPSIS
Takes the user guide's pictures of the real Logsy window.

.DESCRIPTION
Run by hand on a developer machine with a display; neither cargo test nor CI
runs it. It builds the release drive_window example, copies the sample logs
into target\guide-shots\logs, and starts the window with a temporary
LOCALAPPDATA and APPDATA, so your own settings and recent files are neither
used nor changed. The window acts from scripts\<Name>.txt, in which {work}
stands for target\guide-shots, and writes its pictures to
target\guide-shots\out. annotate.py then crops and rings them.

-Writer makes a log change while the window runs, for the Follow pictures:
grow appends a line of payments.log every 250 ms to live\payments.log;
truncate cuts that file short after 2.5 s and deletes it 4 s later.

.EXAMPLE
pwsh tools\guide-shots\shoot.ps1 open-logs
pwsh tools\guide-shots\shoot.ps1 follow-grow -Files live\payments.log -Writer grow
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Name,
    # Files to open, relative to target\guide-shots.
    [string[]] $Files = @(),
    [ValidateSet('none', 'grow', 'truncate')] [string] $Writer = 'none'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# From another shell the list can arrive as one comma-separated string.
$Files = @($Files | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$work = Join-Path $root 'target\guide-shots'
$samples = Join-Path $root 'docs\user-guide\samples'

cargo build --release --locked -p logsy-app --example drive_window | Out-Host
if ($LASTEXITCODE) { throw 'the drive_window example did not build' }

foreach ($folder in 'logs', 'live', 'out') {
    New-Item -ItemType Directory -Force -Path (Join-Path $work $folder) | Out-Null
}
Copy-Item -Path (Join-Path $samples '*.log') -Destination (Join-Path $work 'logs') -Force
$profile = Join-Path $work "profile-$Name"
Remove-Item -LiteralPath $profile -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Path "$profile\Local", "$profile\Roaming" | Out-Null

$script = Join-Path $work "$Name.txt"
(Get-Content -LiteralPath (Join-Path $PSScriptRoot "scripts\$Name.txt")) -replace '\{work\}', $work |
    Set-Content -LiteralPath $script

$live = Join-Path $work 'live\payments.log'
$payments = Get-Content -LiteralPath (Join-Path $samples 'payments.log')
$job = $null
switch ($Writer) {
    'grow' {
        $payments | Select-Object -First 40 | Set-Content -LiteralPath $live
        $job = Start-Job -ArgumentList $live, ($payments | Select-Object -Skip 40 -First 60) -ScriptBlock {
            param($file, $lines)
            foreach ($line in $lines) { Start-Sleep -Milliseconds 250; Add-Content -LiteralPath $file -Value $line }
        }
    }
    'truncate' {
        $payments | Select-Object -First 80 | Set-Content -LiteralPath $live
        $job = Start-Job -ArgumentList $live, (($payments | Select-Object -Skip 100 -First 6) -join "`n") -ScriptBlock {
            param($file, $text)
            Start-Sleep -Milliseconds 2500
            # Share the file as a program that writes logs would.
            $stream = [IO.File]::Open($file, 'Truncate', 'Write', [IO.FileShare]'ReadWrite, Delete')
            $bytes = [Text.Encoding]::UTF8.GetBytes("$text`n")
            $stream.Write($bytes, 0, $bytes.Length)
            $stream.Close()
            Start-Sleep -Milliseconds 4000
            Remove-Item -LiteralPath $file
        }
    }
}

$start = New-Object System.Diagnostics.ProcessStartInfo (Join-Path $root 'target\release\examples\drive_window.exe')
$start.Arguments = (@($script) + ($Files | ForEach-Object { Join-Path $work $_ }) | ForEach-Object { "`"$_`"" }) -join ' '
$start.UseShellExecute = $false
$start.EnvironmentVariables['LOCALAPPDATA'] = "$profile\Local"
$start.EnvironmentVariables['APPDATA'] = "$profile\Roaming"
$process = [System.Diagnostics.Process]::Start($start)
$process.WaitForExit()
if ($job) { Wait-Job $job | Out-Null; Receive-Job $job; Remove-Job $job }
Remove-Item -LiteralPath $profile -Recurse -Force
