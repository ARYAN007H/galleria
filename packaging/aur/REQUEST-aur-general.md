To: aur-general@lists.archlinux.org
Subject: Package creation request while registration is closed: galleria-bin

Hello,

AUR account creation is still closed, so I cannot create the package myself.
I would like to ask a Trusted User to create `galleria-bin` and hand it over
(or add me as co-maintainer) once registrations reopen.

Package: galleria-bin 0.27.9
Upstream: https://github.com/ARYAN007H/galleria
Description: Offline-first desktop photo library with a non-destructive RAW
  darkroom (Tauri app, AppImage-free; repackages the upstream .deb, no rebuild).
License: Apache-2.0 for Galleria; the bundled LightCraft engine is
  MIT OR Apache-2.0 and its texts are installed alongside.
PKGBUILD and .SRCINFO: https://github.com/ARYAN007H/galleria/tree/main/packaging/aur
  (this is in the open packaging PR, the files are final at 0.27.9)

The PKGBUILD builds cleanly with `makepkg` on x86_64 and the resulting package
installs `/usr/bin/galleria`, the app-id desktop entry, AppStream metadata,
hicolor icons and the licence texts. `.SRCINFO` is generated and up to date.

Intended AUR username: ARYAN007H (no account yet).
Preferred handling: create the package and transfer ownership, or keep it and
add ARYAN007H as co-maintainer when registration is possible again.

Thanks,
Aryan
