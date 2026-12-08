# Code signing policy

**Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).**

Galleria Expressive is an offline-first desktop photo library. This page describes which
release artifacts carry an Authenticode signature, who is allowed to approve a release for
signing, and what the app does (and does not do) over the network.

## Which artifacts are signed

**Status:** the SignPath Foundation application is in review. Until it is approved and the
repository variable `SIGNPATH_ENABLED` is set, the installers published on the releases page
are **unsigned** — the table below describes the release process once signing is live.

| Platform | Artifact | Signature |
| --- | --- | --- |
| Windows | `Galleria.Expressive_<version>_x64_en-US.msi` | Authenticode (SignPath Foundation), once signing is enabled |
| Windows | `Galleria.Expressive_<version>_x64-setup.exe` (NSIS) | Authenticode (SignPath Foundation), once signing is enabled |
| macOS | `.dmg` (Apple Silicon, Intel) | not signed / not notarized |
| Linux | `.AppImage`, `.deb`, `.rpm` | not signed |
| Android | universal `.apk` | debug key, not a production key |

The Windows installers are built by GitHub Actions from the tagged commit in this
repository (`v*` → [`.github/workflows/release.yml`](../.github/workflows/release.yml)).
There are no builds from a maintainer's machine and no binaries signed that were not
produced by that workflow.

## How a release gets signed

1. Pushing a `v*` tag starts the release workflow. The Windows job builds the MSI and NSIS
   installer with `tauri-action` and uploads them, unsigned, as a GitHub Actions artifact.
2. The job submits a signing request to SignPath.io for that artifact through the official
   GitHub Actions action. SignPath verifies that the artifact was produced by this
   repository and workflow.
3. A team member listed under **Approvers** manually approves the request. Every release
   needs its own approval — there is no standing auto-approval.
4. SignPath signs the files and returns them to the job, which replaces the unsigned assets
   on the GitHub release. The signing is bound to the product name `Galleria Expressive`
   and the version in `src-tauri/tauri.conf.json` through the restrictions in
   [`.signpath/artifact-configuration.xml`](../.signpath/artifact-configuration.xml).

## Team roles

The project has a single maintainer, who holds all three roles:

- **Committers and reviewers** — [ARYAN007H](https://github.com/ARYAN007H) (repository owner)
- **Approvers** — [ARYAN007H](https://github.com/ARYAN007H)

All changes land through pull requests on protected branches, and every contributor is
required to use multi-factor authentication on GitHub.

## Verifying a download

Windows, PowerShell:

```powershell
Get-AuthenticodeSignature .\Galleria.Expressive_0.27.9_x64-setup.exe | Format-List Status, StatusMessage, SignerCertificate
```

Expected: `Status: Valid` and a signer certificate whose subject is **SignPath Foundation**.
Before signing is enabled the same command reports `Status: NotSigned`, and Windows shows
the usual SmartScreen warning on first launch. On Windows 10/11 you can also right-click the
installer → **Properties** → **Digital Signatures** and check that the signature is
timestamped and valid.

Linux and macOS, compare the SHA-256 published with the release:

```bash
sha256sum Galleria.Expressive_0.27.9_amd64.AppImage
```

The release also ships `SHA256SUMS.txt`. Note that `SHA256SUMS.txt` is generated from the
signed Windows assets once signing is enabled, so its Windows lines change with every
re-signed build.

## Privacy policy

This program will not transfer any information to other networked systems unless
specifically requested by the user or the person installing or operating it.

Concretely, Galleria makes network requests only in these cases:

- **Update check.** On start-up (at most every six hours) the app requests
  `https://api.github.com/repos/ARYAN007H/galleria/releases/latest` to learn the latest
  version number. The request contains no account, device identifier or library data —
  it is an unauthenticated GitHub API call, like visiting the releases page in a browser.
  You can also trigger it manually from **Settings → Software Updates**.
- **Update download / offline model packs.** Files are downloaded only after you press
  Download, and each download is verified against a pinned SHA-256 before use.
- **LAN sync.** The desktop sync server binds to your local network and only runs when you
  start it; photos move directly between your own devices. There is no relay and no
  cloud service.
- **Links you open.** Documentation, the website and the release page open in your browser
  when you click them.

There is no account, no telemetry, no analytics, no crash reporting and no advertising. No
photo, thumbnail, edit, catalogue entry or usage statistic ever leaves the machine.

If you believe a binary signed with a SignPath Foundation certificate violates this policy,
report it to <support@signpath.io> with the file, its signature and a concise description.
