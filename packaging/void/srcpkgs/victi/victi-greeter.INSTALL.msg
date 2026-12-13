victi-greeter is installed but NOT enabled; nothing was configured.
To use it as your login screen, as root (read
/usr/share/doc/victi-greeter/README.voidlinux first):
  1. greetd's configuration from the example (VT 7, user _greeter):
       cp /etc/greetd/config.toml /etc/greetd/config.toml.orig
       install -m644 /usr/share/victi/greeter/greetd-config.toml \
           /etc/greetd/config.toml
  2. elogind and D-Bus running (or seatd: see the example's comments):
       ln -s /etc/sv/dbus /var/service/
       ln -s /etc/sv/elogind /var/service/
  3. Replace your display manager (this ends its sessions: log out first):
       rm /var/service/<your-display-manager>
       ln -s /etc/sv/greetd /var/service/
Back: rm /var/service/greetd; ln -s /etc/sv/<your-display-manager> /var/service/
