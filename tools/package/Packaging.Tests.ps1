# Unit tests for the checks in Packaging.psm1. Pester 3.4, which ships with
# Windows, runs them:
#   powershell -NoProfile -Command "Invoke-Pester tools/package"
Import-Module (Join-Path $PSScriptRoot 'Packaging.psm1') -Force

Describe 'Offline documentation' {
    It 'ships both linked sections in the MSI with their exact relative paths' {
        $docs = (Resolve-Path (Join-Path $PSScriptRoot '..\..\docs')).Path
        $expected = foreach ($section in 'user-guide', 'how-it-works') {
            foreach ($file in Get-ChildItem -LiteralPath (Join-Path $docs $section) -File -Recurse) {
                $file.FullName.Substring($docs.Length + 1)
            }
        }
        [xml]$wix = Get-Content -Raw (Join-Path $PSScriptRoot 'logsy.wxs')
        $prefix = '$(var.StageDir)\'
        $actual = foreach ($file in $wix.Wix.Package.Component.File) {
            if ($file.Source -like '*\user-guide\*' -or $file.Source -like '*\how-it-works\*') {
                $file.Source.Substring($prefix.Length)
            }
        }
        (Compare-FileSet -Expected $expected -Actual $actual) -join ', ' | Should Be ''
    }
}

Describe 'Get-CargoPackageVersion' {
    It 'reads the version of the [package] table' {
        $manifest = "[package]`nname = ""logsy-app""`nversion = ""1.2.3""`nedition = ""2024""`n"
        Get-CargoPackageVersion -ManifestText $manifest | Should Be '1.2.3'
    }

    It 'ignores a version in another table' {
        $manifest = "[package]`nname = ""a""`nversion = ""0.4.0""`n`n[dependencies]`npng = { version = ""=0.18.1"" }`n"
        Get-CargoPackageVersion -ManifestText $manifest | Should Be '0.4.0'
    }

    It 'fails when the package names no version' {
        $manifest = "[package]`nname = ""a""`n`n[dependencies]`nversion = ""9.9.9""`n"
        { Get-CargoPackageVersion -ManifestText $manifest } | Should Throw 'no version'
    }

    It 'fails on an inherited version, which it cannot read' {
        $manifest = "[package]`nname = ""a""`nversion.workspace = true`n"
        { Get-CargoPackageVersion -ManifestText $manifest } | Should Throw 'no version'
    }
}

Describe 'Assert-MsiVersion' {
    It 'accepts three numbers within the Windows Installer limits' {
        Assert-MsiVersion -Version '0.0.0' | Should Be '0.0.0'
        Assert-MsiVersion -Version '255.255.65535' | Should Be '255.255.65535'
    }

    It 'refuses a major or minor number above 255' {
        { Assert-MsiVersion -Version '256.0.0' } | Should Throw 'at most 255'
        { Assert-MsiVersion -Version '1.256.0' } | Should Throw 'at most 255'
    }

    It 'refuses a build number above 65535' {
        { Assert-MsiVersion -Version '1.0.65536' } | Should Throw 'at most 65535'
    }

    It 'refuses a pre-release or build part' {
        { Assert-MsiVersion -Version '1.0.0-beta.1' } | Should Throw 'three numbers'
        { Assert-MsiVersion -Version '1.0.0+abc' } | Should Throw 'three numbers'
    }

    It 'refuses anything but three numbers' {
        { Assert-MsiVersion -Version '1.0' } | Should Throw 'three numbers'
        { Assert-MsiVersion -Version '' } | Should Throw 'three numbers'
    }
}

Describe 'Test-ImportsVcRuntime' {
    $ascii = [System.Text.Encoding]::ASCII

    It 'finds the import in any letter case' {
        Test-ImportsVcRuntime -Bytes $ascii.GetBytes("xxKERNEL32.dll`0VCRUNTIME140.dll`0") | Should Be $true
        Test-ImportsVcRuntime -Bytes $ascii.GetBytes("vcruntime140.dll") | Should Be $true
    }

    It 'is false for a statically linked program' {
        Test-ImportsVcRuntime -Bytes $ascii.GetBytes("xxKERNEL32.dll`0USER32.dll`0") | Should Be $false
    }

    It 'is false for an empty file' {
        Test-ImportsVcRuntime -Bytes ([byte[]]@()) | Should Be $false
    }
}

Describe 'Compare-FileSet' {
    It 'is empty when both name the same files, in any order and case' {
        $result = Compare-FileSet -Expected @('logsy.exe', 'user-guide\search.html') -Actual @('User-Guide\Search.html', 'LOGSY.exe')
        @($result).Count | Should Be 0
    }

    It 'names a file that is missing and one that is extra' {
        $result = Compare-FileSet -Expected @('logsy.exe', 'LICENSE') -Actual @('logsy.exe', 'notes.txt')
        # Joined, because Pester 3's Should Be does not compare whole arrays.
        ($result -join '; ') | Should Be 'missing: LICENSE; extra: notes.txt'
    }
}

Describe 'Get-PackageFileName' {
    It 'names the portable zip and the MSI by version' {
        Get-PackageFileName -Version '1.2.3' -Kind Portable | Should BeExactly 'logsy-1.2.3-windows-x64-portable.zip'
        Get-PackageFileName -Version '1.2.3' -Kind Msi | Should BeExactly 'logsy-1.2.3-windows-x64.msi'
    }

    It 'refuses another kind' {
        { Get-PackageFileName -Version '1.2.3' -Kind Exe } | Should Throw
    }
}

Describe 'Find-MissingBranding' {
    $branded = @{
        Properties = @{ ARPPRODUCTICON = 'LogsyIcon' }
        IconNames = @('LogsyIcon')
        BinaryNames = @('WixUI_Bmp_Banner', 'WixUI_Bmp_Dialog', 'WixUI_Ico_Info')
    }

    It 'is empty for an MSI with its icon and both bitmaps' {
        @(Find-MissingBranding @branded).Count | Should Be 0
    }

    It 'names a missing Add or Remove Programs icon' {
        $result = Find-MissingBranding -Properties @{} -IconNames @('LogsyIcon') -BinaryNames $branded.BinaryNames
        ($result -join '; ') | Should Be 'no ARPPRODUCTICON property'
    }

    It 'names an icon property that points at no icon' {
        $result = Find-MissingBranding -Properties $branded.Properties -IconNames @() -BinaryNames $branded.BinaryNames
        ($result -join '; ') | Should Be 'ARPPRODUCTICON names LogsyIcon, which is not in the Icon table'
    }

    It 'names each missing bitmap' {
        $result = Find-MissingBranding -Properties $branded.Properties -IconNames $branded.IconNames -BinaryNames @('WixUI_Ico_Info')
        ($result -join '; ') | Should Be 'no WixUI_Bmp_Banner bitmap; no WixUI_Bmp_Dialog bitmap'
    }
}
