# The checks that release.ps1 makes, kept apart from the release steps so
# that Release.Tests.ps1 can test them without building anything.

Set-StrictMode -Version 3.0

<#
.SYNOPSIS
Returns the release tag "v<Version>" if it is among the tags on HEAD;
throws otherwise.
.DESCRIPTION
The tag must match exactly: no other spelling, prefix or suffix is taken for
it, so a release cannot be built from a commit tagged for another version.
#>
function Assert-ReleaseTag {
    param(
        [Parameter(Mandatory)][string]$Version,
        [Parameter(Mandatory)][AllowEmptyCollection()][string[]]$Tags
    )

    $expected = "v$Version"
    if ($Tags -ccontains $expected) { return $expected }
    $found = if ($Tags.Count -gt 0) { $Tags -join ', ' } else { 'none' }
    throw "HEAD carries no tag $expected (tags on HEAD: $found). Tag the release commit with it."
}

<#
.SYNOPSIS
Returns the text of a SHA256SUMS.txt: one "<hex>  <name>" line per entry, in
lower case and the order given, each ending in LF.
.DESCRIPTION
This is the format of `sha256sum`, so `sha256sum -c SHA256SUMS.txt` checks
the files on any system. Each entry needs Name, a bare file name, and Hash,
64 hexadecimal digits.
#>
function Format-Sha256Sums {
    param([Parameter(Mandatory)][object[]]$Entries)

    $text = [System.Text.StringBuilder]::new()
    foreach ($entry in $Entries) {
        if ($entry.Hash -notmatch '^[0-9A-Fa-f]{64}$') {
            throw "The hash of $($entry.Name) is not a SHA-256: '$($entry.Hash)'."
        }
        if ($entry.Name -match '[\\/\r\n]' -or [string]::IsNullOrWhiteSpace($entry.Name)) {
            throw "'$($entry.Name)' is not a bare file name."
        }
        [void]$text.Append("$($entry.Hash.ToLowerInvariant())  $($entry.Name)`n")
    }
    return $text.ToString()
}

<#
.SYNOPSIS
Returns the text of a GitHub release: the release notes, then the content of
SHA256SUMS.txt in a text block.
.DESCRIPTION
Blank lines around either part are dropped. Throws if either part is empty,
so a release is never drafted without its notes or its checksums.
#>
function Format-ReleaseBody {
    param(
        [Parameter(Mandatory)][AllowEmptyString()][string]$Notes,
        [Parameter(Mandatory)][AllowEmptyString()][string]$Sums
    )

    $notesText = $Notes.Trim()
    $sumsText = $Sums.Trim()
    if ($notesText.Length -eq 0) { throw 'The release notes are empty.' }
    if ($sumsText.Length -eq 0) { throw 'The checksums are empty.' }
    $fence = '```'
    $guide = '[Checking a download](https://github.com/killua-debug-zoldyck/logsy/blob/main/docs/release-process.md#checking-a-download)'
    return "$notesText`n`n## Checksums`n`nSHA-256 of each file, as in SHA256SUMS.txt. $guide shows how to check them.`n`n${fence}text`n$sumsText`n$fence`n"
}

Export-ModuleMember -Function Assert-ReleaseTag, Format-Sha256Sums, Format-ReleaseBody
