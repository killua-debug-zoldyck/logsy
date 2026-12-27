#Requires -Version 7
<#
.SYNOPSIS
Builds Logsy's portable zip and per-user MSI and prints their SHA-256 hashes.

.DESCRIPTION
Run from any folder of a clean checkout:

    pwsh -File tools/package/build-package.ps1

It builds logsy.exe for x86_64-pc-windows-msvc with `cargo build --release
--locked`, stages the files of the packages in <OutputDirectory>\stage and
makes from that one folder:

    logsy-<version>-windows-x64-portable.zip
    logsy-<version>-windows-x64.msi   (needs the `wix` tool, WiX Toolset v5,
                                       and its WixToolset.UI.wixext extension)

The version is the one in crates/logsy-app/Cargo.toml. Nothing is signed.
The script needs no administrator rights and installs nothing.

.PARAMETER OutputDirectory
Where the packages go. Default: target\package. Only the script's own
outputs there (the stage folder and the two packages) are replaced.

.PARAMETER ZipOnly
Build the portable zip only, without the MSI and without needing `wix`.
#>
[CmdletBinding()]
param(
    [string]$OutputDirectory,
    [switch]$ZipOnly
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'Packaging.psm1') -Force

$target = 'x86_64-pc-windows-msvc'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root 'target\package' }

# The rows of a query on the MSI's database, each as an array of its
# columns' strings, read with the Windows Installer database API.
function Invoke-MsiQuery {
    param([string]$MsiPath, [string]$Sql, [int]$Columns)

    $installer = New-Object -ComObject WindowsInstaller.Installer
    $database = $installer.OpenDatabase($MsiPath, 0)
    $rows = [System.Collections.Generic.List[string[]]]::new()
    $view = $database.OpenView($Sql)
    [void]$view.Execute()
    for ($record = $view.Fetch(); $null -ne $record; $record = $view.Fetch()) {
        $rows.Add([string[]]@(foreach ($column in 1..$Columns) { $record.StringData($column) }))
    }
    [void]$view.Close()
    # The comma keeps the pipeline from unrolling the list.
    return , $rows
}

# The relative path of every file in the MSI's File table.
function Get-MsiFilePath {
    param([string]$MsiPath)

    # DefaultDir is "[target:]source", each part "short|long" or one name.
    $longName = { param([string]$Name) ($Name -split ':')[0] -split '\|' | Select-Object -Last 1 }

    $directories = @{}
    $directoryRows = Invoke-MsiQuery $MsiPath 'SELECT `Directory`, `Directory_Parent`, `DefaultDir` FROM `Directory`' 3
    foreach ($row in $directoryRows) {
        $directories[$row[0]] = @{ Parent = $row[1]; Name = & $longName $row[2] }
    }
    $fileRows = Invoke-MsiQuery $MsiPath 'SELECT `File`.`FileName`, `Component`.`Directory_` FROM `File`, `Component` WHERE `File`.`Component_` = `Component`.`Component`' 2
    foreach ($row in $fileRows) {
        $parts = @(& $longName $row[0])
        for ($directory = $row[1]; $directory -ne 'INSTALLFOLDER'; $directory = $directories[$directory].Parent) {
            if (-not $directory) { throw "File $($row[0]) is not below INSTALLFOLDER." }
            $parts = @($directories[$directory].Name) + $parts
        }
        $parts -join '\'
    }
}

# What the MSI lacks of the brand icon and setup bitmaps.
function Get-MsiMissingBranding {
    param([string]$MsiPath)

    $propertyRows = Invoke-MsiQuery $MsiPath "SELECT ``Property``, ``Value`` FROM ``Property`` WHERE ``Property`` = 'ARPPRODUCTICON'" 2
    $iconRows = Invoke-MsiQuery $MsiPath 'SELECT `Name` FROM `Icon`' 1
    $binaryRows = Invoke-MsiQuery $MsiPath 'SELECT `Name` FROM `Binary`' 1
    $properties = @{}
    foreach ($row in $propertyRows) { $properties[$row[0]] = $row[1] }
    $icons = @(foreach ($row in $iconRows) { $row[0] })
    $binaries = @(foreach ($row in $binaryRows) { $row[0] })
    Find-MissingBranding -Properties $properties -IconNames $icons -BinaryNames $binaries
}

