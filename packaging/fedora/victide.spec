# Skeleton, NOT BUILT, and behind the Arch recipe: the %%files lists below name no looks,
# plugins, victi-look/victi-plugin, compat folder, greeter or victi-settings, and the look
# `vitreus` is not made (packaging/README.md, "Fedora"). VictiDE for Fedora from the source tarball of
# packaging/make-source-tarball.sh. Needs Rust >= 1.91 (Fedora 44 / rawhide; older
# releases need rustup or a rust COPR). The crates are vendored offline, one vendor
# directory per program (the parts have separate Cargo.lock files):
#   for d in limen metator scaena victi-shell/supervisor victi-shell/lock victi-portal \
#            victi-config victi-session/launcher; do (cd $d && cargo vendor ../vendor-$(echo $d | tr / -)); done
# Mirror what packaging/aur/victi/PKGBUILD does for the lock files (packaging/arch/locks/).
# VictiDE's version (victi-session's VERSION; the tarball's name) and RPM's form of it, a
# pre-release after a tilde so that it sorts before the release. Both are written by
# victi-session's dev/set-version.
%global vd_version 0.3.0-dev
%global rpm_version 0.3.0~dev

Name:           victide
Version:        %{rpm_version}
Release:        1%{?dist}
Summary:        VictiDE desktop environment (Wayland compositor, window manager, shell)
# victi-* limen metator: GPL-3.0-only; scaena: BSD-3-Clause; limen_* protocols: MIT;
# statically linked crates: see THIRD-PARTY-*.txt (cargo about for the final list)
License:        GPL-3.0-only AND BSD-3-Clause AND MIT AND (MIT OR Apache-2.0) AND Apache-2.0 AND Zlib AND ISC AND Unicode-3.0
URL:            https://github.com/VictiDE/victi-session
Source0:        victide-%{vd_version}.tar.zst
Source1:        victide-%{vd_version}-vendor.tar.zst

BuildRequires:  rust >= 1.91
BuildRequires:  cargo
BuildRequires:  just
BuildRequires:  gcc-c++
BuildRequires:  clang-devel
BuildRequires:  cmake
BuildRequires:  pkgconfig
BuildRequires:  pkgconfig(wayland-client)
BuildRequires:  pkgconfig(xkbcommon)
BuildRequires:  pkgconfig(libinput)
BuildRequires:  pkgconfig(libdrm)
BuildRequires:  pkgconfig(gbm)
BuildRequires:  pkgconfig(libseat)
BuildRequires:  pkgconfig(libudev)
BuildRequires:  pkgconfig(libpipewire-0.3)
BuildRequires:  pam-devel
BuildRequires:  python3
BuildRequires:  systemd-rpm-macros
BuildRequires:  desktop-file-utils

Requires:       %{name}-limen = %{version}-%{release}
Requires:       %{name}-metator = %{version}-%{release}
Requires:       %{name}-scaena = %{version}-%{release}
Requires:       %{name}-shell = %{version}-%{release}
Requires:       %{name}-portal = %{version}-%{release}
Requires:       %{name}-config = %{version}-%{release}
Requires:       %{name}-session = %{version}-%{release}
Requires:       foot
Requires:       xwayland-satellite
Requires:       rsms-inter-fonts
Requires:       pipewire pipewire-pulseaudio wireplumber
Requires:       xdg-desktop-portal xdg-desktop-portal-gtk
Requires:       polkit
Requires:       mesa-vulkan-drivers vulkan-loader
Recommends:     NetworkManager upower brightnessctl

%description
VictiDE is a Wayland desktop: the compositor limen, the window manager metator,
the scene runtime scaena, the shell (bar, notifications, launcher, lock), a
portal backend, a settings schema and the session launcher. This is the
meta package; the parts are sub-packages.

%package limen
Summary:        VictiDE compositor
Requires:       vulkan-loader mesa-vulkan-drivers libseat libinput
Recommends:     xwayland-satellite
%description limen
The VictiDE Wayland compositor (wgpu on Vulkan, DRM, nested and headless backends).

