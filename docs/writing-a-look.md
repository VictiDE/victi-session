# Writing a look

A look is a folder with a `look.toml` in it (the format: [looks.md](looks.md)). This guide makes a style, the kind most looks are: it changes how the shell's own parts look and holds no program, so anyone can install it without a question.

## 1. Start from a shipped look

```sh
cp -r /usr/share/victi/looks/victi-classic ~/.local/share/victi/looks/dusk
```

The folder's name is the look's id. Edit `look.toml`:

```toml
[look]
id = "dusk"
name = "Dusk"
version = "1.0.0"
author = "Your Name"
licence = "CC-BY-4.0"
description = "Warm, low glass for the evening."
kind = "style"
previews = ["previews/dark.png", "previews/light.png"]

[requires]
victide = ">=0.3.0"
language = "0.9"
```

Ids `victi`, `victi-*` and `org.victide.*` are VictiDE's own; pick another (a slug like `dusk`, or reverse-DNS like `org.example.dusk`).

## 2. Set values of the shell's design system

The shell's look lives in four files of `/usr/share/victi/scenes/lib/`: `tokens.scn` (radii, spacing, type, springs, the bar's layout preset), `glass.scn` (each glass's tint, dim and lift), `theme.scn` (the colour roles, dark and light) and `materials.scn`. A style may set any `let` or `spring` of them whose value there is **one plain value**: read the file, find the name, write a value of the same kind.

```toml
[style.tokens]
radius_island = 6        # a number
island_gap = 6
bar_strip = 0            # 1: one strip of glass along the edge behind the islands
motion_smooth = [700, 52.9]   # a spring: stiffness, damping (2·√stiffness never bounces)

[style.glass]
tint_island_on = "40%"   # a percentage
dim_island_on = "55%"

[style.colors]           # each role for the dark and the light scheme
fg = { dark = "#f6efe6", light = "#1d1712" }
surface_0 = { dark = "#1e1814", light = "#fffaf4" }

[style.palette]          # the window frames
border_active = { dark = "#e0a458", light = "#a3651e" }
```

What a style cannot do, on purpose: change an expression (`fg = if(…)` is not settable; its plain parts `fg_dark`, `fg_light` are), make high contrast less legible (its colours are separate), or add logic of any kind. The accent, the font and the text size are the person's (victi.toml): offer them as suggestions instead.

## 3. Window animations and the icon font

```toml
[style.motion]
spring_stiffness = 700.0
open = "shaders/open.wgsl"     # limen's animation shaders: limen's docs/animation-shaders.md
open_duration = 300

[style.fonts]
icons = "fonts/icons.ttf"      # Phosphor's code points
```

Shaders are checked as limen checks them (`victi-look check dusk`). A key the person set in limen.toml wins over the look's.

## 4. Suggestions

```toml
[[suggest]]
file = "shell.toml"
key = "bar.position"
value = "bottom"
why = "Dusk's bar sits at the bottom."
```

Each is offered after the look is applied, one at a time, and written only if the person says yes.

A key binding is suggested one at a time too: its value is the one binding, and it takes the place of the binding of the same chord (the rest of the list is the person's):

```toml
[[suggest]]
file = "metator.toml"
key = "bindings"
value = { chord = "Super+Space", action = "spawn", command = ["scaena", "--say", "dusk", "emit launch"] }
why = "Dusk's launcher on Super+Space."
```

## 5. A face for the lock and the login screen

A style may bring a **face**: a scene the lock (`victi-lock`) or the login screen (`victi-greeter`) shows **under** its own password field or login card. A face is layout and style only: the clock, the date, the picture of the person, the battery, the messages, the keyboard layout, what is done with the wallpaper, and where the field goes. Everything that decides anything stays the program's own and is never the face's: the password field (a rectangle the program draws itself, above the face), what is typed, the PAM or greetd conversation, the count of failures and the waits, whether the screen is locked, every button. The face gets no key and no pointer event: its surface takes no input, and what is typed, or how much, is never told to it.

```toml
[face]
lock = "face/lock.scn"
greeter = "face/greeter.scn"
```

Each scene goes in a folder of its own (`face/`) with what it uses: other scenes it includes, PNG, JPEG or WebP pictures, WGSL shaders, text. It is compiled beside a copy of the shell's `lib/` (with the look's style written in), so it imports `"../lib/tokens.scn"` and includes `"../lib/theme.scn"` as the shell's scenes do.

### The contract

The program tells the face these values, read-only, and nothing else. Declare the ones you use with the names below (a name the program does not set stays at the value you declared; one the scene does not declare is not sent); the theme's facts and texts (`scheme`, `accent`, `ink`, `font`, `high_contrast`, `contrast_on`, …, as `lib/theme.scn` declares them) come too.

The lock (`victi-config`'s `look::face::LOCK_FACTS`, `LOCK_TEXTS`):

| Name | Kind | What |
|---|---|---|
| `ow`, `oh` | fact | this monitor's size, logical pixels (a face runs once per monitor) |
| `fx`, `fy`, `fw`, `fh` | fact | where the lock's field is on this monitor: the face draws around it, never on it |
| `phase` | fact | `entry`, `checking`, `failed`, `waiting` (the delay after failures), `unlocked` |
| `caps`, `layouts` | fact | Caps Lock is on; the keymap has more than one layout |
| `user_has_face` | fact | the user has a picture (`user_face`) |
| `battery.present`, `battery.level`, `battery.charging` | fact | the machine's battery (not a mouse's), 0–100 |
| `wall.kind`, `wall.r`, `wall.g`, `wall.b`, `wall.contain` | fact | the wallpaper: a colour (`kind` 1, its channels) or a picture (`kind` 2, `wall.file`, contained or covering) |
| `clock_text`, `date_text` | text | the time and the date, in the person's locale |
| `user_name`, `user_initials` | text | who is locked |
| `user_face`, `wall.file` | text | paths of pictures, only for `image NAME = from user_face` / `from wall.file` |
| `message` | text | "Wrong password", the countdown, "Checking…" |
| `layout_name` | text | the layout in use |

The login screen (`GREETER_FACTS`, `GREETER_TEXTS`): `ow`, `oh`; `form` (the login card is on this monitor) and `cx`, `cy`, `cw`, `ch` (where it is); `caps`, `layouts`; `busy` (greetd is thinking), `failed` (the last answer was refused); the `wall.*` facts; `clock_text`, `date_text`, `user_name`, `user_initials` (the person picked), `host_name`, `layout_name`, `wall.file`.

What the face must provide: a scene with `surface { size: full, full }` that draws something on every monitor; nothing else is required. The lock's own face is always underneath, so a face that draws nothing shows the lock's backdrop. It may ask where the program's part goes by setting these `let`s to plain numbers:

| `let` | For | Read as |
|---|---|---|
| `field_x`, `field_y` | lock and login screen | the field's (the card's) middle, a fraction of the monitor's width and height, held to 0.1–0.9 |
| `field_w`, `field_h` | lock | the field's size in logical pixels at the default text size, held to 200–640 and 36–72 |

