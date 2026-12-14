# VictiDE for Nix: a SKELETON, NOT TESTED (no Nix on the machines where this was written),
# and behind the Arch recipe: no plugins, victi-look/victi-plugin, compat folder, greeter,
# victi-settings or the look `vitreus` (packaging/README.md, "NixOS").
#
# The eight repositories depend on each other by relative path, so the build source is
# one tree with them side by side; the flake takes each repository as a (non-flake)
# input and assembles that tree. Pin the inputs to the revisions of the working set
# (victi-session's repos/) with `nix flake lock` after editing the URLs, or:
#   nix flake lock --override-input limen github:VictiDE/limen/<rev> ...
# The repositories are private until released: use `git+ssh://git@github.com/VictiDE/limen`.
#
# Expect to fix: cargoLock outputHashes (none are needed while every dependency is a
# registry crate), `buildInputs` of the part that fails first, and the lock files: the
# locks of metator, victi-shell/supervisor and victi-config do not hold for the working
# set (see packaging/arch/locks); copy those here as `locks/` and use them.
{
  description = "VictiDE: the desktop, built from the eight repositories side by side";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    limen = { url = "git+ssh://git@github.com/VictiDE/limen"; flake = false; };
    limen-protocols = { url = "git+ssh://git@github.com/VictiDE/limen-protocols"; flake = false; };
    metator = { url = "git+ssh://git@github.com/VictiDE/metator"; flake = false; };
    scaena = { url = "git+ssh://git@github.com/VictiDE/scaena"; flake = false; };
    victi-shell = { url = "git+ssh://git@github.com/VictiDE/victi-shell"; flake = false; };
    victi-portal = { url = "git+ssh://git@github.com/VictiDE/victi-portal"; flake = false; };
    victi-config = { url = "git+ssh://git@github.com/VictiDE/victi-config"; flake = false; };
    victi-session = { url = "git+ssh://git@github.com/VictiDE/victi-session"; flake = false; };
  };

  outputs = { self, nixpkgs, ... }@inputs:
    let
      version = "0.3.0-dev";
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      lib = pkgs.lib;

      # The side-by-side tree: ../limen-protocols etc. resolve inside it.
      tree = pkgs.runCommand "victide-src" { } ''
        mkdir $out
        ${lib.concatMapStrings (n: "cp -r ${inputs.${n}} $out/${n}\n")
          [ "limen" "limen-protocols" "metator" "scaena" "victi-shell" "victi-portal" "victi-config" "victi-session" ]}
        chmod -R u+w $out
      '';

      # Libraries the programs open at run time (wgpu loads Vulkan, EGL; wayland-client's
      # `system` feature loads libwayland), so they go into the RPATH.
      runtimeLibs = with pkgs; [ vulkan-loader wayland libxkbcommon libglvnd mesa pipewire libseat libinput systemd ];

      nativeBuildInputs = with pkgs; [ pkg-config rustPlatform.bindgenHook cmake python3 ];
      buildInputs = with pkgs; [
        wayland libxkbcommon libinput libdrm libgbm libseat systemd pipewire pam
        vulkan-loader libglvnd fontconfig
      ];

      # One program of the tree; dir is its crate directory below the tree.
      mkPart = { pname, dir, lockFile ? "${tree}/${dir}/Cargo.lock", extra ? { } }:
        pkgs.rustPlatform.buildRustPackage ({
          inherit pname version nativeBuildInputs buildInputs;
          src = tree;
          sourceRoot = "${tree.name}/${dir}";
          cargoLock.lockFile = lockFile;
          doCheck = false; # tests need lavapipe and sockets; run `just check` in a devShell
          postFixup = ''
            for b in $out/bin/*; do
              [ -f "$b" ] && patchelf --add-rpath ${lib.makeLibraryPath runtimeLibs} "$b" || true
            done
          '';
        } // extra);

      limen = mkPart { pname = "limen"; dir = "limen"; };
      metator = mkPart { pname = "metator"; dir = "metator"; };
      scaena = mkPart { pname = "scaena"; dir = "scaena"; };
      victi-shell = mkPart { pname = "victi-shell"; dir = "victi-shell/supervisor"; };
      victi-lock = mkPart { pname = "victi-lock"; dir = "victi-shell/lock"; };
      victi-portal = mkPart { pname = "victi-portal"; dir = "victi-portal"; };
      victi-config = mkPart { pname = "victi-config"; dir = "victi-config"; };
      victi-session = mkPart { pname = "victi-session"; dir = "victi-session/launcher"; };

      # Binaries, then what `just install` adds: scenes, defaults, desktop and unit files.
      victide = pkgs.stdenvNoCC.mkDerivation {
        pname = "victide";
        inherit version;
        src = tree;
        dontBuild = true;
        passthru.providedSessions = [ "victi" ]; # services.displayManager.sessionPackages
        installPhase = ''
          runHook preInstall
          mkdir -p $out/bin $out/lib $out/share
          for p in ${limen} ${metator} ${scaena} ${victi-shell} ${victi-lock} ${victi-config} ${victi-session}; do
            cp -r $p/bin/* $out/bin/
          done
          install -Dm755 ${victi-portal}/bin/victi-portal $out/lib/victi-portal

          # Scenes: what build/justfile's scene_files copies (the scene sources only).
          # tests/ holds the end-to-end test's own scenes: never installed; looks/ (the
          # looks it ships, whose faces are scenes) goes to share/victi/looks, below.
          for d in victi-shell/*/; do
            d=''${d%/}
            [ "$(basename $d)" != tests ] && [ "$(basename $d)" != looks ] || continue
            [ -n "$(find $d -name '*.scn' -print -quit)" ] || continue
            (cd $d && find . -type f \( -name '*.scn' -o -name '*.luau' -o -name '*.wgsl' -o -name '*.png' -o -name '*.svg' \
               -o -name '*.ttf' -o -name '*.otf' -o -name '*.LICENSE.txt' \) -exec install -Dm644 {} $out/share/victi/scenes/$(basename $d)/{} \;)
          done
          # The wallpapers victi-shell ships, beside the scenes where it looks for them.
          install -Dm644 -t $out/share/victi/wallpapers victi-shell/wallpapers/*.png
          # The looks it ships (victi, victi-classic, victi-planum, victi-vitrum), where victi-config reads looks.
          mkdir -p $out/share/victi && cp -r victi-shell/looks $out/share/victi/looks
          install -Dm644 -t $out/share/victi/defaults victi-config/defaults/*.toml

          # The session entry; the launcher finds the parts next to itself.
          install -Dm644 victi-session/data/victi.desktop $out/share/wayland-sessions/victi.desktop
          install -Dm644 victi-session/data/systemd/victi-session.target $out/lib/systemd/user/victi-session.target

          # The portal's files with this prefix instead of /usr.
          pd=victi-portal/data
          install -Dm644 $pd/victi.portal $out/share/xdg-desktop-portal/portals/victi.portal
          install -Dm644 $pd/victi-portals.conf $out/share/xdg-desktop-portal/victi-portals.conf
          substitute $pd/org.freedesktop.impl.portal.desktop.victi.service \
            $out/share/dbus-1/services/org.freedesktop.impl.portal.desktop.victi.service \
            --replace-fail /usr/lib/victi-portal $out/lib/victi-portal
          substitute $pd/victi-portal.service $out/lib/systemd/user/victi-portal.service \
            --replace-fail /usr/lib/victi-portal $out/lib/victi-portal
          runHook postInstall
        '';
        meta = {
          description = "VictiDE desktop environment";
          license = [ lib.licenses.gpl3Only lib.licenses.bsd3 lib.licenses.mit ];
          platforms = [ "x86_64-linux" ];
        };
      };
    in
    {
      packages.${system} = {
        inherit limen metator scaena victi-shell victi-lock victi-portal victi-config victi-session victide;
        default = victide;
      };

      # NixOS: services.displayManager.sessionPackages = [ victide ]; the PAM service of the lock
      # and the portal configuration are the module's job (below); the rest is the packages'.
      nixosModules.default = { config, lib, pkgs, ... }: {
        options.programs.victide.enable = lib.mkEnableOption "the VictiDE desktop";
        config = lib.mkIf config.programs.victide.enable {
          services.displayManager.sessionPackages = [ self.packages.${pkgs.system}.victide ];
          environment.systemPackages = [ self.packages.${pkgs.system}.victide pkgs.foot pkgs.xwayland-satellite pkgs.inter ];
          security.pam.services.victi-lock = { }; # `auth include login`, as pam.d/victi-lock
          xdg.portal.enable = true;
          xdg.portal.extraPortals = [ pkgs.xdg-desktop-portal-gtk self.packages.${pkgs.system}.victide ];
          services.pipewire = { enable = true; pulse.enable = true; wireplumber.enable = true; };
          security.polkit.enable = true;
          hardware.graphics.enable = true;
          services.dbus.packages = [ self.packages.${pkgs.system}.victide ];
        };
      };

      devShells.${system}.default = pkgs.mkShell {
        inherit nativeBuildInputs buildInputs;
        packages = with pkgs; [ cargo rustc clippy rustfmt just foot xwayland-satellite ];
        LD_LIBRARY_PATH = lib.makeLibraryPath runtimeLibs;
      };
    };
}