%package metator
Summary:        VictiDE window manager
Requires:       %{name}-limen = %{version}-%{release}
Requires:       %{name}-shell = %{version}-%{release}
%description metator
The VictiDE window manager: scrolling, tiling and stacking; frames, switcher and overview.

%package scaena
Summary:        VictiDE scene runtime (fork of pleamar)
License:        BSD-3-Clause
Requires:       vulkan-loader polkit
%description scaena
The scene runtime that draws the shell: a fork of pleamar by k4ditano.

%package shell
Summary:        VictiDE shell and screen lock
Requires:       %{name}-scaena = %{version}-%{release}
Requires:       %{name}-config = %{version}-%{release}
Requires:       pam rsms-inter-fonts
%description shell
Supervisor, bar, notifications, launcher, window-manager scenes, and victi-lock.

%package portal
Summary:        VictiDE xdg-desktop-portal backend
Requires:       xdg-desktop-portal xdg-desktop-portal-gtk pipewire
%description portal
ScreenCast, Screenshot and Settings portals for VictiDE.

%package config
Summary:        VictiDE default settings and checker
%description config
Default victi.toml, limen.toml, metator.toml, shell.toml and the victi-config tool.

%package session
Summary:        VictiDE session launcher
Requires:       %{name}-limen = %{version}-%{release}
Requires:       %{name}-metator = %{version}-%{release}
Requires:       %{name}-shell = %{version}-%{release}
Requires:       %{name}-portal = %{version}-%{release}
%description session
The session entry for display managers, the launcher and the systemd user units.

%prep
%setup -q -n victide-%{vd_version}
# vendored crates: cargo config per program is written in %%build
%setup -q -T -D -a 1 -n victide-%{vd_version}

%build
export CARGO_TARGET_DIR=$PWD/target
export VICTI_CARGO_FLAGS="--frozen"
export RUSTFLAGS="%{build_rustflags} --remap-path-prefix=$PWD=/build"
# Each program needs `.cargo/config.toml` with the source replacement for its vendor
# directory (cargo vendor prints it); omitted in this skeleton.
cd victi-session && just layout=side build
DESTDIR=$PWD/../stage just layout=side install %{_prefix}
rm ../stage%{_prefix}/share/victi/install-manifest
for c in limen metator scaena victi-shell/supervisor victi-shell/lock victi-portal victi-config victi-session/launcher; do
    python3 packaging/third-party-notices.py --crate ../$c > ../notices-$(echo $c | tr / -).txt
done

%install
cp -a ../stage/. %{buildroot}/
# /etc/pam.d/victi-lock stays where `just install /usr` puts it
# Split into sub-packages by the %%files lists below.

%check
desktop-file-validate %{buildroot}%{_datadir}/wayland-sessions/victi.desktop
# cargo test --release --frozen in limen-protocols, victi-config, metator, victi-shell/*, victi-session/launcher

%files
%license LICENSE

%files limen
%{_bindir}/limen
%files metator
%{_bindir}/metator
%files scaena
%license scaena/LICENSE
%{_bindir}/scaena
%files shell
%{_bindir}/victi-shell
%{_bindir}/victi-lock
%{_datadir}/victi/scenes/
%{_datadir}/victi/wallpapers/
%config(noreplace) %{_sysconfdir}/pam.d/victi-lock
%files portal
%{_prefix}/lib/victi-portal
%{_datadir}/xdg-desktop-portal/portals/victi.portal
%{_datadir}/xdg-desktop-portal/victi-portals.conf
%{_datadir}/dbus-1/services/org.freedesktop.impl.portal.desktop.victi.service
%{_userunitdir}/victi-portal.service
%files config
%{_bindir}/victi-config
%{_datadir}/victi/defaults/
%files session
%{_bindir}/victi-session
%{_datadir}/wayland-sessions/victi.desktop
%{_userunitdir}/victi-session.target

%changelog
* Sun Nov 29 2026 VictiDE packagers - 0.1.0-1
- Skeleton, not built.