$version = Assert-MsiVersion -Version (Get-CargoPackageVersion -ManifestText (Get-Content -Raw (Join-Path $root 'crates\logsy-app\Cargo.toml')))
Write-Host "Packaging Logsy $version for $target"

$wix = $null
if (-not $ZipOnly) {
    $wix = Get-Command wix -ErrorAction SilentlyContinue
    if (-not $wix) { throw 'The wix tool (WiX Toolset v5) is not on PATH. Install it with `dotnet tool install --global wix --version 5.0.2`, or pass -ZipOnly.' }
    # logsy.wxs is written for v5; v6 and later also need their licence accepted.
    $wixVersion = (& $wix.Source --version) -join ''
    if ($wixVersion -notmatch '^5\.') { throw "wix is version '$wixVersion'; logsy.wxs needs WiX Toolset v5." }
    $extensions = (& $wix.Source extension list -g) -join "`n"
    if ($extensions -notmatch 'WixToolset\.UI\.wixext 5\.') { throw 'The WiX UI extension is not installed. Install it with `wix extension add -g WixToolset.UI.wixext/5.0.2`.' }
}

Invoke-Native cargo @('build', '--release', '--locked', '-p', 'logsy-app', '--bin', 'logsy', '--target', $target, '--manifest-path', (Join-Path $root 'Cargo.toml'))
$exe = Join-Path $root "target\$target\release\logsy.exe"
if (Test-ImportsVcRuntime -Bytes ([System.IO.File]::ReadAllBytes($exe))) {
    throw "$exe imports VCRUNTIME140.dll: the C runtime is not linked statically (ADR 0001, requirement 10)."
}

# Each file of the packages: its path inside them, and where it comes from.
$files = [ordered]@{
    'logsy.exe'               = $exe
    'LICENSE'                 = Join-Path $root 'LICENSE'
    'README.md'               = Join-Path $root 'README.md'
    'THIRD-PARTY-NOTICES.txt' = Join-Path $root 'THIRD-PARTY-NOTICES.txt'
}
# The user guide with its pictures and sample logs, which Help > User guide
# opens from the user-guide folder beside logsy.exe.
$docs = Join-Path $root 'docs'
foreach ($section in 'user-guide', 'how-it-works') {
    foreach ($file in Get-ChildItem -LiteralPath (Join-Path $docs $section) -File -Recurse) {
        $relative = $file.FullName.Substring($docs.Length + 1)
        $files[$relative] = $file.FullName
    }
}

$stage = Join-Path $OutputDirectory 'stage'
$zip = Join-Path $OutputDirectory (Get-PackageFileName -Version $version -Kind Portable)
$msi = Join-Path $OutputDirectory (Get-PackageFileName -Version $version -Kind Msi)
foreach ($output in @($stage, $zip, $msi)) {
    if (Test-Path -LiteralPath $output) { Remove-Item -LiteralPath $output -Recurse -Force }
}
foreach ($entry in $files.GetEnumerator()) {
    $destination = Join-Path $stage $entry.Key
    New-Item -ItemType Directory -Force -Path (Split-Path $destination) | Out-Null
    Copy-Item -LiteralPath $entry.Value -Destination $destination
}

$packages = @()
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [System.IO.Compression.CompressionLevel]::Optimal, $false)
$packages += $zip

if ($wix) {
    $brand = Join-Path $root 'assets\brand'
    $wixArguments = @('build', (Join-Path $PSScriptRoot 'logsy.wxs'), '-arch', 'x64', '-pdbtype', 'none', '-ext', 'WixToolset.UI.wixext', '-d', "Version=$version", '-d', "StageDir=$stage", '-d', "BrandDir=$brand", '-o', $msi)
    Invoke-Native $wix.Source $wixArguments
    $differences = Compare-FileSet -Expected @($files.Keys) -Actual @(Get-MsiFilePath -MsiPath $msi)
    if ($differences) { throw "The MSI and the staged files differ: $($differences -join '; ')" }
    $missing = @(Get-MsiMissingBranding -MsiPath $msi)
    if ($missing) { throw "The MSI lacks its branding: $($missing -join '; ')" }
    $packages += $msi
}

Write-Host ''
Write-Host 'SHA-256'
foreach ($package in $packages) {
    Write-Host "$((Get-FileHash -LiteralPath $package -Algorithm SHA256).Hash.ToLowerInvariant())  $(Split-Path $package -Leaf)"
}
