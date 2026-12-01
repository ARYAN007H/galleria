# Security Policy

Galleria Expressive is a local-first desktop photo library and developer for **your own machine**. It has no account requirement, no telemetry, and no server of ours — which shapes both what can go wrong and what we consider a security issue.

This policy covers the app, the Rust backend, the Svelte frontend, the importers, and our integration with the LightCraft engine.

> **Status: alpha (pre-1.0).** Interfaces, storage formats, and behaviours change between minor releases. Security fixes land on the latest release only.

## Supported versions

| Version | Supported |
| --- | --- |
| `0.27.x` (latest release) | ✅ |
| `0.16.x` and earlier | ❌ |
| Any `main`, feature branch, or local build | ❌ |

We ship fixes in the newest release. If you run an older build, upgrade before reporting unless the bug is still present in the latest version.

## Reporting a vulnerability

**Please do not open a public issue, PR, or discussion for a security problem.**

Use GitHub's private reporting:

1. Go to **Security → Advisories → Report a vulnerability** — <https://github.com/ARYAN007H/galleria/security/advisories/new>
2. Or open the **Security** tab on the repository and choose **Report a vulnerability**.

Please include:

- Affected version (the release tag or commit), platform, and install method.
- A description of the impact — what an attacker gains.
- Reproduction steps, and a proof of concept if one is safe to attach.
- Whether the issue requires a malicious file, a malicious cloud response, or only local access.

If GitHub private reporting is unavailable to you, open a **public** issue with no technical detail and ask for a private channel; we will move the conversation.

### What to expect

| Stage | Target |
| --- | --- |
| Acknowledgement | 3 business days |
| Initial assessment and severity | 10 business days |
| Fix for critical/high | as soon as practical; we will agree a date with you |
| Coordinated disclosure | 90 days after the report, or earlier by agreement |

We will keep you updated, credit you in the advisory unless you ask us not to, and coordinate the disclosure date with you. If a fix is taking longer than 90 days we will say so and agree an extension rather than publish silently.

### Safe harbour

Good-faith research on your own installation is welcome. We will not pursue legal action for research that:

- stays within your own machine and data,
- does not degrade other people's service or data,
- does not exfiltrate user photos or personal information,
- follows this disclosure process.

Do not test against other people's libraries, devices, or cloud accounts.

## Scope

### In scope

- **The desktop app** (Linux, macOS, Windows): Tauri host, Rust commands, Svelte UI.
- **The IPC boundary**: the `#[tauri::command]` surface, argument validation, and what the renderer can ask the backend to do.
- **File operations**: scanning, indexing, rename, delete, move, export — including path containment and symlink handling.
- **Importers**: folder scan, Google Takeout / Apple Photos ZIP import, cloud/Drive import, catalog import.
- **Parsers** for untrusted input: media sniffing, EXIF, XMP sidecars, presets, JSON blobs, ZIP archives.
- **The editor pipeline boundary**: how image data is passed to and from the LightCraft engine, and export path handling.
- **Packaging and updates**: CSP, Tauri capabilities, asset-protocol scope, updater signature verification, release artifacts.
- **Optional cloud features**: OAuth flow, token handling, Firebase/Google client configuration as shipped in the app.

### Out of scope

