# Security Policy

## Supported Versions

| Version | Supported |
|---|---|
| `v1.0.x` | Yes |

## Verifying Official Releases

Every official **VoltCare** release is built directly on GitHub Actions (`windows-latest`) and cryptographically attested with **`actions/attest-build-provenance`**.

```powershell
gh attestation verify .\voltcare.exe --repo YounesBDz/voltcare
Get-FileHash .\voltcare.exe -Algorithm SHA256
```

Compare the SHA-256 hash against the `SHA256SUMS.txt` attached to the GitHub Release.

## Safety Guarantees

- **100% Offline:** VoltCare makes zero network connections and contains zero telemetry.
- **Dry-Run Default:** `clean` and `boost` never delete files or trim processes unless `--apply` is explicitly passed.
- **No Symlink Traversal:** Junk scanning and disk sizing never follow symlinks or Windows reparse points.
- **Protected Processes:** Critical Windows processes (`lsass.exe`, `csrss.exe`, `smss.exe`, `wininit.exe`, `services.exe`, `winlogon.exe`, etc.) and `voltcare` itself are excluded from working-set trimming and self-termination.

## Reporting a Vulnerability

Please report security issues via [GitHub Security Advisories](https://github.com/YounesBDz/voltcare/security/advisories/new) instead of opening a public issue.