The lock and the login screen keep what they draw on the monitor and, for the login screen, clear of its bar. With a face, the lock does not draw its clock, date, picture, name, message and hints, and the login screen not its clock and date: those are the face's to draw.

### What a face cannot do

Checked when the look is installed (`victi-look verify`, `install`), when it is applied, and again when the lock or the login screen loads the face; the check reads the scene word by word, outside comments and strings:

- no logic: no `.luau` file in the face's folder, no `permissions`, `service`, `model`, `run`, `spawn`, `launch`, `sys`, `files`, `stream`, `network`, `say`, `emit`, `quit`, and none of the effects on windows and workspaces (`send`, `workspace`, `float`, …);
- no input and no surface of its own: no `input`, `keyboard`, `gesture`, `popup`, `terminal`, `window`, `captures`, no named `surface`, no `on key`, no `on submit`, no `cursor.x`;
- imports and includes only of `../lib/…` and files in its own folder: no `lib:` or `pleamar:` library by name, no absolute path, no `..` beyond `lib/`;
- pictures only from its folder or from `user_face` and `wall.file`: no `icon`, no `pixels`, no SVG `figure`, no `material`; no file in its folder that is not a scene, a picture, a shader or text;
- shaders through a subset (`shader NAME = file "x.wgsl"`): at most 64 KiB, exactly one `fn shade(s: Shader) -> vec4<f32>`, no `loop`, `for` or `while`, no `@group`, `@binding`, entry points, `storage`, `uniform`, `workgroup`, `override`, no `behind`;
- sizes: a scene at most 256 KiB, a `repeat` at most 1024 turns, at most 64 files and 16 MiB in the face's folder.

