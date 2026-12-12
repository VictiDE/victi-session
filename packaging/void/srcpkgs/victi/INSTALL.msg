VictiDE on Void Linux is EXPERIMENTAL: read /usr/share/doc/victi/README.voidlinux.
A session needs, as root:
  - D-Bus and a seat: ln -s /etc/sv/dbus /etc/sv/elogind /etc/sv/polkitd /var/service/
    (elogind also gives XDG_RUNTIME_DIR; with seatd alone, something else must)
  - a Vulkan 1.3 driver: xbps-install mesa-vulkan-radeon (or -intel, -nouveau)
Starting the session still expects systemd's user manager, which Void does not
have: the README says what works and what does not yet.
