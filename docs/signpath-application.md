# SignPath Foundation application — answers to paste

The repo side is ready: the [code signing policy](./code-signing.md) is published, the
[artifact configuration](../.signpath/artifact-configuration.xml) pins the product name and
version, and [`release.yml`](../.github/workflows/release.yml) already submits the MSI and
NSIS installer for signing (gated behind the `SIGNPATH_ENABLED` repository variable).

What remains is the application itself. SignPath needs it from the maintainer, because the
form is tied to your personal SignPath account and requires accepting their code of conduct,
and because the project's GitHub account must have MFA enabled.

Apply here: <https://signpath.org/apply>

## Before you start

- **MFA on GitHub.** SignPath checks it; without it the application is rejected.
- **A SignPath account.** Sign up at <https://app.signpath.io> with "Sign in with GitHub".
  Enable MFA there too — every team member needs it.
- **Decide the project name.** Use `galleria` (lower case, matches the slug used by the
  workflow defaults). The display name is "Galleria Expressive".

## Answers

| Field | Answer |
| --- | --- |
| Project name | `galleria` |
| Project display name | Galleria Expressive |
| Repository URL | `https://github.com/ARYAN007H/galleria` |
| Project / download page | `https://github.com/ARYAN007H/galleria/releases/latest` (website: `https://aryan007h.github.io/galleria/`) |
| License | Apache-2.0 (OSI-approved, no dual licensing, no proprietary components) |
| Project description | Offline-first desktop photo library and non-destructive editor for Linux, Windows and macOS, with an Android companion app. Tauri 2 + Rust + Svelte; the develop engine (LightCraft) is MIT OR Apache-2.0. |
| Category | Photo / image management, developer-independent desktop application |
| Maintainer / contact | Aryan — `humon.dev@gmail.com` — `https://github.com/ARYAN007H` |
| Code signing policy URL | `https://github.com/ARYAN007H/galleria/blob/main/docs/code-signing.md` |
| Artifacts to sign | Windows x64 MSI and NSIS `.exe` installer, both built by GitHub Actions from the `v*` tag |
| Certificate | None — requesting a SignPath Foundation certificate |
| Team size | 1 maintainer (committer, reviewer and approver) |
| Existing signatures | Windows: none. macOS/Linux: not signed either; only the Windows installers are in scope. |
| Reputation / users | Public releases since 2026, distributed via GitHub Releases, winget, Homebrew, Flathub and nixpkgs. |

## Points to make in the free-text field

- The Windows installers are already built by `tauri-action` in
  `.github/workflows/release.yml` on `windows-latest`; the signing request is submitted for
  that same CI artifact, so origin verification works without changing the build.
- Each release is manually approved by the maintainer inside SignPath.
- The artifact configuration restricts signing to files whose metadata says
  `Galleria Expressive` at the version passed by the workflow.
- The update check in the app is the only automatic network request; it is documented in
  the privacy section of the policy and carries no user data.

## After approval

1. Install the **SignPath GitHub app** for `ARYAN007H/galleria` (connector:
   `https://pipelineconnector.connectors.signpath.io/GitHubActions/GitHubCom`).
2. In SignPath, open the project `galleria` and paste
   [`.signpath/artifact-configuration.xml`](../.signpath/artifact-configuration.xml) into
   *Artifact configurations*, then publish it.
3. Create the signing policy `release-signing` with the maintainer as approver. A
   `test-signing` policy can be used first; the workflow defaults to it.
4. Create an API token (CI user) and copy the organization ID from the project settings.
5. In the GitHub repository: add the secret `SIGNPATH_API_TOKEN` and the variables
   `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG=galleria`,
   `SIGNPATH_SIGNING_POLICY_SLUG=release-signing`, then `SIGNPATH_ENABLED=true`.
6. Cut the next `v*` tag. The Windows job uploads the unsigned installers, submits the
   signing request, waits for approval, and replaces the release assets with the signed
   files. The `checksums` job runs afterwards and regenerates `SHA256SUMS.txt` from the
   signed assets.
7. Verify with
   `Get-AuthenticodeSignature .\Galleria.Expressive_<version>_x64-setup.exe` (status
   `Valid`, signer `SignPath Foundation`) and update the "unsigned" notes in
   `README.md` and `website/index.html` if any remain.

## Music0

SignPath signs one project per application. Music0 (`ARYAN007H/music0`, MIT, Windows MSI and
EXE) qualifies on the same terms and needs its own application with the same structure:
policy page, artifact configuration restricted to `Music0` and its version, and an
`SIGNPATH_ENABLED`-gated job in its release workflow.