When a face runs: it is compiled first by a process of its own, given 3 seconds (a compiler that panics or never returns refuses the face, not the lock); then, while shown, a frame that takes longer than 500 ms three times in a row, or a face that stops, is taken away at once (its surface destroyed): the program's own face is underneath and shows, and the log says why (`victi-lock: the face of the look ID is taken away: …; the lock's own face`). A face edited in place after it was checked is checked again before a lock shows it and refused if it changed. The lock checks and loads the face when the look is applied, not when the screen locks, so locking is as quick as without one.

### The login screen's face is the administrator's

The login screen runs as greetd's `greeter` user and never takes a person's look: a face is shown there only when an administrator chose a system look's face:

```sh
sudo victi-look install dusk-1.0.0.victilook --system     # into /usr/share/victi/looks
sudo victi-greeter-session set-face dusk                  # checked; /etc/victi/greeter-face.toml
sudo victi-greeter-session set-face none                  # its own face again
```

`set-face` checks the face as `verify` does and writes the look's id and the hash of the face's files; a face whose files changed since is not shown until it is chosen again. Nothing runs as root but this check and the write; applying a look as a person changes nothing there.

### A complete face

`face/lock.scn` of a look `dusk`: the time large in the middle of the upper third, the date under it, the person's picture and name above the field, which it asks for a little lower and narrower than the lock's own; the message under the field in red when the password was wrong; a battery in the corner.

```text
language 0.9
import "../lib/tokens.scn"
import "../lib/controls.scn"
import "../lib/lockface.scn"

