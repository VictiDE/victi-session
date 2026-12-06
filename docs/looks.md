# Looks: whole setups of the desktop, and their package format

Written 2026-12-03 (branch of work of victi-config, victi-shell, victi-session, victi-settings). A **look** is a whole setup of how the desktop looks and, for some, how its shell is built: VictiDE's own look, a variant of it, or another shell (Vitreus) run in scaena's pleamar compatibility mode. Settings → Appearance → Look lists them and applies one; a look comes as a directory, or packed as a `.victilook` file.

Background: the shell's look today (`victi-shell/lib/tokens.scn`, `theme.scn`, `glass.scn`), [look-vitreus.md](look-vitreus.md) (a third-party shell that becomes a look), scaena's `victi/security.md` (permissions) and `victi/compat.md`, victi-shell's `docs/architecture.md` (the supervisor, its parts, the tuned scene copies).

## 1. What a look is

A directory whose root holds `look.toml`. Nothing else is required.

```toml
[look]
id = "victi-classic"            # a slug, or reverse-DNS: org.example.aurora
name = "Victi Classic"
version = "1.0.0"               # X.Y.Z
author = "VictiDE"
licence = "GPL-3.0-only"        # an SPDX expression
description = "The bar as one strip along the edge, denser glass, smaller radii."
kind = "style"                  # style | parts | shell
previews = ["previews/dark.png", "previews/light.png"]

[requires]
victide = ">=0.3.0"             # comparisons joined by commas: ">=0.3.0, <0.4.0"
language = "0.9"                # the lowest scene language its scenes need

[style.tokens]                  # lib/tokens.scn
radius_island = 4
island_gap = 0
bar_strip = 1

[style.glass]                   # lib/glass.scn
tint_island_on = "48%"

[style.colors]                  # lib/theme.scn colour roles, per scheme
fg = { dark = "#f4f6f8", light = "#101317" }

[style.palette]                 # metator's window frames ([theme.palette] names)
border_active = { dark = "#7aa2f7", light = "#2f5fd0" }

[style.motion]                  # limen: springs and animation shaders
spring_stiffness = 900.0
open = "shaders/open.wgsl"

[style.fonts]
icons = "fonts/icons.ttf"       # replaces the shell's icon font (Phosphor's code points)

[[suggest]]                     # settings offered, each applied only if the person says yes
file = "shell.toml"
key = "bar.position"
value = "bottom"
why = "Classic's strip sits at the bottom of the screen."
```

- **id**: lower-case ASCII letters, digits and `-`, in dot-separated labels (`aurora`, `org.example.aurora`), 1–64 bytes. `victi`, `victi-*` and `org.victide.*` are VictiDE's own: they may only be in the system folder, so nothing installed by a user can pass for one.
- **version**: `X.Y.Z`, compared numerically. **requires.victide**: comparisons (`>=`, `>`, `<=`, `<`, `=`) with `X.Y.Z` or `X.Y`, joined by commas. A pre-release of VictiDE (`0.3.0-dev`) counts as its release for this test. **requires.language**: the lowest scene language level (`0.9`); the running scaena's level comes from `scaena --version`. A look that needs a newer VictiDE or language is listed, never applied, and says so ("needs VictiDE 0.4.0 or newer").
- Unknown keys anywhere are an error (as in every VictiDE file), so a typo or a key of a later format is noticed, not ignored.

### The three kinds

