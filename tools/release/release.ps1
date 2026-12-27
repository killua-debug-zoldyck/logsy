#Requires -Version 7
<#
.SYNOPSIS
Builds a Logsy release from a clean checkout of a release tag.

.DESCRIPTION
The one way a release is built, locally and in .github/workflows/release.yml:

    pwsh -File tools/release/release.ps1

It stops at the first failure. In order it:

1. checks that the work tree is clean (no modified or untracked file), that
   HEAD carries the tag v<version>, <version> being the one in
   crates/logsy-app/Cargo.toml, and that docs/release-notes/<version>.md
   exists;
2. runs the seven quality gates (CONTRIBUTING.md), with --locked;
3. builds the packages with tools/package/build-package.ps1;
4. checks that the tree is still clean;
5. writes to target\dist\<version>\:
       logsy-<version>-windows-x64-portable.zip
       logsy-<version>-windows-x64.msi
       THIRD-PARTY-NOTICES.txt
       SHA256SUMS.txt   (sha256sum format, covering the three files above)

Nothing is signed; docs/release-process.md describes the signing plan.
The script pushes nothing and publishes nothing: release.yml drafts the
GitHub release from these files.
#>
[CmdletBinding()]
param()

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Import-Module (Join-Path $root 'tools\package\Packaging.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'Release.psm1') -Force

function Assert-CleanTree {
    param([string]$When)
    $status = @(git -C $root status --porcelain --untracked-files=all)
    if ($LASTEXITCODE -ne 0) { throw 'git status failed.' }
    if ($status.Count -gt 0) {
        throw "The work tree is not clean $When`:`n$($status -join "`n")"
    }
}

# The seven quality gates of CONTRIBUTING.md, as cargo arguments. rustdoc
# runs with RUSTDOCFLAGS=-D warnings.
$gates = @(
    , @('fmt', '--all', '--', '--check')
    , @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings')
    , @('test', '--workspace', '--locked')
    , @('build', '--workspace', '--locked')
    , @('run', '--locked', '-p', 'arch-check', '--', 'tools/arch-check/allowed-dependencies.txt')
    , @('run', '--locked', '-p', 'licence-check', '--', 'tools/licence-check/licence-policy.txt')
    , @('doc', '--workspace', '--no-deps', '--locked')
)

$version = Assert-MsiVersion -Version (Get-CargoPackageVersion -ManifestText (Get-Content -Raw (Join-Path $root 'crates\logsy-app\Cargo.toml')))
Assert-CleanTree -When 'before the release'
$tags = @(git -C $root tag --points-at HEAD)
if ($LASTEXITCODE -ne 0) { throw 'git tag failed.' }
$tag = Assert-ReleaseTag -Version $version -Tags $tags
# Checked before the gates so that a missing file fails in seconds, not after
# the build. release.yml puts this file at the top of the GitHub release.
$notes = Join-Path $root "docs\release-notes\$version.md"
if (-not (Test-Path -LiteralPath $notes -PathType Leaf)) { throw "The release notes $notes do not exist. Write them in the pull request that sets the version." }
$commit = (git -C $root rev-parse HEAD)
Write-Host "Releasing Logsy $version from $tag ($commit)"

Push-Location $root
$previousDocFlags = $env:RUSTDOCFLAGS
try {
    foreach ($gate in $gates) {
        Write-Host "`n== cargo $($gate -join ' ')"
        $env:RUSTDOCFLAGS = if ($gate[0] -eq 'doc') { '-D warnings' } else { $previousDocFlags }
        Invoke-Native cargo $gate
    }
} finally {
    $env:RUSTDOCFLAGS = $previousDocFlags
    Pop-Location
}

$packageDirectory = Join-Path $root 'target\package'
& (Join-Path $root 'tools\package\build-package.ps1') -OutputDirectory $packageDirectory
Assert-CleanTree -When 'after the build'

$dist = Join-Path $root "target\dist\$version"
$artifacts = @(
    (Join-Path $packageDirectory (Get-PackageFileName -Version $version -Kind Portable)),
    (Join-Path $packageDirectory (Get-PackageFileName -Version $version -Kind Msi)),
    (Join-Path $root 'THIRD-PARTY-NOTICES.txt')
)
$sums = Join-Path $dist 'SHA256SUMS.txt'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
foreach ($output in @($artifacts | ForEach-Object { Join-Path $dist (Split-Path $_ -Leaf) }) + $sums) {
    if (Test-Path -LiteralPath $output) { Remove-Item -LiteralPath $output -Force }
}
$entries = foreach ($artifact in $artifacts) {
    Copy-Item -LiteralPath $artifact -Destination $dist
    $copy = Join-Path $dist (Split-Path $artifact -Leaf)
    [pscustomobject]@{ Name = Split-Path $copy -Leaf; Hash = (Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash }
}
[System.IO.File]::WriteAllText($sums, (Format-Sha256Sums -Entries @($entries)), [System.Text.UTF8Encoding]::new($false))

Write-Host "`nRelease $tag in $dist (unsigned):"
Get-Content -LiteralPath $sums | ForEach-Object { Write-Host $_ }