scene DuskLock {
    surface { size: full, full }
    include "../lib/theme.scn"

    fact ow = 0
    fact oh = 0
    fact fx = 0
    fact fy = 0
    fact fw = 0
    fact fh = 0
    fact phase: entry | checking | failed | waiting | unlocked = entry
    fact caps = false
    fact user_has_face = false
    fact battery.present = false
    fact battery.level = 0
    text clock_text = "--:--"
    text date_text = ""
    text user_name = ""
    text user_initials = ""
    text user_face = ""
    text message = ""
    image me = from user_face, 0, 0

    let field_y = 0.66
    let field_w = 300

    let wrong = phase == failed or phase == waiting
    let red = if(scheme == light, #b3261e, #ff8a80)

    // A warm wash over the lock's backdrop.
    box { from: 0, 0; size: ow, oh; color: #3a1d0e; opacity: if(contrast_on, 0%, 35%) }

    text clock_text { tabular: true
        at: ow / 2, oh * 0.28
        anchor: center center
        size: max(round(oh * 0.14), size_body * 4)
        weight: weight_strong
        color: ink
        family: font
    }
    text date_text {
        at: ow / 2, oh * 0.28 + max(round(oh * 0.14), size_body * 4) * 0.7
        anchor: center top
        size: size_large
        color: ink
        family: font
    }

    group {
        move: fx + fw / 2 - 32, fy - 64 - space_6
        Avatar(64, user_initials, me, user_has_face)
    }
    text user_name {
        at: fx + fw / 2, fy - space_4
        anchor: center bottom
        size: size_title
        color: ink
        family: font
    }
    text message {
        at: fx + fw / 2, fy + fh + space_4
        anchor: center top
        size: size_small
        color: if(wrong, red, ink)
        family: font
    }
    text "Caps Lock is on" {
        at: fx + fw / 2, fy + fh + space_4 + size_small * 1.8
        anchor: center top
        size: size_small
        color: ink
        family: font
        show: caps
    }
    text "{battery.level} %" {
        at: ow - space_6, space_6
        anchor: right top
        size: size_small
        color: ink
        family: font
        show: battery.present
    }
}
```

Check it as a person installing it would (`victi-look check dusk`), then lock (`loginctl lock-session`): the lock logs `the face of the look dusk is ready` when the look is applied, or why it was refused. Victi Classic's faces (`/usr/share/victi/looks/victi-classic/face/`) are complete examples too.

## 6. Try it

```sh
victi-look check dusk                 # the manifest, the files, the shaders
victi-shell msg look apply dusk       # checked whole, applied, tried
victi-shell msg look status
victi-shell msg look revert
```

If a part does not come up the shell turns the look back by itself and says why (`msg look status`). Take previews of each scheme (`victi-shell msg screenshot output`), scale them to about 960 × 540 and put them in `previews/` (VictiDE's own looks' are made by victi-shell's `tests/e2e/render-previews`).

## 7. Pack and share

```sh
victi-look pack ~/.local/share/victi/looks/dusk         # dusk-1.0.0.victilook
victi-look pack ~/.local/share/victi/looks/dusk --sign ~/.minisign/minisign.key
victi-look verify dusk-1.0.0.victilook
```

A package is a zstd-compressed tar with `files.sha256` (and its minisign signature, if signed). It holds files and folders only: no links, no programs (except a shell look's `bin/`), no install scripts. People who trust your key put your `minisign.pub` in `~/.config/victi/look-keys/`.

## Parts and shells

A `parts` look also brings scenes for named parts (`[parts.bar] scene = "bar/bar.scn"`, the scene named as the shell's own: `bar.scn`, `dock.scn`, `launcher.scn`…), each declaring the services and programs its scenes use and whether it reaches the network. The lock, the login screen, the polkit dialog, the network dialog and the portal's pickers are never replaced. A `shell` look runs a whole pleamar shell in compatibility mode (`[shell] entry`, `satellites`, `autostart`, its `bin/` on its own PATH). Both are listed with what they ask before anyone installs or applies them: ask for what you need and say why. A shell that replaces a part VictiDE's own bindings talk to (`victi-shell msg launcher toggle`, `osd volume up`…) says what answers those orders in `[shell.msg]` (looks.md §1); `looks/vitreus/` in victi-session is a whole example.

## Glass of your own in a parts or shell look

A scene's body with `glass:` can be drawn by limen with a material of the look's (`material ripple = file "ripple.wgsl" { … }` and `material: ripple(…)` on the body; scaena's `victi/materials.md`). What it costs is the look's to keep low:

- **Reading the time makes frames.** A material that reads `m.time` is animated: limen draws a frame each refresh while it is shown. With `limen_materials_v1` version 6 (`scaena --say NAME glass` says which version the compositor offers) a slow movement can be paced instead: `const MATERIAL_FPS: f32 = 20.0;` in the material (1 to 30) makes limen move its time in steps of 1/20 s and draw only as often, and never while the output is off, covered or locked. `material_time()` is that time, also in `material_outline`, so an edge can move with it.
- **Still while it is not moving.** A paced material with `const PLEAMAR_MOVES_WITH_GROUP: bool = true;` is sent as a still one while the group with a `shader:` it moves with is not there (its box 0 wide), so it costs nothing at rest.
- **Outlines.** A body's own outline (`material_outline`) holds 122 slots at version 6, 58 at version 5: a box or an ellipse takes one, a path one plus one for every four of its points. A body with more on the surface at once goes back to blur strips and says so (`scaena --check`, `--say NAME glass`). A text's letters are always scaena's own glass.
- **Below version 6** a paced material is sent without its pace and its time stands at 0: write it so it looks right standing still. `looks/vitreus/files/waveglass.wgsl` is an example of all of this (the Frame layout's ripple).