| Kind | What it may carry | What it may replace | Logic it may run |
|---|---|---|---|
| **style** | `[style.*]` (tokens, glass, colour roles for dark and light, metator's frame palette, limen's springs and animation shaders, the icon font), previews, a wallpaper, `[[suggest]]`, a lock and login **face** | nothing: the shell's own scenes run, restyled | **none** (checked, below) |
| **parts** | all of style, and its own scenes for named parts of the shell (`[parts.NAME]`) | `bar`, `dock`, `launcher`, `notifications`, `osd`, `session` (the session menu), `widgets`, `player`, `wallpaper`, `clipboard`, `screenshot` | its scenes' Luau, with the permissions each declares (§4) |
| **shell** | all of style, and a whole foreign shell run in pleamar compatibility mode (`[shell]`): entry scenes, satellites, an autostart list, its `bin/` | every replaceable part at once (it says which of VictiDE's stay: `keep`) | its scenes and its own programs in `bin/`, with your rights |

**Never replaceable by any look**: the lock (`victi-lock`), the login screen (`victi-greeter`), the polkit dialog, the network and Bluetooth secret dialog (`netagent`), and the portal's pickers (victi-portal). A look restyles them through its tokens, colours and glass like everything else; for the lock and the login screen a style may also bring a **face** (below). Enforced in code: victi-config refuses a manifest that names one of them under `[parts]` or `[shell] replaces`, refuses a part or shell scene that declares the `polkit`, `netagent`, `auth` or `pairing` services (it would be a second agent or read passwords), and the supervisor runs these parts from VictiDE's own scenes whatever the look (tests: `look::tests::the_lock_and_the_dialogs_are_never_replaced`, `looks::tests::a_shell_look_keeps_the_lock_and_the_dialogs`).

#### `style`

Every value of a style is a literal, written into the shell's design system:

- `[style.tokens]`, `[style.glass]`, `[style.theme]`, `[style.materials]` set a `let` or a `spring` of `lib/tokens.scn`, `lib/glass.scn`, `lib/theme.scn`, `lib/materials.scn` **whose value in that file is one literal**: a number, a percentage, a colour, or a spring's two numbers (`[900, 60]`). The name must exist there and the value must be of the same kind. A `let` that is an expression (`fg = if(contrast_on, …)`) is not settable; the knobs are the literal lets those expressions read (`fg_dark`, `fg_light`, `tint_island_on`…), which the shell's files keep as named literals for that reason.
- `[style.colors] ROLE = { dark = "#…", light = "#…" }` is shorthand for `ROLE_dark` and `ROLE_light` of `lib/theme.scn` (`fg`, `fg_2`, `fg_3`, `edge_line`, `bg`, `surface_0`/`_1`/`_2`, `tone_danger`, `tone_warning`, `tone_success`, `frame_surface`). High contrast keeps its own colours: a look cannot make it less legible.
- The **bar layout preset** is tokens: `bar_strip = 1` draws one strip of glass along the edge behind the islands (the bar before the islands), `island_gap`, `radius_island`, `bar_height`. Which modules go where stays the person's (`[bar] modules_*` in shell.toml).
- `[style.palette]`: metator's frame colours (`surface`, `text`, `border_active`, `border_inactive`, `accent`, `accent2`, `urgent`), a colour or `{ dark, light }`.
- `[style.motion]`: limen's `spring_stiffness`, `damping_ratio`, and the animation shaders `open`, `close`, `resize` (files of the look), `open_duration`, `close_duration`, `open_curve`, `close_curve`.
- `[style.fonts] icons`: a TrueType or OpenType file with Phosphor's code points, used for the shell's glyphs.
- `[style] wallpaper = "wallpapers/x.png"`: a picture the look suggests; offered as a `[[suggest]]` of `wallpaper.path`.
- Material files (`materials/*.wgsl`, limen's `limen_materials_v1` version 5 interface) are carried and checked (`scaena --check` of a probe scene that declares them); the shell's glass draws them where a part names them (a `parts` look's own scenes). The shell's own glass has no material hooks yet.
- `[[suggest]]`: a key of `victi.toml`, `shell.toml`, `metator.toml` or `limen.toml` with a value. **Never applied by itself**: Settings lists them one by one, each with its `why` and the value it would replace, and writes the ones the person ticks (the same validation as any edit; undo works).
- `[face] lock`, `[face] greeter`: a scene for the lock or the login screen **limited to layout and style**: no `.luau`, no `permissions` block, no `service`, no `run`, no `import` outside `lib/` and the face's own folder; it must declare every fact and text the lock's program sets (`lock/src/scene.rs`), and it gets those and nothing else. victi-lock falls back to its own scene if the face does not load. (Format and checks are here; victi-lock does not load faces yet: §9.)

#### `parts`

```toml
[parts.bar]
scene = "bar/bar.scn"          # the part's scene; its folder is copied whole
services = ["clock", "audio", "audio.*", "tray", "tray.*"]   # what its scenes may declare
run = []                       # programs its logic may run (`run: "PROG"` lines)
network = false                # says whether it reaches the network (§4)
why = "a bar with a larger clock"
```

The part's folder replaces the shell's `NAME/` folder in the look's tree (§3), beside the shell's `lib/` (restyled), so a part may import `../lib/tokens.scn` and include `../lib/theme.scn` as the shell's own do, and is fed what the shell's part is fed (facts it does not declare are answered `? …` by scaena and logged once). A bar part that keeps the `// @bar-height` mark gets the room written in like the shell's; one without it keeps its own `reserve:`.

#### `shell`

```toml
[shell]
entry = "vitreus.plm"          # started once per monitor (per_output = true) or once
per_output = false
satellites = ["lockscreen/lockscreen.plm", "desktop/desktop.plm"]   # started once each
autostart = [["bin/vitreus-keep", "desktop/desktopnotes.plm"]]      # programs of its own, no shell
compat = "pleamar"             # scaena's compatibility mode: `scaena --compat pleamar`, `scaena compat-env`
keep = ["notifications", "osd"]   # VictiDE parts that stay (the never-replaceable ones always do)
services = ["…"]               # the union its scenes may declare
run = ["…"]                    # programs its logic may run
network = true
why = "weather, wallpapers from wallhaven"
[shell.suggest]                # offered as [[suggest]], e.g. Vitreus's ten fixed workspaces
fixed_workspaces = 10
[shell.msg]                    # VictiDE's msg orders of a part it replaces, answered by its own command
"launcher toggle" = ["scaena", "--say", "vitreus", "emit launch_toggle"]
"osd volume up" = ["wpctl", "set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"]
```

`[shell.msg]`: the key bindings metator ships send `victi-shell msg` orders (`launcher toggle`, `notifications centre`, `osd volume up`, `session`…); with the part replaced, those orders would reach nothing. A shell look names, for an order whose first word is a part it replaces (not one it keeps), the command that answers it; the supervisor runs it with the look's environment and answers `ok`. Its programs are listed with the rest it runs (§4). The look's own chords are offered as one-binding suggestions: `[[suggest]] file = "metator.toml", key = "bindings", value = { chord = "Super+Space", action = "spawn", command = [...] }` takes the place of the binding of the same chord, the rest of the list kept (victi-config `suggest::binding_chord`, Settings' consent dialog says "The shortcut Super+Space: … (now …)").

The supervisor runs, instead of every replaceable part not in `keep`: `victi-hypr serve` (the `hyprctl` stand-in), then each entry and satellite as `scaena --compat pleamar --scene FILE --no-hud` (one process each, never in VictiDE's hosts: compatibility mode is a process's), then each `autostart` command, all with the environment `scaena compat-env` prints and **the look's `bin/` first on their PATH** (and only theirs: never the session's). They run from a **run copy** of the look's folder (`$XDG_STATE_HOME/victi/look-run/ID`, made again when the installed hash changes), named in `VICTI_LOOK_DIR`, so a shell that writes into its own folder (its palette, its monitor list) writes there and never into the approved install; scenes run by the compat folder's `pleamar` name, so the shell's own keepers find them. Every process of the look carries `VICTI_LOOK_TOKEN`; when the look goes, or the session ends, what still carries it is ended (TERM, then KILL after 2 s). `victi-hypr`'s `dispatch exec` gives that environment only to the look's own programs (a word of the command naming a file of its `bin/`, `pleamar`, `hyprctl`, or the look's folder): an application its launcher starts gets the desktop's environment and outlives the look. Struts come from victi-hypr (`set-struts`), the lock from VictiDE (`pleamar --say lockscreen` is refused by scaena: compat.md), the polkit agent from VictiDE (a shell's own agent program in `bin/` is listed loudly; polkit keeps the first agent of the session, VictiDE's). What a later "Vitreus as a shell look" still needs: §9.

## 2. Where looks live, and the default

- System: `/usr/share/victi/looks/ID/` (packages; `$XDG_DATA_DIRS/victi/looks/ID/`). User: `~/.local/share/victi/looks/ID/` (`$XDG_DATA_HOME`). The user's folder wins for the same id, except for VictiDE's reserved ids, which only the system folder may hold.
- **The default look is `victi`**, a style with nothing in it: VictiDE's look as the shell's files have it. "No look" and the default look are the same code path: a style whose overrides are empty. A missing `[look]` table or `id` means `victi`; a `victi` look that is not installed (a build tree) is the same empty style.
- Shipped: `victi` and `victi-classic` (§7).
- **The person's own tweaks stay theirs.** The accent, the scheme, the font and its size, high contrast, reduced motion (victi.toml `[appearance]`), the bar's modules and every other key of shell.toml, metator.toml and limen.toml stay in their files and lie **over** the look: a look never edits them except through a `[[suggest]]` the person accepted. A frame colour set in victi.toml `[theme.palette]` wins over the look's; a shader set in limen.toml `[motion.shaders]` wins over the look's. Changing or updating the look leaves them as they are.

## 3. Applying a look

`victi.toml`:

```toml
[look]
id = "victi-classic"
```

The supervisor (`victi-shell`, `supervisor/src/looks.rs`) applies it live, **all or nothing**:

1. **Find and read** the look (user folder, then system). Its manifest, its requirements (VictiDE's version, the running scaena's language), its kind's rules (§4: a style holds no logic; a parts or shell look has an approval for exactly this id, version and content hash).
2. **Prepare its tree** in the supervisor's own folder (`$XDG_RUNTIME_DIR/victi-shell-PID/look-N/`): a copy of the shell's scenes with the style's values written into `lib/` (victi-config's `look::style::rewrite`, the line of each `let` rewritten in place so line numbers stay), the icon font copied over, and each `[parts.NAME]` folder in place of the shell's.
3. **Check everything before anything changes**: `scaena --check` of every scene of the tree (the shell's, restyled, and the look's parts) and of a probe scene declaring its materials, against the running scaena; each part scene's `permissions` against what was approved; the shaders through `victi-look check` (naga, limen's limits). Any failure: nothing changes, the reason is said (`msg look apply` answers it, Settings shows it, a notification when it came from an edit of victi.toml).
4. **Swap**: the shell's groups run from the new tree (the tuned copies — bar height, dock sizes, the session menu's countdown — are made again from it; a group whose scene or arguments changed is started again, the others stay); metator gets the look's frame palette with `set-palette` (only the colours victi.toml does not set; again when the scheme changes; `set-palette reset` for a look without one); limen's `[motion]` keys the look sets are written into limen.toml only where the person has set none (each written value is recorded in `$XDG_STATE_HOME/victi/look-state.toml`; on a change of look, a key still holding what the look wrote is taken out, one the person edited since is theirs and left).
5. **Watch, and roll back**: for 20 s (`VICTI_LOOK_TRIAL` seconds in tests) every part the look's tree runs must come up; for the first minute, a part that exits 3 times means it is failing. Either way the previous look is applied again (its tree is kept until the trial ends), `[look] id` in victi.toml is written back, the failure is remembered for this id, version and hash (`look-state.toml`: the next session does not try it again by itself; applying it by hand does), and a notification says why: "The look Victi Classic was turned back: the bar did not start within 20 seconds."

