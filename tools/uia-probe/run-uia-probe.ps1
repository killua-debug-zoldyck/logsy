<#
.SYNOPSIS
UI Automation probe: reads what Logsy's window gives assistive
technology and checks it against expected-controls.txt.

.DESCRIPTION
Run by hand on a developer machine with a display; neither cargo test nor CI
runs it. It builds the release drive_window example, writes a small synthetic
log to a new folder under target\, and starts the window there with a
temporary LOCALAPPDATA and APPDATA. drive_window gives the window made-up keys
of its own (Ctrl + F, Ctrl + B); this script only reads the UI Automation tree
through System.Windows.Automation, which is part of Windows, and sends no
input. The folder is deleted at the end.

It shows what a screen reader can be told, not what one says: no screen
reader is started.

.EXAMPLE
pwsh tools\uia-probe\run-uia-probe.ps1
pwsh tools\uia-probe\run-uia-probe.ps1 -Dump
#>
[CmdletBinding()]
param(
    # Print every control of each state instead of only the mismatches.
    [switch] $Dump
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$work = Join-Path $root "target\uia-probe-$stamp"
$expectedFile = Join-Path $PSScriptRoot 'expected-controls.txt'

# When drive_window acts, in milliseconds after its first frame, and when
# this script reads the tree, in milliseconds after the process starts. The
# reads come well after each action, since the first frame takes a moment.
$actions = @(
    '5000 key F ctrl',
    '9000 key B ctrl',
    '14000 close'
)
$reads = [ordered]@{ start = 4000; search = 8000; bookmarks = 12000 }

function Read-Expected {
    Get-Content -LiteralPath $expectedFile |
        Where-Object { $_ -and -not $_.StartsWith('#') } |
        ForEach-Object {
            $state, $type, $name, $toggle = $_ -split '\s*\|\s*', 4
            [pscustomobject]@{ State = $state.Trim(); Type = $type.Trim(); Name = $name.Trim(); Toggle = if ($toggle) { $toggle.Trim() } else { $null } }
        }
}

function Get-Controls([System.Windows.Automation.AutomationElement] $window) {
    $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
    $found = [System.Collections.Generic.List[object]]::new()
    $pending = [System.Collections.Generic.Stack[object]]::new()
    $pending.Push($window)
    while ($pending.Count -gt 0) {
        $element = $pending.Pop()
        $current = $element.Current
        $toggle = $null
        $pattern = $null
        if ($element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref] $pattern)) {
            $toggle = "$($pattern.Current.ToggleState)".ToLowerInvariant()
        }
        $found.Add([pscustomobject]@{
                Type = ($current.ControlType.ProgrammaticName -replace '^ControlType\.', '')
                Name = $current.Name
                Toggle = $toggle
            })
        $child = $walker.GetFirstChild($element)
        while ($child) {
            $pending.Push($child)
            $child = $walker.GetNextSibling($child)
        }
    }
    $found
}

function Test-Name([string] $actual, [string] $expected) {
    if ($expected.EndsWith('*')) {
        return $actual.StartsWith($expected.TrimEnd('*'))
    }
    $actual -eq $expected
}

New-Item -ItemType Directory -Path $work | Out-Null
try {
    Push-Location $root
    cargo build --release --locked -p logsy-app --example drive_window | Out-Host
    if ($LASTEXITCODE -ne 0) { throw 'the build failed' }
    Pop-Location

    $log = Join-Path $work 'probe.log'
    $lines = 1..200 | ForEach-Object {
        '2026-03-01T09:{0:D2}:{1:D2}.000Z {2} probe line {3}' -f [int][Math]::Floor($_ / 60), ($_ % 60), (@('INFO', 'WARN', 'ERROR')[$_ % 3]), $_
    }
    Set-Content -LiteralPath $log -Value $lines
    $script = Join-Path $work 'actions.txt'
    Set-Content -LiteralPath $script -Value $actions
    New-Item -ItemType Directory -Path "$work\Local", "$work\Roaming" | Out-Null

    $start = New-Object System.Diagnostics.ProcessStartInfo (Join-Path $root 'target\release\examples\drive_window.exe')
    $start.Arguments = "`"$script`" `"$log`""
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.EnvironmentVariables['LOCALAPPDATA'] = "$work\Local"
    $start.EnvironmentVariables['APPDATA'] = "$work\Roaming"
    $process = [System.Diagnostics.Process]::Start($start)
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $byPid = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $process.Id)

    $seen = @{}
    foreach ($state in $reads.Keys) {
        $wait = $reads[$state] - $clock.ElapsedMilliseconds
        if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
        $window = [System.Windows.Automation.AutomationElement]::RootElement.FindFirst(
            [System.Windows.Automation.TreeScope]::Children, $byPid)
        if (-not $window) { throw "no window of process $($process.Id) in state $state" }
        $seen[$state] = @(Get-Controls $window)
    }
    $process.WaitForExit(30000) | Out-Null

    $failed = 0
    foreach ($want in Read-Expected) {
        $controls = $seen[$want.State]
        $hit = $controls | Where-Object { $_.Type -eq $want.Type -and (Test-Name $_.Name $want.Name) -and (-not $want.Toggle -or $_.Toggle -eq $want.Toggle) } | Select-Object -First 1
        if ($hit) {
            "found    $($want.State) | $($want.Type) | $($want.Name) $($want.Toggle)"
        } else {
            "MISSING  $($want.State) | $($want.Type) | $($want.Name) $($want.Toggle)"
            $failed++
        }
    }
    if ($Dump) {
        foreach ($state in $seen.Keys) {
            "--- ${state}: $($seen[$state].Count) controls"
            $seen[$state] | ForEach-Object { "  $($_.Type) | $($_.Name) | $($_.Toggle)" }
        }
    }
    $count = (Read-Expected | Measure-Object).Count
    "probe: $($count - $failed) of $count expected controls found"
    if ($failed -gt 0) { exit 1 }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