- **Upstream LightCraft engine bugs** — report those to [storytold/lightcraft](https://github.com/storytold/lightcraft). If the issue is in *how Galleria integrates* the engine (paths, buffers, trust boundaries), it **is** in scope here.
- Vulnerabilities in the OS, WebView (WebKitGTK / WebView2 / WKWebView), GPU drivers, Google APIs, or Firebase.
- Attacks that require an already-compromised machine, root/admin, or physical access.
- Social engineering, phishing, or physical theft.
- Denial of service that needs the user to deliberately open an enormous local file, with no boundary crossed. Reports are still welcome, but they are not treated as vulnerabilities.
- Third-party websites, browsers, or extensions.

## Threat model

The app assumes:

- **The user's machine is trusted; the user's data is theirs.** No remote service holds the library.
- **Media and sidecars are untrusted.** Photos, XMP, presets, ZIP archives, catalog files, and cloud metadata can be malicious and are parsed by the backend.
- **The webview is a sandboxed renderer.** It talks to the Rust backend only through the registered command surface and the scoped filesystem/asset protocols. The Rust process is the trust boundary.
- **Network access is optional** and limited to user-initiated cloud features and update checks.
- **The local database is not a security boundary.** It contains paths, ratings, tags, and develop settings; it is not encrypted by the app and relies on OS disk encryption.

## Security design (current controls)

These are the controls we rely on. Changing them is a security review, not a refactor:

- **Tauri 2 capabilities** whitelist in `src-tauri/capabilities/main-capability.json`; only the commands the UI needs are exposed.
- **Content Security Policy** in `src-tauri/tauri.conf.json`, with no `unsafe-eval`, `object-src 'none'`, and an explicit allowlist for the Google/Firebase origins the optional cloud features need.
- **Asset-protocol scope** limited to app directories, the temp directory, and the standard user media folders — never the whole filesystem.
- **Path containment** in the backend: candidate paths are canonicalised and checked with `Path::starts_with` against registered library roots, so `/Pictures` cannot match `/Pictures_Evil`.
- **Symlink refusal** on delete, rename, and overwrite, so a link inside a library cannot redirect a write or deletion outside it.
- **IPC argument validation**: filename allowlists, media-extension checks, control-character and NUL rejection, traversal rejection, and fail-closed behaviour when no library is loaded.
- **Archive import hardening**: Zip Slip rejection, symlink entries blocked, entry-count cap, total uncompressed budget, compression-ratio cap against zip bombs, per-file size cap, and magic-byte verification independent of the filename.
- **Bounded parsing**: JSON payload caps and safe parsing so a corrupt or hostile `edit_params` sidecar cannot crash the editor.
- **URL validation** for external links and cloud downloads (scheme, host, and file-ID checks).
- **Signed updates**: release artifacts are signed with minisign; the public key is pinned in `tauri.conf.json`, so an update is verified before it is applied.
- **Pinned engine**: the LightCraft checkout is pinned by commit in CI and consumed as a path dependency; lockfiles are committed.

## Hardening for users

- Download builds only from this repository's **Releases** page. The updater verifies signatures; do not disable it.
- Do not run the app as root/administrator.
- Keep the OS and the WebView runtime updated — the webview is part of the attack surface.
- Treat imported ZIPs, catalogs, presets, and XMP files as untrusted until you know where they came from.
- Review your library roots before using delete-from-disk. Deleting from disk is permanent.
- Enable full-disk encryption. The library database and exported edits are not separately encrypted.
- On shared machines, use a separate OS account — the app has no multi-user isolation.

## Supply chain and release integrity

- Builds come from GitHub Actions on tagged commits; branch builds are development artifacts and are not supported.
- The LightCraft engine is pinned to a commit; moving the pin is a reviewed change.
- `Cargo.lock` and `package-lock.json` are committed. Dependency updates arrive as PRs and are not auto-merged.
- No secrets belong in the repository. The Firebase web config and OAuth client ID that ship with the app are **public client identifiers**, not credentials.
- **Known limitation:** desktop binaries are currently **unsigned** (no Authenticode/Apple Developer ID yet). macOS Gatekeeper and Windows SmartScreen will warn on first launch. Code signing and macOS notarisation are planned; until then, verify your download against the release checksum.

## Security expectations for contributors

- Do not weaken the CSP, the capability list, or the asset-protocol scope without a stated reason in the PR.
- Every new backend command must validate paths, and every new parser must bound its input.
- New dependencies that parse untrusted data need a justification and a pinned version.
- Never log tokens, full file paths from other users, or photo contents.
- Run `npm run check` and `cargo check` before proposing a change; CI builds on every PR.

## Known limitations

We would rather state these than have them reported as surprises:

- Pre-1.0 software: no long-term support branch.
- Desktop builds are unsigned (see above).
- The local database and thumbnails are not encrypted at rest.
- Optional cloud features depend on Google's OAuth policies; the embedded-webview OAuth restriction is a Google platform rule, not a Galleria vulnerability.
- The app has no sandbox of its own beyond the OS account and the Tauri boundary.

## Credits

We thank the researchers who report issues privately and help us ship fixes. With your permission, advisories credit you by name or handle.
