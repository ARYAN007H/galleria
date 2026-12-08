# Packaging

Release packages for Galleria Expressive **0.27.9**. Every manifest here points at
the published `v0.27.9` release assets and pins the same checksums as
[`SHA256SUMS.txt`](https://github.com/ARYAN007H/galleria/releases/download/v0.27.9/SHA256SUMS.txt).

| Store | Directory | Submission target |
| --- | --- | --- |
| Flathub | `flatpak/` | PR to [`flathub/flathub`](https://github.com/flathub/flathub), branch `io.github.aryan007h.Galleria` |
| Arch User Repository | `aur/` | `galleria-bin` AUR repo (push `PKGBUILD` + `.SRCINFO`) |
| Homebrew | `homebrew/` | PR to [`Homebrew/homebrew-cask`](https://github.com/Homebrew/homebrew-cask) at `Casks/g/galleria-expressive.rb` |
| winget | `winget/` | PR to [`microsoft/winget-pkgs`](https://github.com/microsoft/winget-pkgs) at `manifests/a/ARYAN007H/GalleriaExpressive/0.27.9/` |

## Install

```sh
flatpak install flathub io.github.aryan007h.Galleria
yay -S galleria-bin
brew install --cask galleria
winget install galleria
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

The first push must be made with an AUR account that has the local SSH key
registered:

```sh
git clone ssh://aur@aur.archlinux.org/galleria-bin.git
cp PKGBUILD .SRCINFO galleria-bin/
cd galleria-bin && git add PKGBUILD .SRCINFO && git commit -m 'Initial import: 0.27.9' && git push
```

## Homebrew

The cask is per-architecture (`on_arm` / `on_intel`) because upstream ships two
separate DMGs with different hashes. The Tauri updater endpoint is declared, so
`auto_updates true` is accurate.

## winget

Three manifests (`version`, `installer`, `defaultLocale`) targeting the NSIS
installer, validated against the winget-cli 1.6.0 JSON schemas.
