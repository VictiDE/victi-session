# Void Linux

<!-- dependency table: written by packaging/aur/generate.py from packaging/void/xbps.py -->
| Arch | Kind | Used by | Void | On Void |
|---|---|---|---|---|
| `cargo` | build | makedepends | `cargo` | renamed: Rust 1.91 or newer |
| `clang` | build | makedepends | `clang` | libclang for bindgen (PipeWire) |
| `fontconfig` | build | makedepends | `fontconfig-devel` | -devel |
| `gcc-libs` | build | makedepends | - | in base-chroot |
| `git` | build | makedepends | - | not needed: Vitreus's source is a tarball of its commit |
| `glibc` | build | makedepends | - | in base-chroot |
| `just` | build | makedepends | `just` | same |
| `libdrm` | build | makedepends | `libdrm-devel` | -devel |
| `libglvnd` | build | makedepends | `libglvnd-devel` | -devel |
| `libinput` | build | makedepends | `libinput-devel` | -devel |
| `libxkbcommon` | build | makedepends | `libxkbcommon-devel` | -devel |
| `mesa` | build | makedepends | `libgbm-devel` | -devel: libgbm |
| `pam` | build | makedepends | `pam-devel` | -devel |
| `pipewire` | build | makedepends | `pipewire-devel` | -devel: libpipewire, libspa |
| `python` | build | makedepends | `python3` | renamed |
| `seatd` | build | makedepends | `libseat-devel` | -devel: libseat |
| `systemd-libs` | build | makedepends | `eudev-libudev-devel` | DIFFERS: libudev is eudev's |
| `wayland` | build | makedepends | `wayland-devel` | -devel |
| `vulkan-icd-loader` | check | checkdepends | `vulkan-loader` | renamed |
| `vulkan-swrast` | check | checkdepends | `mesa-vulkan-lavapipe` | renamed: lavapipe |
| `awww` | run | victi-session (optional) | `awww` | same |
| `brightnessctl` | run | scaena (optional), victi-shell (optional), victi-session (optional), victi (optional) | `brightnessctl` | same |
| `cava` | run | victi-session (optional) | `cava` | same |
| `cliphist` | run | victi-session (optional) | `cliphist` | same |
| `dbus` | run | victi-portal, victi-session, victi | `dbus` | same; the system bus is a runit service, the session bus comes with the session |
| `ffmpeg` | run | victi-session (optional) | `ffmpeg6` | renamed: Void's ffmpeg is 4.4, ffmpeg6 the current one |
| `fontconfig` | run | metator, scaena, victi-settings | `fontconfig` | same |
| `foot` | run | victi-shell (optional), victi | `foot` | same |
| `gcc-libs` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-config, victi-session, victi-settings | - | linked: XBPS adds it by itself (libgcc, libstdc++) |
| `glibc` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-config, victi-session, victi-settings | - | linked: XBPS adds it by itself (glibc) |
| `greetd` | run | victi-greeter | `greetd` | same; its user is _greeter (Arch: greeter), its service /etc/sv/greetd |
| `grim` | run | victi-session (optional) | `grim` | same |
| `hicolor-icon-theme` | run | victi-settings | `hicolor-icon-theme` | same |
| `hyprsunset` | run | victi-session (optional) | - | MISSING on Void: the look's Night mode switch does nothing |
| `imagemagick` | run | victi-session (optional) | `ImageMagick` | renamed |
| `inter-font` | run | victi-shell, victi | `font-inter` | renamed |
| `iris-colors` | run | victi-session (optional) | - | MISSING on Void (on Arch only in the AUR): the palette comes from VictiDE's generator |
| `libdrm` | run | victi-portal | - | linked: XBPS adds it by itself (libdrm) |
| `libglvnd` | run | scaena | `libglvnd` | same (EGL, opened at run time) |
| `libinput` | run | limen | - | linked: XBPS adds it by itself (libinput) |
| `libpipewire` | run | victi-portal | - | linked: XBPS adds it by itself (libpipewire) |
| `libpulse` | run | scaena (optional) | `pulseaudio-utils` | renamed: pactl is in pulseaudio-utils |
| `libxkbcommon` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings | - | linked: XBPS adds it by itself (libxkbcommon) |
| `mesa` | run | limen, victi-portal | - | linked: XBPS adds it by itself (libgbm); Mesa's EGL is in mesa, its drivers in mesa-dri |
| `networkmanager` | run | victi-shell (optional), victi (optional) | `NetworkManager` | renamed |
| `pam` | run | metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings | - | linked: XBPS adds it by itself (pam-libs); /etc/pam.d/login is base-system's |
| `pipewire` | run | victi-portal, victi | `pipewire` | same; started by the user (Void's handbook, PipeWire) |
| `pipewire-pulse` | run | victi | `pipewire` | part of pipewire (pipewire-pulse) |
| `playerctl` | run | victi-session (optional) | `playerctl` | same |
| `polkit` | run | scaena, victi | `polkit` | same; polkitd is a runit service (enable it) |
| `power-profiles-daemon` | run | victi (optional) | `power-profiles-daemon` | same |
| `python` | run | victi-session (optional) | `python3` | renamed |
| `python-gobject` | run | victi-session (optional) | `python3-gobject` | renamed |
| `python-numpy` | run | victi-session (optional) | `python3-numpy` | renamed |
| `python-pillow` | run | victi-session (optional) | `python3-Pillow` | renamed |
| `seatd` | run | limen, victi | - | linked: XBPS adds it by itself (libseat); the seat itself is elogind's or seatd's, enabled by hand |
| `slurp` | run | victi-session (optional) | `slurp` | same |
| `socat` | run | victi-session (optional) | `socat` | same |
| `systemd` | run | victi-shell, victi-greeter, victi-session | - | MISSING: Void has no systemd; systemctl --user and systemd-cat are the init layer's to replace |
| `systemd-libs` | run | limen | - | linked: XBPS adds it by itself (eudev-libudev: libudev) |
| `tesseract` | run | victi-session (optional) | `tesseract-ocr` | renamed |
| `udisks2` | run | victi-session (optional) | `udisks2` | same |
| `upower` | run | victi (optional) | `upower` | same |
| `util-linux` | run | victi-shell | `util-linux` | same |
| `vulkan-driver` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings, victi | - | DIFFERS: no virtual package for it; a driver is chosen by hand: mesa-vulkan-radeon, -intel, -nouveau, or nvidia (nonfree) |
| `vulkan-icd-loader` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings, victi | `vulkan-loader` | renamed |
| `wayland` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-settings | `wayland` | opened at run time by the clients, so named |
| `wf-recorder` | run | victi-session (optional) | `wf-recorder` | same |
| `wireplumber` | run | scaena (optional), victi-shell (optional), victi-portal (optional), victi-session (optional), victi | `wireplumber` | same |
| `wl-clipboard` | run | victi-session (optional) | `wl-clipboard` | same |
| `xdg-desktop-portal` | run | victi-portal, victi | `xdg-desktop-portal` | same |
| `xdg-desktop-portal-gtk` | run | victi-portal, victi | `xdg-desktop-portal-gtk` | same |
| `xdg-utils` | run | scaena (optional), victi-settings (optional), victi | `xdg-utils` | same |
| `xkeyboard-config` | run | victi-settings | `xkeyboard-config` | same |
| `xwayland-satellite` | run | limen (optional), victi | `xwayland-satellite` | same |
| `yt-dlp` | run | victi-session (optional) | `yt-dlp` | same |
| - | build | (base-devel) | `pkg-config` | Void's base-chroot has no pkg-config |
<!-- end of the dependency table -->
