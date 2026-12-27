<#
.SYNOPSIS
Opt-in engine baseline: generates a log-gen dataset, runs the
logsy-bench workloads on it, and records the results with the hardware.

.DESCRIPTION
Never run by cargo test or CI. Figures are indicative for this one machine:
close other programs first. The dataset is written to a new folder under
target\ and deleted at the end. The peak working set is exact for each
logsy-bench process: the process waits (--hold) while this script reads the
high-water mark Windows keeps for it. It covers every run of that process,
the 1 MiB cache-warming buffer included.

.EXAMPLE
pwsh benchmarks\scenarios\run-engine-baseline.ps1
pwsh benchmarks\scenarios\run-engine-baseline.ps1 -Size 10G -Runs 3
#>
[CmdletBinding()]
param(
    [ValidatePattern('^\d+[KMG]?$')] [string] $Size = '1G',
    [ValidateRange(1, 1000)] [int] $Runs = 5
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$dataFolder = Join-Path $root "target\bench-data-$stamp"
$resultFolder = Join-Path $root 'target\bench-results'
$resultFile = Join-Path $resultFolder "engine-$stamp.txt"
$dataset = Join-Path $dataFolder 'app.log'
$bench = Join-Path $root 'target\release\logsy-bench.exe'
$logGen = Join-Path $root 'target\release\log-gen.exe'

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
    $letter = (Split-Path $root -Qualifier).TrimEnd(':')
    $disk = Get-Partition -DriveLetter $letter | Get-Disk
    Write-Result '=== machine (figures are indicative, single machine)'
    Write-Result "cpu=$($cpu.Name.Trim()) cores=$($cpu.NumberOfCores) threads=$($cpu.NumberOfLogicalProcessors)"
    Write-Result "memory_gib=$memory"
    Write-Result "disk=$($disk.FriendlyName) bus=$($disk.BusType) filesystem=$((Get-Volume -DriveLetter $letter).FileSystem)"
    Write-Result "os=$($system.Caption) $($system.Version)"
    Write-Result "power_plan=$((powercfg /getactivescheme) -replace '^.*\((.*)\)$', '$1')"
    Write-Result "rustc=$(rustc --version)"
    Write-Result "commit=$(git -C $root rev-parse HEAD)"
}

function Invoke-Workload([string] $title, [string[]] $arguments) {
    $start = [System.Diagnostics.ProcessStartInfo]::new($bench)
    foreach ($argument in $arguments + @('--runs', "$Runs", '--hold')) { $start.ArgumentList.Add($argument) }
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $process = [System.Diagnostics.Process]::Start($start)
    try {
        Write-Result "=== $title"
        while ($null -ne ($line = $process.StandardOutput.ReadLine()) -and $line -ne 'holding') {
            Write-Result $line
        }
        if ($line -eq 'holding') {
            $process.Refresh()
            Write-Result ('peak_working_set_mib={0:N1}' -f ($process.PeakWorkingSet64 / 1MB))
            $process.StandardInput.WriteLine()
        }
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) { throw "$title failed with exit code $($process.ExitCode)" }
    }
    finally {
        if (-not $process.HasExited) { $process.Kill() }
        $process.Dispose()
    }
}

$needed = 2 * (Get-Bytes $Size)
$free = (Get-PSDrive (Split-Path $root -Qualifier).TrimEnd(':')).Free
if ($free -lt $needed) { throw "needs $needed free bytes (twice the dataset), found $free" }

cargo build --release --locked --manifest-path (Join-Path $root 'Cargo.toml') -p logsy-bench -p log-gen
if ($LASTEXITCODE -ne 0) { throw 'the release build failed' }

New-Item -ItemType Directory -Force $resultFolder | Out-Null
New-Item -ItemType Directory $dataFolder | Out-Null
try {
    Write-Machine
    Write-Result "=== dataset (log-gen file --size $Size, default options)"
    & $logGen file $dataset --size $Size | ForEach-Object { Write-Result $_ }
    if ($LASTEXITCODE -ne 0) { throw 'log-gen failed' }

    foreach ($cache in 'warm', 'cold') {
        Invoke-Workload "index $cache" @('index', $dataset, '--cache', $cache)
        Invoke-Workload "literal, rare, $cache" @('search', $dataset, '--literal', 'no such text', '--cache', $cache)
    }
    Invoke-Workload 'literal, every line' @('search', $dataset, '--literal', 'ProcessingTime=')
    Invoke-Workload 'literal, ignore case' @('search', $dataset, '--literal', 'error', '--ignore-case')
    Invoke-Workload 'regex, dense' @('search', $dataset, '--regex', 'ProcessingTime=\d{4}ms')
    Invoke-Workload 'regex, anchored alternation' @('search', $dataset, '--regex', '^\S+ \S+ (ERROR|FATAL)\b')

    # Checkpoint interval: index memory against go-to-line time.
    foreach ($interval in 256, 512, 1024, 2048, 4096) {
        Invoke-Workload "interval $interval index" @('index', $dataset, '--interval', "$interval")
        Invoke-Workload "interval $interval goto warm" @('goto', $dataset, '--interval', "$interval")
        Invoke-Workload "interval $interval goto cold" @('goto', $dataset, '--interval', "$interval", '--cache', 'cold')
    }

    # Provisional constants that are cheap to measure. No default changes here.
    foreach ($length in 64KB, 256KB, 1MB, 4MB) {
        Invoke-Workload "index chunk $length" @('index', $dataset, '--chunk-len', "$length")
    }
    foreach ($length in 16KB, 64KB, 256KB, 1MB) {
        Invoke-Workload "search chunk $length" @('search', $dataset, '--literal', 'no such text', '--chunk-len', "$length")
    }
    foreach ($length in 4KB, 64KB, 1MB) {
        Invoke-Workload "maximum line length $length" @('search', $dataset, '--literal', 'no such text', '--max-line-len', "$length")
    }
    foreach ($limit in 64KB, 512KB, 2MB, 8MB) {
        Invoke-Workload "regex DFA limit $limit" @('search', $dataset, '--regex', '\b[A-Z]\w+ \w+ed\b', '--dfa-limit', "$limit")
    }
    foreach ($count in 1, 8, 32) {
        $patterns = 1..$count | ForEach-Object { '--literal'; "absent pattern $_" }
        Invoke-Workload "query of $count patterns" (@('search', $dataset) + $patterns)
    }
    foreach ($cap in 100000, 1000000) {
        Invoke-Workload "result cap $cap" @('search', $dataset, '--literal', 'ProcessingTime=', '--keep', "$cap")
    }
    foreach ($bins in 256, 1024, 4096) {
        Invoke-Workload "sketch bins $bins" @('aggregate', '--samples', '4000000', '--bins', "$bins")
    }
    foreach ($buckets in 256, 4096, 32768) {
        Invoke-Workload "time buckets $buckets" @('aggregate', '--samples', '4000000', '--buckets', "$buckets")
    }
    foreach ($accuracy in '0.001', '0.01', '0.05') {
        Invoke-Workload "quantile accuracy $accuracy" @('aggregate', '--samples', '4000000', '--accuracy', $accuracy)
    }
    foreach ($buffer in 1000, 10000, 100000) {
        Invoke-Workload "merge buffer $buffer" @('merge', '--events', '4000000', '--buffer', "$buffer")
    }
}
finally {
    Remove-Item -Recurse -Force $dataFolder
}
Write-Output "results: $resultFile"
