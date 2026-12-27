<#
.SYNOPSIS
Opt-in UI baseline: starts the release window on a log-gen dataset,
drives it through a fixed workload, and records frames, CPU and memory with
the hardware.

.DESCRIPTION
Never run by cargo test or CI: it needs a display. Figures are indicative
for this one machine; close other programs first and keep the display on.
The dataset is written to a new folder under target\ and deleted at the end.
Each run starts the drive_window example with a temporary LOCALAPPDATA and
APPDATA, so no real Logsy folder is read or written.

The workload, in seconds after the first frame: 4-14 idle with the file
still; 15-25 scrolling, one wheel notch a frame (drive_window `scroll`);
26-36 following while this script appends lines at a fixed rate (`watch`,
which asks for no frame itself); then 50 keys, Page Down and Page Up in
turn (`latency`).

Measured: the time from the start of the process to the first frame;
frame intervals p50/p95/p99; process CPU in each phase, from its processor
time; private bytes and working set at each phase's end and at their peak;
and the time from a key reaching egui to the end of drawing its frame,
which leaves out Windows' input queue and the way to the screen.

Not measured: Rust heap and allocations per frame, which need a counting
global allocator, that is unsafe code or a new dependency.

While it runs, the script asks Windows to keep the display on (for itself
only, until it ends). A run is marked invalid when the session was locked at
any sample (the input desktop cannot be opened), or when scrolling, which
asks for every frame, did not
reach two thirds of the refresh rate at its median: the display was off,
the window hidden, or the process throttled. Throttling as such (EcoQoS)
cannot be read without Win32 calls and is not detected directly.

.EXAMPLE
pwsh benchmarks\scenarios\run-ui-baseline.ps1
pwsh benchmarks\scenarios\run-ui-baseline.ps1 -Size 1G -Runs 3 -LinesPerSecond 10000
pwsh benchmarks\scenarios\run-ui-baseline.ps1 -Workload Pacing -NoVsync

