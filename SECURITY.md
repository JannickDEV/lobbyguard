# Security policy

lobbyguard runs with administrator rights and loads a kernel driver, so security
reports are taken seriously.

## Reporting a vulnerability

Please **don't open a public issue**. Use GitHub's private
[vulnerability reporting](https://github.com/JannickDEV/lobbyguard/security/advisories/new)
instead, with steps to reproduce and the affected version.

## Verifying a download

Only download lobbyguard from this repository's
[Releases](https://github.com/JannickDEV/lobbyguard/releases) page. Each release is
built by GitHub Actions from the tagged source and lists the SHA-256 of
`lobbyguard.exe`. Check it in PowerShell:

```powershell
Get-FileHash .\lobbyguard.exe -Algorithm SHA256
```

The embedded WinDivert files are the unmodified official 2.2.2 binaries; their
hashes are in [`vendor/windivert/README.md`](vendor/windivert/README.md) and are
checked by the test suite.
