# Packaging

Release packages for Galleria Expressive **0.27.9**. Every manifest here points at
the published `v0.27.9` release assets and pins the same checksums as
[`SHA256SUMS.txt`](https://github.com/ARYAN007H/galleria/releases/download/v0.27.9/SHA256SUMS.txt).

| Store | Directory | Submission target |
| --- | --- | --- |
| Flathub | `flatpak/` | PR to [`flathub/flathub`](https://github.com/flathub/flathub), branch `io.github.aryan007h.Galleria` |
| Arch User Repository | `aur/` | `galleria-bin` AUR repo (push `PKGBUILD` + `.SRCINFO`) |
| Homebrew | `homebrew/` | cask `galleria` in the [`ARYAN007H/homebrew-tap`](https://github.com/ARYAN007H/homebrew-tap) tap; upstream PR closed on notability |
| winget | `winget/` | PR to [`microsoft/winget-pkgs`](https://github.com/microsoft/winget-pkgs) at `manifests/a/ARYAN007H/GalleriaExpressive/0.27.9/` |
| Nix / NixOS | `nix/` + root `flake.nix` | flake (`nix run github:ARYAN007H/galleria`) and a nixpkgs PR at `pkgs/by-name/ga/galleria/` |

## Install

```sh
flatpak install flathub io.github.aryan007h.Galleria
yay -S galleria-bin
brew tap ARYAN007H/tap && brew trust ARYAN007H/tap && brew install --cask galleria
winget install galleria
nix run github:ARYAN007H/galleria
```

`winget install galleria` resolves through the `galleria` moniker declared in the
defaultLocale manifest.

## Assets

| File | SHA-256 |
| --- | --- |
| `Galleria.Expressive_0.27.9_amd64.deb` | `0a0e8cc9795989374c38527a6bda65995899e19ab6c302e8ffd013bead439682` |
| `Galleria.Expressive_0.27.9_x64-setup.exe` | `0f1ce95b0ac47fcea7e887469a0372707984032bfbc46de9aaa4bfa30fa7fc13` |
| `Galleria.Expressive_0.27.9_aarch64.dmg` | `903b53b05e76afb9120caa58ff45a74e2c761ddf0276af9c423462791bdf49f2` |
| `Galleria.Expressive_0.27.9_x64.dmg` | `165e704fe8d6ce5b49dfba59205fa7abeb920e13505a35a55ae578961071ef51` |

## Flathub

`flatpak/io.github.aryan007h.Galleria.yml` builds both the app and the pinned
LightCraft engine (`storytold/lightcraft@662df66f1c08bdb1b1f1d0c1c638c4cef936d0b0`)
from source. `cargo-sources.json` and `node-sources.json` are generated with
[`flatpak-builder-tools`](https://github.com/flatpak/flatpak-builder-tools) and
must be regenerated whenever `src-tauri/Cargo.lock` or `package-lock.json`
changes:

```sh
flatpak-cargo-generator src-tauri/Cargo.lock -o packaging/flatpak/cargo-sources.json
flatpak-node-generator npm package-lock.json -o packaging/flatpak/node-sources.json
```

Install both tools from [`flatpak/flatpak-builder-tools`](https://github.com/flatpak/flatpak-builder-tools)
(`pip install ./node ./cargo`). The `flatpak-node-generator` release on PyPI is
stale: it emits only the optional platform packages (152 sources instead of 732)
and `npm ci --offline` then fails on the first regular dependency.

The generator emits `storytold/craft-libs` (a LightCraft dependency) as a
`type: git` source. Its history is ~140 MB and flatpak-builder clones it in full,
which is slow and fragile; the checked-in `cargo-sources.json` replaces that one
entry with the commit tarball. Re-apply the override after regenerating:

```json
{
    "type": "archive",
    "archive-type": "tar-gzip",
    "url": "https://codeload.github.com/storytold/craft-libs/tar.gz/1e6f127844ec61b3b8afdcc2bb76e7cfe470153f",
    "sha256": "5be82f41533d33b7c44a22f6515587ac4474e5bcdb4ebad434e96b37745609ac",
    "strip-components": 1,
    "dest": "flatpak-cargo/git/craft-libs-1e6f127"
}
```

`strip-components: 1` keeps the `flatpak-cargo/git/craft-libs-1e6f127/crates/docpath`
path intact for the generator's copy command.

`flathub.json` restricts the build to `x86_64` because no Linux `aarch64`
artifact is shipped upstream.

## Arch User Repository

`PKGBUILD` repackages the released `.deb` (no rebuild) as `galleria-bin`, installs
the app-id desktop entry, AppStream metadata, hicolor icons, a `galleria` command
symlink and the Apache-2.0 text plus the LightCraft MIT/Apache notices. Regenerate
`.SRCINFO` after every PKGBUILD change:

```sh
makepkg --printsrcinfo > .SRCINFO
```

`galleria-bin` cannot be created yet: **AUR account creation is closed** (new
accounts are on hold, as of 2026-12), so there is no way to perform the first
push. Until it reopens, the sanctioned path is a request on `aur-general`
asking a Trusted User to create the package and hand it over (or to add the
account as co-maintainer later); `REQUEST-aur-general.md` holds the mail text.

Once an account with the local SSH key registered exists, the first push is:

```sh
git clone ssh://aur@aur.archlinux.org/galleria-bin.git
cp PKGBUILD .SRCINFO galleria-bin/
cd galleria-bin && git add PKGBUILD .SRCINFO && git commit -m 'Initial import: 0.27.9' && git push
```

## Homebrew

The cask is per-architecture (`on_arm` / `on_intel`) because upstream ships two
separate DMGs with different hashes. The Tauri updater endpoint is declared, so
`auto_updates true` is accurate.

The new-cask PR was closed by a maintainer (no comment) because of the
[notability rule](https://docs.brew.sh/Package-Acceptance-Policy#notability):
a self-submission needs 90 forks, 90 watchers or 225 stars, and the repo has
far fewer. The unsigned DMGs also fail Homebrew's Gatekeeper check. The cask
therefore lives in the [`ARYAN007H/homebrew-tap`](https://github.com/ARYAN007H/homebrew-tap)
tap, which is the same file:

```sh
brew tap ARYAN007H/tap
brew trust ARYAN007H/tap
brew install --cask galleria
```

Homebrew refuses casks from third-party taps until the tap is trusted. Keep
`packaging/homebrew/Casks/galleria.rb` in sync with the tap copy; both pass
`brew style` and `brew info --cask` resolves the 0.27.9 URLs and hashes.

## Nix

`nix/galleria.nix` repackages the released Linux AppImage with
`appimageTools.wrapType2` (the Tauri/LightCraft stack is not vendored into this
repository, so a from-source Nix build would need the sibling checkout). Music0
has its own package in the
[Music0 repository](https://github.com/ARYAN007H/music0/blob/main/packaging/nix/music0.nix),
so each app is installed from its own flake:

```sh
# Flake (no channel needed)
nix run github:ARYAN007H/galleria   # Galleria
nix run github:ARYAN007H/music0     # Music0 (its own repo flake)
nix build github:ARYAN007H/galleria#galleria

# NixOS configuration / flake overlay
inputs.galleria.url = "github:ARYAN007H/galleria";
inputs.music0.url = "github:ARYAN007H/music0";
# nixpkgs.overlays = [ galleria.overlays.default music0.overlays.default ];
environment.systemPackages = [ pkgs.galleria pkgs.music0 ];

# Classic nix-build with a channel
nix-build -E 'with import <nixpkgs> {}; callPackage ./packaging/nix/galleria.nix {}'
```

Only `x86_64-linux` is packaged: the released AppImages are `amd64` binaries and
there is no `aarch64` Linux build upstream. The flakes expose the short names
`galleria`/`music0`; the nixpkgs submission uses the prebuilt-binary naming
`galleria-bin`/`music0-bin`. Bump the `version` and hash
when a release changes; hashes are the SRI form of the checksums in the release
`SHA256SUMS.txt`:

```sh
nix hash convert --hash-algo sha256 --from hex --to sri \
  "$(sha256sum Galleria.Expressive_0.27.9_amd64.AppImage | cut -d' ' -f1)"
```

## winget

Three manifests (`version`, `installer`, `defaultLocale`) targeting the NSIS
installer, validated against the winget-cli 1.28.0 JSON schemas (the previous
1.6.0 target and the missing `yaml-language-server` schema headers both failed
the repository validation pipeline).
