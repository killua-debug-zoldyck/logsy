# The checks that build-package.ps1 makes, kept apart from the build steps so
# that Packaging.Tests.ps1 can test them without building anything, the
# package file names, and the native-command runner that build-package.ps1
# and tools/release/release.ps1 share.

Set-StrictMode -Version 3.0

<#
.SYNOPSIS
Returns the `version` of the `[package]` table of a Cargo manifest.
.DESCRIPTION
Throws when the table has no literal version, for example when it inherits
`version.workspace = true`: the packages must carry the version that Cargo
builds into logsy.exe, and this reader does not follow the workspace.
#>
function Get-CargoPackageVersion {
    param([Parameter(Mandatory)][string]$ManifestText)

    $inPackage = $false
    foreach ($line in $ManifestText -split "`r?`n") {
        $trimmed = $line.Trim()
        if ($trimmed -match '^\[') {
            $inPackage = $trimmed -eq '[package]'
            continue
        }
        if ($inPackage -and $trimmed -match '^version\s*=\s*"([^"]*)"') {
            return $Matches[1]
        }
    }
    throw 'The [package] table has no version = "..." line.'
}

<#
.SYNOPSIS
Returns the version unchanged if Windows Installer can use it as the
ProductVersion; throws otherwise.
.DESCRIPTION
Windows Installer compares only three numbers: major and minor at most 255,
build at most 65535. A pre-release part such as "-beta.1" would be dropped
silently, so two different builds could not be told apart: it is refused.
#>
function Assert-MsiVersion {
    param([Parameter(Mandatory)][AllowEmptyString()][string]$Version)

    if ($Version -notmatch '^(\d+)\.(\d+)\.(\d+)$') {
        throw "Version '$Version' is not three numbers, as Windows Installer needs."
    }
    $limits = @(255, 255, 65535)
    for ($part = 1; $part -le 3; $part++) {
        $limit = $limits[$part - 1]
        if ([long]$Matches[$part] -gt $limit) {
            throw "Version '$Version': part $part must be at most $limit."
        }
    }
    return $Version
}

<#
.SYNOPSIS
True if a program's bytes name VCRUNTIME140.dll, in any letter case.
.DESCRIPTION
The same search as crates/logsy-app/tests/ui/executable.rs. Logsy links the
C runtime statically (ADR 0001, requirement 10); a program that still imports
it does not start on a Windows without the Visual C++ redistributable.
#>
function Test-ImportsVcRuntime {
    param([Parameter(Mandatory)][AllowEmptyCollection()][byte[]]$Bytes)

    # Latin-1 maps every byte to one character, so the search cannot be
    # thrown off by bytes that are not text.
    $text = [System.Text.Encoding]::GetEncoding(28591).GetString($Bytes)
    return $text.IndexOf('vcruntime140.dll', [System.StringComparison]::OrdinalIgnoreCase) -ge 0
}

<#
.SYNOPSIS
Lists the differences between two sets of relative file paths, ignoring case
and order: "missing: <path>" for each expected path not in Actual, then
"extra: <path>" for each path in Actual not expected. Empty if they match.
#>
function Compare-FileSet {
    param(
        [Parameter(Mandatory)][string[]]$Expected,
        [Parameter(Mandatory)][string[]]$Actual
    )

    $actualSet = [System.Collections.Generic.HashSet[string]]::new([string[]]$Actual, [System.StringComparer]::OrdinalIgnoreCase)
    $expectedSet = [System.Collections.Generic.HashSet[string]]::new([string[]]$Expected, [System.StringComparer]::OrdinalIgnoreCase)
    $differences = @()
    $differences += $Expected | Where-Object { -not $actualSet.Contains($_) } | ForEach-Object { "missing: $_" }
    $differences += $Actual | Where-Object { -not $expectedSet.Contains($_) } | ForEach-Object { "extra: $_" }
    return $differences
}

<#
.SYNOPSIS
Returns the file name of a package: Portable for the zip, Msi for the
installer. The one place these names are made.
#>
function Get-PackageFileName {
    param(
        [Parameter(Mandatory)][string]$Version,
        [Parameter(Mandatory)][ValidateSet('Portable', 'Msi')][string]$Kind
    )

    switch ($Kind) {
        'Portable' { return "logsy-$Version-windows-x64-portable.zip" }
        'Msi' { return "logsy-$Version-windows-x64.msi" }
    }
}

<#
.SYNOPSIS
Returns what the built MSI lacks of Logsy's brand: the Add or Remove
Programs icon (the ARPPRODUCTICON property, naming a row of the Icon table)
and the two setup bitmaps (WiX's WixUI_Bmp_Banner and WixUI_Bmp_Dialog rows
of the Binary table). Empty when nothing is missing.
#>
function Find-MissingBranding {
    param(
        [Parameter(Mandatory)][hashtable]$Properties,
        [Parameter(Mandatory)][AllowEmptyCollection()][string[]]$IconNames,
        [Parameter(Mandatory)][AllowEmptyCollection()][string[]]$BinaryNames
    )

    $missing = @()
    $icon = $Properties['ARPPRODUCTICON']
    if (-not $icon) {
        $missing += 'no ARPPRODUCTICON property'
    } elseif ($IconNames -notcontains $icon) {
        $missing += "ARPPRODUCTICON names $icon, which is not in the Icon table"
    }
    foreach ($bitmap in 'WixUI_Bmp_Banner', 'WixUI_Bmp_Dialog') {
        if ($BinaryNames -notcontains $bitmap) { $missing += "no $bitmap bitmap" }
    }
    return $missing
}

<#
.SYNOPSIS
Runs a program with arguments and throws if its exit code is not 0.
#>
function Invoke-Native {
    param(
        [Parameter(Mandatory)][string]$Command,
        [string[]]$Arguments = @()
    )

    & $Command @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Command $($Arguments -join ' ') failed with exit code $LASTEXITCODE." }
}

Export-ModuleMember -Function Get-CargoPackageVersion, Assert-MsiVersion, Test-ImportsVcRuntime, Compare-FileSet, Get-PackageFileName, Find-MissingBranding, Invoke-Native