`victi-shell msg look status` (one line of JSON: id, name, version, kind, state `applied`/`trial`/`turned-back`/`refused`, the previous look, the last reason), `msg look apply ID` (checks, applies, writes `[look] id`; answers `ok` or the reason), `msg look revert` (the previous look), `msg look list` (the installed looks as JSON: id, name, version, kind, author, folder, whether it can be applied and why not). The lock (`victi-lock`) reads `[look] id` itself each time it locks and restyles a private copy of its scene the same way, falling back to its own scene on any failure, so a broken look never stands between a person and their unlock. metator's frames take the palette live; their tokens (radii, border width) come from metator's own copy of `wm/` restyled at its start (§9).

## 4. Permissions and trust

- **A style installs and applies without a question**, because it carries no logic, and that is checked, not assumed (`look::scan`): no `.luau`, no scene file outside a face, no executable bit, no `bin/`; only files of these kinds, by extension **and** content: `look.toml`, PNG/JPEG/WebP pictures, TrueType/OpenType fonts, WGSL (`.wgsl`), plain text (`README`, `LICENSE`, `.md`, `.txt`). Shaders: at most 64 KiB, no entry points, resources or overrides, the signature limen expects, validated by naga as limen does (`victi-look check`). A face scene: the rules of §1. Anything else makes the look a `parts` look or an error.
- **A parts or shell look lists exactly what it asks**, shown before it is installed and again before it is first applied:
  - each part's services and programs, as the manifest declares them, **and** as its scenes declare them (`permissions { services: …; run: … }`): a scene that declares more than its part does is refused;
  - the programs its logic runs, found by scanning the Luau for `run("…")` and `spawn("…")` and the scenes' `run:` lines, and, for a shell look, every file of `bin/` ("this look runs its own programs with your rights");
  - **network use**: what the manifest says (`network = true` and its `why`) and what the scan finds: a program known to reach the network (`curl`, `wget`, `aria2c`, `nc`, `ncat`, `ssh`, `scp`, `rsync`, `git`, `http`, `xh`, `yt-dlp`) run by the logic or named in a `bin/` file. A look that says `network = false` and runs one is refused ("says it does not use the network but runs curl"). An interpreter run bare (`sh`, `bash`, `python3`, `lua`, `node`, `perl`) is listed as "can run anything you can".
  - services that are never granted to a look: `polkit*`, `netagent*`, `auth`, `pairing`, and a `say:` aimed at `victi-lock` or the hosts.
