# Code signing policy

**Status: not signed yet.** Logsy has applied to SignPath Foundation for free code signing and is waiting for its answer. Every release so far is unsigned, and Windows SmartScreen warns when you download or install one. This page says how releases will be signed once the application is accepted. The release notes say which release is the first signed one.

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## What is signed

- `logsy.exe`, in both the portable zip and the MSI.
- The MSI installer, `logsy-<version>-windows-x64.msi`.

Only files built from this repository's source are signed. They are built by the [Release workflow](../.github/workflows/release.yml) on GitHub-hosted runners, from the tag `v<version>`. The maintainer approves each signing request by hand. [Release process](release-process.md) has the steps.

## Team roles

- Committers and reviewers: [the maintainer](https://github.com/killua-debug-zoldyck)
- Approvers: [the maintainer](https://github.com/killua-debug-zoldyck)

Changes from anyone else come in as pull requests, which the maintainer reviews before merging.

## Privacy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

Logsy opens only the files and folders you choose. It has no telemetry, no update check and no account.

## Check a signature

In PowerShell:

```powershell
Get-AuthenticodeSignature .\logsy.exe | Format-List Status, SignerCertificate
```

`Status` should be `Valid`, and the certificate should name SignPath Foundation. In Explorer: right-click the file › Properties › Digital Signatures.
