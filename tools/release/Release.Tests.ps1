# Unit tests for the checks in Release.psm1. Pester 3.4, which ships with
# Windows, runs them:
#   powershell -NoProfile -Command "Invoke-Pester tools/release"
Import-Module (Join-Path $PSScriptRoot 'Release.psm1') -Force

Describe 'Assert-ReleaseTag' {
    It 'returns the tag v<version> when HEAD carries it' {
        Assert-ReleaseTag -Version '1.2.3' -Tags @('latest', 'v1.2.3') | Should Be 'v1.2.3'
    }

    It 'refuses a HEAD without tags' {
        { Assert-ReleaseTag -Version '1.2.3' -Tags @() } | Should Throw 'carries no tag v1.2.3'
    }

    It 'refuses a tag for another version, and names the expected one' {
        { Assert-ReleaseTag -Version '1.2.3' -Tags @('v1.2.4') } | Should Throw 'carries no tag v1.2.3'
    }

    It 'does not accept a tag without the v or with a suffix' {
        { Assert-ReleaseTag -Version '1.2.3' -Tags @('1.2.3', 'v1.2.3-rc1', 'V1.2.3') } | Should Throw 'carries no tag v1.2.3'
    }
}

Describe 'Format-Sha256Sums' {
    $zipHash = 'AB' * 32
    $msiHash = '0f' * 32

    It 'writes "<hex>  <name>" lines in lower case, one per file, ending in LF' {
        $text = Format-Sha256Sums -Entries @(
            [pscustomobject]@{ Name = 'logsy.zip'; Hash = $zipHash },
            [pscustomobject]@{ Name = 'logsy.msi'; Hash = $msiHash })
        $text | Should BeExactly ("$($zipHash.ToLowerInvariant())  logsy.zip`n$msiHash  logsy.msi`n")
    }

    It 'refuses a hash that is not 64 hexadecimal digits' {
        { Format-Sha256Sums -Entries @([pscustomobject]@{ Name = 'a'; Hash = 'xyz' }) } | Should Throw 'not a SHA-256'
    }

    It 'refuses a name with a path or a line break' {
        { Format-Sha256Sums -Entries @([pscustomobject]@{ Name = 'dir\a.zip'; Hash = $zipHash }) } | Should Throw 'bare file name'
        { Format-Sha256Sums -Entries @([pscustomobject]@{ Name = "a`nb"; Hash = $zipHash }) } | Should Throw 'bare file name'
    }
}