- **Approvals** are kept in `$XDG_STATE_HOME/victi/look-approvals.toml`, one entry per look id + version + content hash (SHA-256 over every file's path, executable bit and SHA-256, in path order), with the permissions approved. The supervisor applies a parts or shell look only with an entry matching all three. An update whose permissions are no more than the approved ones is carried over (said in `victi-look install`); one that asks for more must be approved again, its new asks marked. A look edited in place (its hash changed) needs approving again.
- Signature (§5) is shown, never required by default, and never replaces the approval.

## 5. The package: `.victilook`

**A tar archive compressed with zstd** (`application/x-victi-look`, extension `.victilook`). Chosen over zip because a tar entry says its type (regular file, directory, link, device), so refusing links and devices is checking one field, where zip has only optional Unix modes in an extra field; a zip's central directory and its local headers can disagree (the same archive lists different files to different readers), tar has one sequence; tar streams, so size caps hold while reading; zstd is what pacman packages use, fast to unpack, and a stream that grows past the caps is stopped as it decompresses.

Rules (checked by `victi-look verify` and before anything is written by `install`):

- `look.toml` at the root, valid (§1). `files.sha256` at the root: one line per file, `HEX  PATH` (sha256sum's format), sorted by path, every file of the archive but itself and `files.sha256.minisig`, and no file the archive does not have.
- Entries: regular files and directories only. **No** symbolic links, hard links, devices, FIFOs, sparse or GNU long-link entries (pax `path` headers for long names are read). Names: relative, UTF-8, no `..` and no `.` component, no leading `/`, no `\`, no NUL or control characters, no empty component, at most 16 levels and 255 bytes; no two entries with the same name (or names that differ only in case).
- No executables (any `x` bit), except files under `bin/` of a `shell` look, which `verify`, `info` and Settings flag loudly: "this look runs its own programs with your rights". Installed files are 0644 (directories 0755, `bin/` files 0755), whatever the archive says.
- Caps: 16 MiB a file, 64 MiB unpacked in all, 4096 entries; a stream that exceeds one is refused while it is read.
- **No install scripts of any kind.** The format has no hook, no `post_install`, nothing that runs: installing is unpacking checked files into a folder. A look's scenes run only when the look is applied, under §4.
- **Signature, optional**: `files.sha256.minisig`, a minisign signature of `files.sha256`. `verify` says *signed by KEY* (a key in `/etc/victi/look-keys/*.pub` or `~/.config/victi/look-keys/*.pub`, named by its file), *signed by an unknown key ID*, *not signed*, or refuses a signature that does not match. minisign over ssh-sig: one small, fixed format (Ed25519, a key id, a trusted comment), verifiable in pure Rust (`minisign-verify`) without a running agent or an `allowed_signers` file, and the tool is packaged everywhere.

`victi-look` (victi-session's `look/` crate):

| Command | Does |
|---|---|
| `victi-look pack DIR [-o FILE] [--sign SECRET_KEY]` | checks DIR as `verify` would, writes `files.sha256`, signs it with `minisign` if asked, packs `ID-VERSION.victilook` |
| `victi-look verify FILE` | every rule above, the signature, the look's kind rules (§4); prints what it found; status 0 only if it would install |
| `victi-look check DIR\|ID [--scaena PROG]` | the checks the supervisor runs before applying: the manifest, the kind's rules, the shaders with naga, the scenes with `scaena --check` |
| `victi-look install FILE [--system [--root DIR]] [--yes]` | verify, show the permissions (parts, shell), ask (or `--yes`), unpack into `ID.new` beside the target and rename it into place (an update replaces the old folder whole); records the approval |
| `victi-look list [--json]` | installed looks, user and system, with which is active |
| `victi-look info ID\|FILE [--json]` | the manifest, what it changes, its permissions, its signature, whether this VictiDE can apply it |
| `victi-look remove ID` | the user's folder of that look (never a system one; never the active look: apply another first) |
| `victi-look approve ID` | records the approval of the installed look (Settings' consent dialog does this) |
| `victi-look export [-o FILE] [--id ID] [--name NAME]` | the current appearance as a new style look: the active look's style, with victi.toml's `[theme.palette]` as its palette and the person's accent, scheme, font and size as `[[suggest]]`s, packed |

Nothing contacts the network: there is no gallery. A double click on a `.victilook` (the MIME type `application/x-victi-look`, `victi-look-install.desktop`) runs `victi-settings --install-look FILE`, the install dialog.

## 6. Settings

Appearance → **Look** (first on the page; found by "look", "theme", "setup", "style", "skin"):

- a card per installed look: its preview (the dark or light one, as the scheme is), name, author, a kind badge (Style, Parts, Shell), "In use" on the active one, "Needs VictiDE 0.4.0" on one this VictiDE cannot apply (dimmed);
- **Apply** (a parts or shell look first shows its permissions: Apply asks), **Revert to previous**, **Details** (description, licence, version, what it changes, its permissions and signature, its suggestions with a tick each and **Apply ticked suggestions**), **Remove** (user looks, not the active one);
- **Install from file…** (the portal's file chooser), **Export my look…** (saved to the Documents folder, the path shown);
- the install dialog (`victi-settings --install-look FILE`): name, author, kind, signature, and for parts and shell looks every permission (new ones marked on an update), Install / Cancel;
- every control is a row of the page: Tab, arrows, Enter and Escape reach all of it; no logo (the logo is About's).

## 7. The two looks VictiDE ships

- **`victi`** (VictiDE): the shell's own look. Empty style; a preview of each scheme.
- **`victi-classic`** (Victi Classic): the same parts, set differently through tokens and the layout preset alone: the bar as one strip of glass along the edge (`bar_strip`), islands flush with it and squarer (`radius_island` 4, `island_gap` 2), denser glass (islands, sheets and the dock tinted more and dimmed less), smaller panel radii, quicker springs, a cooler frame palette. Style only: it installs and applies without a question.

## 8. Tests

- victi-config: manifests (each kind, every refusal), version ranges, the style rewrite (only literal lets, kinds, line numbers kept), the scan (logic in a style, run targets and network programs, never-granted services, a part asking more than declared), the content hash, approvals and carrying them over, the never-replaceable parts, `[look] id` in victi.toml.
- victi-look: archive safety (traversal, absolute names, links, hard links, devices, oversized files and totals, too many entries, executables outside a shell's `bin/`, a hash that does not match, a file missing from `files.sha256` or one too many, duplicates), signatures (good, unknown key, tampered), install and update (atomic, permissions carried or asked), remove, export round trip, shader checks.
- victi-shell supervisor: the look's tree, apply and swap, a look whose bar does not start (rolled back, victi.toml written back, the failure remembered, a notification), a part that keeps exiting, a shell look's plan (the lock and the dialogs kept, compat environment, `bin/` on PATH for its processes only).
- victi-shell e2e `--looks`: Victi Classic applied: the bar's geometry and colours change as declared; wake-ups at rest unchanged; the polkit dialog still VictiDE's, in the look's colours; the lock's scene restyled.
- victi-settings e2e: install from a file with the consent dialog, apply (the bar changes), revert, remove, export.

## 9. Not done yet, and what Vitreus as a shell look needs

Kept up to date here as work lands.

- metator's frames take the look's palette live; their tokens only at metator's next start (metator loads its scenes once).
- The login screen reads the system's `/etc/victi/victi.toml`; it is restyled by system looks only, at its next start (it runs as the `greeter` user).
- Faces: the format and its checks exist; victi-lock and victi-greeter do not load a face yet.
- The portal's pickers are victi-portal's own drawing: not restyled by looks yet.
- **Vitreus as a `shell` look**: a separate package, `victi-look-vitreus`, made by `looks/vitreus/build.sh` from a pinned upstream commit; what runs, what differs and why, the patches and the helpers: [look-vitreus.md](look-vitreus.md).