-Workload Pacing is longer: 60 s idle with the file still; 60 s
with the tab paused at the start while lines are appended at
-LinesPerSecond (10,000 by default for it), out of view; 20 s appending
at that rate while a search of many matches runs; then
10 s of scrolling. -NoVsync opens the window without waiting for the
display, so that only Logsy's own pacing caps the frames.
#>
[CmdletBinding()]
param(
    [ValidatePattern('^\d+[KMG]?$')] [string] $Size = '256M',
    [ValidateRange(1, 20)] [int] $Runs = 3,
    [ValidateRange(0, 100000)] [int] $LinesPerSecond = 0,
    [ValidateSet('Baseline', 'Pacing')] [string] $Workload = 'Baseline',
    [switch] $NoVsync
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$dataFolder = Join-Path $root "target\bench-data-ui-$stamp"
$resultFolder = Join-Path $root 'target\bench-results'
$resultFile = Join-Path $resultFolder "ui-$($Workload.ToLowerInvariant())-$stamp.txt"
$dataset = Join-Path $dataFolder 'app.log'
$driver = Join-Path $root 'target\release\examples\drive_window.exe'
$logGen = Join-Path $root 'target\release\log-gen.exe'

# Each phase: from and to, in milliseconds after the first frame, and
# whether lines are appended in it.
if ($Workload -eq 'Baseline') {
    if ($LinesPerSecond -eq 0) { $LinesPerSecond = 1000 }
    $phases = [ordered]@{
        idle   = @(4000, 14000, $false)
        scroll = @(15000, 25000, $false)
        follow = @(26000, 36000, $true)
    }
    $script = @(
        '4000 mark idle-start',
        '14000 mark idle-end',
        '14500 key Home',
        '15000 scroll 10000',
        '25500 key End',
        '26000 watch 10000',
        '36500 mark follow-end',
        '37000 latency 50',
        '42000 close'
    )
    $described = "idle 10 s, scroll 10 s, follow 10 s at $LinesPerSecond lines/s, 50 keys"
} else {
    if ($LinesPerSecond -eq 0) { $LinesPerSecond = 10000 }
    $phases = [ordered]@{
        idle   = @(4000, 64000, $false)
        paused = @(65000, 125000, $true)
        busy   = @(127000, 147000, $true)
        scroll = @(149000, 159000, $false)
    }
    $script = @(
        '4000 mark idle-start',
        '64000 mark idle-end',
        '64500 key Home',
        '65000 mark paused-start',
        '125000 mark paused-end',
        '125500 key End',
        '126000 key F ctrl',
        '126300 text INFO',
        '126500 key Enter',
        '127000 watch 20000',
        '147000 mark busy-end',
        '148000 key Escape',
        '149000 scroll 10000',
        '160000 close'
    )
    $described = "idle 60 s; paused 60 s while appending $LinesPerSecond lines/s; 20 s appending at that rate while a search of many matches runs; scroll 10 s"
}

function Get-Bytes([string] $text) {
    $units = @{ K = 1KB; M = 1MB; G = 1GB }
    if ($text -match '^(\d+)([KMG])$') { return [long] $Matches[1] * $units[$Matches[2]] }
    return [long] $text
}

function Write-Result([string] $text) {
    Write-Output $text
    Add-Content -Path $resultFile -Value $text -Encoding utf8
}

# No user or machine name is recorded.
function Write-Machine {
    $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
    $system = Get-CimInstance Win32_OperatingSystem
    $memory = (Get-CimInstance Win32_PhysicalMemory | Measure-Object Capacity -Sum).Sum / 1GB
    $video = Get-CimInstance Win32_VideoController | Select-Object -First 1
    $battery = Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1
    Write-Result '=== machine (figures are indicative, single machine)'
    Write-Result "cpu=$($cpu.Name.Trim()) cores=$($cpu.NumberOfCores) threads=$($cpu.NumberOfLogicalProcessors)"
    Write-Result "memory_gib=$memory"
    Write-Result "gpu=$($video.Name) driver=$($video.DriverVersion)"
    Write-Result "display=$($video.CurrentHorizontalResolution)x$($video.CurrentVerticalResolution) refresh_hz=$($video.CurrentRefreshRate)"
    Write-Result "os=$($system.Caption) $($system.Version)"
    Write-Result "power_plan=$((powercfg /getactivescheme) -replace '^.*\((.*)\)$', '$1')"
    Write-Result "on_battery=$(if ($battery) { $battery.BatteryStatus -eq 1 } else { 'no battery' })"
    Write-Result "rustc=$(rustc --version)"
    Write-Result "commit=$(git -C $root rev-parse HEAD)"
}

Add-Type -Namespace LogsyBench -Name Session -MemberDefinition @'
[DllImport("user32.dll")] static extern IntPtr OpenInputDesktop(uint flags, bool inherit, uint access);
[DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr desktop);
[DllImport("kernel32.dll")] public static extern uint SetThreadExecutionState(uint flags);
// The input desktop is the secure one, which cannot be opened, while the
// session is locked. DESKTOP_SWITCHDESKTOP is enough to ask.
public static bool IsLocked() {
    IntPtr desktop = OpenInputDesktop(0, false, 0x0100);
    if (desktop == IntPtr.Zero) { return true; }
    CloseDesktop(desktop);
    return false;
}
'@
# ES_CONTINUOUS, ES_DISPLAY_REQUIRED and ES_SYSTEM_REQUIRED; ES_CONTINUOUS
# alone gives it back.
$keepDisplayOn = [uint32] 2147483651
$letDisplayOff = [uint32] 2147483648

function Get-Sample([System.Diagnostics.Process] $process) {
    $process.Refresh()
    [pscustomobject]@{
        Cpu     = $process.TotalProcessorTime.TotalMilliseconds
        Private = $process.PrivateMemorySize64
        Working = $process.WorkingSet64
        Locked  = [LogsyBench.Session]::IsLocked()
    }
}

function Invoke-Run([int] $number, [string] $scriptFile, [int] $refresh) {
    $runHome = Join-Path $dataFolder "home-$number"
    New-Item -ItemType Directory -Path "$runHome\Local", "$runHome\Roaming" | Out-Null
    $out = Join-Path $dataFolder "out-$number.txt"
    $start = [System.Diagnostics.ProcessStartInfo]::new($driver)
    if ($NoVsync) { $start.ArgumentList.Add('--no-vsync') }
    $start.ArgumentList.Add($scriptFile)
    $start.ArgumentList.Add($dataset)
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.EnvironmentVariables['LOCALAPPDATA'] = "$runHome\Local"
    $start.EnvironmentVariables['APPDATA'] = "$runHome\Roaming"
    $launched = [System.Diagnostics.Stopwatch]::StartNew()
    $process = [System.Diagnostics.Process]::Start($start)
    $lines = [System.Collections.Generic.List[string]]::new()
    $reading = $process.StandardOutput.ReadLineAsync()
    try {
        # The first frame starts the workload's clock.
        while (-not ($lines -match '^first frame')) {
            if ($reading.Wait(30000)) {
                if ($null -eq $reading.Result) { throw 'the window ended before its first frame' }
                $lines.Add($reading.Result)
                $reading = $process.StandardOutput.ReadLineAsync()
            } else { throw 'no first frame within 30 s' }
        }
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        $samples = @{}
        $peakPrivate = 0; $peakWorking = 0; $locked = $false
        $append = [System.IO.FileStream]::new($dataset, 'Append', 'Write', 'ReadWrite')
        $writer = [System.IO.StreamWriter]::new($append)
        $appended = 0
        $appendedBefore = 0
        $lastAppending = $null
        $marks = @($phases.Values | ForEach-Object { $_[0], $_[1] } | Sort-Object -Unique)
        $next = 0
        while (-not $process.HasExited) {
            $at = $clock.ElapsedMilliseconds
            $sample = Get-Sample $process
            $peakPrivate = [Math]::Max($peakPrivate, $sample.Private)
            $peakWorking = [Math]::Max($peakWorking, $sample.Working)
            $locked = $locked -or $sample.Locked
            if ($next -lt $marks.Count -and $at -ge $marks[$next]) {
                $samples[$marks[$next]] = $sample
                $next++
            }
            $appending = @($phases.Values | Where-Object { $_[2] -and $at -ge $_[0] -and $at -lt $_[1] }) | Select-Object -First 1
            if ($appending) {
                $phaseAppended = [long](($at - $appending[0]) * $LinesPerSecond / 1000)
                $due = $appendedBefore + $phaseAppended
                while ($appended -lt $due) {
                    $writer.WriteLine("2026-03-01T09:15:00.000Z INFO bench appended line $appended")
                    $appended++
                }
                $writer.Flush()
                $lastAppending = $appending
            } elseif ($lastAppending) {
                $appendedBefore = $appended
                $lastAppending = $null
            }
            while ($reading.IsCompleted) {
                if ($null -eq $reading.Result) { break }
                $lines.Add($reading.Result)
                $reading = $process.StandardOutput.ReadLineAsync()
            }
            Start-Sleep -Milliseconds 20
        }
        $writer.Dispose()
        $process.WaitForExit()
        while ($null -ne ($line = $process.StandardOutput.ReadLine())) { $lines.Add($line) }

        Write-Result "=== run $number"
        $lines | Where-Object { $_ -match '^(first frame|between frames|watched frames|key to drawn frame|idle-end|follow-end|paused-end|busy-end)' } |
            ForEach-Object { Write-Result $_ }
        foreach ($name in $phases.Keys) {
            $from, $to, $null = $phases[$name]
            if ($samples.ContainsKey($from) -and $samples.ContainsKey($to)) {
                $cpu = 100 * ($samples[$to].Cpu - $samples[$from].Cpu) / ($to - $from)
                Write-Result ('{0}_cpu_percent_of_one_core={1:N1}' -f $name, $cpu)
                Write-Result ('{0}_private_mib_at_end={1:N1}' -f $name, ($samples[$to].Private / 1MB))
            }
        }
        Write-Result "lines_appended=$appended"
        Write-Result ('peak_private_mib={0:N1}' -f ($peakPrivate / 1MB))
        Write-Result ('peak_working_set_mib={0:N1}' -f ($peakWorking / 1MB))
        Write-Result "session_locked=$locked"
        $scrolled = $lines | Where-Object { $_ -match '^between frames: .* p50 ([\d.]+) ms' } | Select-Object -First 1
        $median = if ($scrolled -match 'p50 ([\d.]+) ms') { [double] $Matches[1] } else { [double]::PositiveInfinity }
        $paced = $refresh -le 0 -or $median -le (1500.0 / $refresh)
        $valid = -not $locked -and $paced
        Write-Result "valid=$valid$(if (-not $paced) { ' (scrolling below two thirds of the refresh rate)' })$(if ($locked) { ' (session locked)' })"
    }
    finally {
        if (-not $process.HasExited) { $process.Kill() }
        $process.Dispose()
    }
}

$needed = 2 * (Get-Bytes $Size)
$free = (Get-PSDrive (Split-Path $root -Qualifier).TrimEnd(':')).Free
if ($free -lt $needed) { throw "needs $needed free bytes (twice the dataset), found $free" }

cargo build --release --locked --manifest-path (Join-Path $root 'Cargo.toml') -p log-gen -p logsy-app --example drive_window
if ($LASTEXITCODE -ne 0) { throw 'the release build failed' }

New-Item -ItemType Directory -Force $resultFolder | Out-Null
New-Item -ItemType Directory $dataFolder | Out-Null
[void][LogsyBench.Session]::SetThreadExecutionState($keepDisplayOn)
try {
    Write-Machine
    $refresh = [int](Get-CimInstance Win32_VideoController | Select-Object -First 1).CurrentRefreshRate
    Write-Result "=== dataset (log-gen file --size $Size, default options; in the cache after it is written)"
    & $logGen file $dataset --size $Size | ForEach-Object { Write-Result $_ }
    if ($LASTEXITCODE -ne 0) { throw 'log-gen failed' }
    Write-Result "=== workload ${Workload}: $described; vsync $(if ($NoVsync) { 'off' } else { 'on' })"
    $scriptFile = Join-Path $dataFolder 'workload.txt'
    Set-Content -Path $scriptFile -Value $script
    foreach ($number in 1..$Runs) { Invoke-Run $number $scriptFile $refresh }
}
finally {
    [void][LogsyBench.Session]::SetThreadExecutionState($letDisplayOff)
    Remove-Item -Recurse -Force $dataFolder -ErrorAction SilentlyContinue
}
Write-Output "results: $resultFile"
