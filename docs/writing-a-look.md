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
tint_island_on = "40%"   # a percentage, for both schemes
tint_sheet_on = { dark = "62%", light = "80%" }   # or one for each scheme
dim_island_on = "55%"    # the dark scheme's only: what shows through, darkened
lift_island_on = "60%"   # the light scheme's only: what shows through, lightened

[style.colors]           # each role for the dark and the light scheme
fg = { dark = "#f6efe6", light = "#1d1712" }
surface_0 = { dark = "#1e1814", light = "#fffaf4" }

[style.palette]          # the window frames
border_active = { dark = "#e0a458", light = "#a3651e" }
```

The overview (every workspace zoomed out over the wallpaper) has tokens of its own, `ov_*`: its panels' corners, light, hairline and shadow, the ring round the focused window, solid or glass labels, and how much the wallpaper behind is darkened and blurred (docs/looks.md lists them). Its labels must read at 4.5:1 over a light and a dark wallpaper: victi-shell's `tests/e2e/run.py --legibility` measures them.

A glass's tint and highlight may differ by scheme (`{ dark = …, light = … }`, as a colour role): a look whose light glass is meant for light wallpapers can be clearer there, or fuller where its dark words must read over a dark picture. lib/glass.scn keeps each of those as a pair, `NAME_dark` and `NAME_light`; one value sets both.

What a style cannot do, on purpose: change an expression (`fg = if(…)` is not settable; its plain parts `fg_dark`, `fg_light` are), make high contrast less legible (its colours are separate), or add logic of any kind. The accent, the font and the text size are the person's (victi.toml): offer them as suggestions instead.

## 3. Window animations and the icon font

```toml
[style.motion]
spring_stiffness = 700.0
workspace = "fade"             # switching workspace: "slide" (the default), "fade" or "none"
open = "shaders/open.wgsl"     # limen's animation shaders: limen's docs/animation-shaders.md
open_duration = 300

[style.fonts]
icons = "fonts/icons.ttf"      # Phosphor's code points
```

Shaders are checked as limen checks them (`victi-look check dusk`). A key the person set in limen.toml wins over the look's.

### Transitions every look gets

The shared parts draw three transitions, so a look has them without doing anything, and restyles them through the values above and its tokens:

- **Switching workspace** (metator): the outgoing and incoming workspaces' windows move as one, with the spring of `[style.motion]` (`spring_stiffness`, `damping_ratio`), in the kind `workspace` says. The bar, panels and the wallpaper are not part of it. A parts or shell look that switches workspaces through metator (as Vitreus does, through `victi-hypr`) gets it too; one that draws a switch of its own should set `workspace = "none"`.
- **The lock coming in** (victi-lock): its scene comes out of black with `motion_smooth` from `lib/tokens.scn`, so `[style.tokens] motion_smooth = [600, 49]` changes its pace; a face shown under the field comes after it.
- **The lock going** (limen): the lock's last picture fades out over the desktop, for `close_duration` (at most 300 ms) along `close_curve`.

### Effects of your own

`[effects]` gives limen shaders for fixed hooks: a window opening, closing, resizing, minimised and restored, sent to another workspace, taking the keyboard, dragged, a workspace switch, the lock's entrance and the unlock, and every window all the time (a post-process). Each is data: a WGSL file of the look (or one limen ships), its timing, up to 16 numbers, and for a hook of one window the windows it applies to.

```toml
[options.dissolve]                 # shown on Settings' Appearance page, under the look
kind = "slider"
label = "Grain"
min = 1
max = 8
step = 1
default = 4

[effects.close]
shader = "fx/close.wgsl"           # fn close_color(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32>
duration = 350                     # ms, 50 to 1500
curve = "ease-out"
params = [0.9, "option:dissolve"]  # anim.params[0].x, anim.params[0].y
windows = [{ app_id = "org.example.*" }]

[effects.workspace]
shader = "builtin:glide"           # limen's own glide; also push, scale-fade-open, scale-fade-close,
                                   # dissolve-close, genie-minimize, genie-restore, wobbly

[effects.move]
shader = "builtin:wobbly"
grid = 12                          # a deformation's grid, 2 to 32 a side
stiffness = 300.0
damping = 0.5
```

```wgsl
// fx/close.wgsl: the window shrinks to params[0].x of its size and fades.
fn close_color(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32> {
    let s = mix(1.0, anim.params[0].x, anim.progress);
    let from_centre = (coords - vec2<f32>(0.5)) / s + vec2<f32>(0.5);
    return window_picture(from_centre) * (1.0 - anim.progress);
}
```

`coords` run from 0 to 1 over the window; `window_picture` is the window as drawn (premultiplied, linear light, transparent outside), `window_prev_picture` the picture before (a resize's old size, a switch's outgoing workspace). `anim` also gives `progress_raw`, `time`, `seed`, the sizes, `focused`, the window's and the output's rectangles, `origin`, `direction` and the look's palette (`accent`, `fg`, `bg`, `surface`, `edge`, `danger`, `warning`, `success`). The whole contract, the deformations and the limits (16 picture reads a pixel, 64 steps a loop, 256 for loops inside each other, 8192 statements, 64 KiB): limen's docs/animation-shaders.md, "A look's effects". `victi-look check` refuses a shader limen would refuse, with its line; limen draws its own for a hook whose effect it refuses, whose pipeline is not made yet, or whose frames take more than its GPU budget (said once in the log, for the rest of the session).

The person chooses, per hook, the look's effect or VictiDE's own (Settings, Appearance, Look effects; limen.toml `[motion.effects]`), and a look's `workspace` effect draws switches only with `[motion] workspace = "look"`, which applying the look sets unless the look's `[style.motion] workspace` says otherwise or the person chose one. Reduced motion turns every effect but the post-process off.

What a look cannot change: the screen is black and shows only the lock from the moment a lock is asked for, the lock comes in over that black (no look can make anything of the session show under or through it), going to sleep never waits for an animation, the unlock's fade starts only once the password was accepted, and reduced motion makes all three at once.

## 4. Suggestions

```toml
[[suggest]]
file = "shell.toml"
key = "bar.position"
value = "bottom"
why = "Dusk's bar sits at the bottom."
```

Each is offered after the look is applied, one at a time, said in words of what it does ("Where the bar sits"), and written only if the person says yes.

A look suggests only how things look and where they sit: the keys written in victi-config's table `look::suggest::SUGGESTIBLE` (looks.md §1 says which). Anything else, a key added to a settings file since included, refuses the look when it is installed; ask for a key to be added to the table if your look needs it.

A key binding is suggested one at a time too: its value is the one binding, and it takes the place of the binding of the same chord (the rest of the list is the person's). It may only move the focus, the view, windows, columns and workspaces, or change the layout (`suggest::WINDOW_ACTIONS`), or give the shell one of its orders word for word (`action = "spawn"`, `command = ["victi-shell", "msg", "launcher", "toggle"]`, an order of `suggest::KEY_ORDERS`; a shell look answers it through `[shell.msg]`). It never runs another program, so a key that opens a part of your look the shell has no order for is the person's to bind: list those in your README. The hot corners (`hot_corners.corner`) follow the same rule.

```toml
[[suggest]]
file = "metator.toml"
key = "bindings"
value = { chord = "Super+F", action = "toggle-fullscreen" }
why = "Dusk's windows go full screen on Super+F."
```

## 5. A face for the lock and the login screen

A look may bring a **face**: a scene for everything **around** the password field of the lock (`victi-lock`) or the login card of the login screen (`victi-greeter`): the background, the clock, the date, the person's picture and name, decorative pieces, their layout and their motion. What takes input or decides anything stays the program's own and is drawn by it, last, in a zone of its own on an opaque plate above the face: the password field and the check of the password, the keyboard, the failed attempts and the waits, Caps Lock and the layout, the power and session buttons. The face is never given a key, the pointer or anything typed, nor how much; it is drawn by a separate process that can reach nothing but its own files.

```toml
[lock]
face = "face/lock.scn"
anchor = "center"        # center, left-third, right-third, bottom-left
size = "medium"          # the lock's zone: small, medium, large
motion = "still"         # or "continuous": the face moves by itself

[greeter]
face = "face/greeter.scn"
anchor = "left-third"    # where the login card goes; its size is its own
```

Each scene goes in a folder of its own (`face/`) with what it uses: other scenes it includes, PNG, JPEG or WebP pictures, WGSL shaders, text. It is compiled beside a copy of the shell's `lib/` (with the look's style written in), so it imports `"../lib/tokens.scn"` and includes `"../lib/theme.scn"` as the shell's scenes do. Any kind of look may carry a face; a `style` look with one still installs without a question (a face is checked to hold no logic).

### The zone

The zone is a rectangle the program places itself, from the anchor and (for the lock) the size: `center` a little below the middle (the lock's own place), `left-third` and `right-third` in the middle of those thirds, `bottom-left` low in the corner; always inside the monitor with a margin of 4 % of its smaller side, and scaled with the person's text size (the lock's zone is 300, 360 or 440 by 132 logical pixels at 11 pt). The face is told where the zone is (`zone.x`, `zone.y`, `zone.w`, `zone.h`) so that it can lay itself out round it. Whatever the face draws there is covered: the program draws the zone last, opaque, with its own field, its messages and its hints, in its own colours. A face cannot move, resize, recolour or cover it.

### The contract

The program tells the face these values, read-only, and nothing else. Declare the ones you use with the names below (a name the program does not set stays at the value you declared; one not in the list is never set). The theme's facts and texts (`scheme`, `accent`, `ink`, `font`, `high_contrast`, `contrast_on`, …, as `lib/theme.scn` declares them) come too.

The lock (victi-config's `look::face::LOCK_FACTS`, `LOCK_TEXTS`):

| Name | Kind | What |
|---|---|---|
| `ow`, `oh` | fact | this monitor's size, logical pixels (a face runs once per monitor) |
| `zone.x`, `zone.y`, `zone.w`, `zone.h` | fact | where the lock's zone is on this monitor |
| `layouts` | fact | the keymap has more than one layout |
| `user_has_face` | fact | the user has a picture (`user_face`) |
| `battery.present`, `battery.level`, `battery.charging` | fact | the machine's battery (not a mouse's), 0–100 |
| `media.playing` | fact | something is playing (always false for now) |
| `wall.kind`, `wall.r`, `wall.g`, `wall.b`, `wall.contain` | fact | the wallpaper: `none`, a `color` (its channels) or a `picture` (`wall.file`, contained or covering) |
| `clock_text`, `date_text` | text | the time and the date, in the person's locale |
| `user_name`, `user_initials` | text | who is locked |
| `user_face`, `wall.file` | text | pictures, only for `image NAME = from user_face` / `from wall.file` |
| `layout_name` | text | the layout in use |
| `media.title` | text | what is playing, only if the person allowed it ("Show what is playing on the lock screen", off by default); empty for now |

The login screen (`GREETER_FACTS`, `GREETER_TEXTS`): `ow`, `oh`; `form` (the login card is on this monitor); `zone.x`, `zone.y`, `zone.w`, `zone.h` (where the card is); `layouts`; the `battery.*` and `wall.*` facts; `clock_text`, `date_text`, `host_name`, `layout_name`, `wall.file`. Nothing about who is picked, what is typed, the answers or the failures.

Never told to a face: what is typed or how much, the phase of the check, failures, Caps Lock, notifications, the clipboard, windows, anything of the session.

What the face must provide: a scene with `surface { size: full, full }` that draws something on every monitor; nothing else is required. With a face, the lock does not draw its own clock, date, picture and name, and the login screen not its clock and date: those are the face's to draw.

### What a face cannot do

Checked when the look is installed (`victi-look verify`, `install`), when it is applied, and again when the lock or the login screen loads the face; the check reads the scene word by word, outside comments:

- no logic: no `.luau` file in the face's folder, no `permissions`, `service`, `model`, `run`, `spawn`, `launch`, `sys`, `files`, `stream`, `network`, `say`, `emit`, `quit`, and none of the effects on windows and workspaces;
- no input and nothing that can take focus: no `input`, `keyboard`, `gesture`, `popup`, `terminal`, `window`, `captures`, no named `surface`, no `zone` (a pointer target), no `on key`, `on press`, `on scroll`, `on hover`, `on submit`, no `cursor.x`, no `active:`; triggers only `on change` and `on still`;
- nothing that passes for the program's field: no text that is a row of three or more mask characters (`•`, `●`, `*`, …), no text with the words of a login or an unlock ("password", "unlock", "log in", "enter your", and their usual translations), read as a person reads them (`Раsswоrd` with Cyrillic letters, `P a s s w o r d`, `Pass` and `word` in two text blocks side by side are all refused). The check is an aid, not the guarantee: the guarantee is that the lock draws its own zone last, on its own plate;
- imports and includes only of `../lib/…` and files in its own folder: no library by name, no absolute path, no `..` beyond `lib/`;
- pictures only from its folder or from `user_face` and `wall.file`: no `icon`, no `pixels`, no SVG `figure`, no `material`; no file in its folder that is not a scene, a picture, a shader or text;
- shaders through a subset (`shader NAME = file "x.wgsl"`): at most 64 KiB, exactly one `fn shade(s: Shader) -> vec4<f32>`, no loops, no resources, entry points or overrides, no `behind`;
- motion only when it says so: a face that reads `time`, uses `every`, `blink`, `wave`, `spin` or particles, an animated picture or a shader that reads the time is refused unless its `motion` is `"continuous"`;
- sizes: a scene at most 256 KiB, a `repeat` at most 1024 turns, at most 64 files and 16 MiB in the face's folder.

### How a face runs

- **In a process of its own.** The program starts itself again as the face's worker. The worker compiles and draws the face into shared memory and hands the frames over; the program checks every frame (sealed memory, sizes, formats) and shows it on a surface below its own zone that takes no input. Before the face is compiled, the worker shuts itself in: no network, no sockets, no programs, no files but its own folder, the pictures it was given and the system's read-only libraries and fonts, no new privileges, no signal to anything but itself.
- **Budgets.** The first frame within 4 s; an answer to the program's probe within 2.5 s; 8 s of processor time to start with, then one second for each change it is told and each second it moves; at most 768 MiB resident (1.5 GiB of address space), at most 4000 messages a second. A worker that runs over any of these, stops, crashes or breaks the rules is killed at once: its surface goes, the program's own face is underneath and shows, and the log says why (`victi-lock: the face of the look ID is taken away: …; the lock's own face`). Typing never waits for the face: the program's own loop reads the keyboard.
- **Locked first.** The screen is locked and the program's own face shown before the face's worker is started; the face replaces it only when every monitor's copy has drawn.
- **Cost at rest.** A still face draws only when it is told something new (the minute, the battery, the theme), within 1.5 s of it. A continuous face is held to 30 frames a second, and is paused on battery, under reduced motion and while the monitors are off.
- **Warm.** The lock checks and copies the face when the look is applied (or the face's files change), not at lock time. A face edited in place after it was checked is refused at the next lock.

The person can keep the lock's own face whatever the look: Settings, Lock, "Lock screen follows the look" (`[lock] follow_look = false` in `shell.toml`).

### The login screen's face is the administrator's

The login screen runs as greetd's `greeter` user, reads no person's files and never takes a person's look: a face is shown there only when an administrator chose a system look's face:

```sh
sudo victi-look install dusk-1.0.0.victilook --system     # into /usr/share/victi/looks
sudo victi-greeter-session set-face dusk                  # checked; /etc/victi/greeter-face.toml
sudo victi-greeter-session set-face none                  # its own face again
```

`set-face` checks the face as `verify` does, and that the look's folder and the face's files are root's and writable by nobody else, with no link; it writes the look's id and the hash of the face's files. At each start the login screen checks all of this again, and shows the face only if its files are still the ones chosen. Its worker runs as the `greeter` user in the same box as the lock's.

### A complete face

`face/lock.scn` of a look `dusk`, with `[lock] face = "face/lock.scn"` and the default anchor: a warm wash over the lock's backdrop, the time large in the upper third, the date under it, the person's picture and name above the zone, a battery in the corner.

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
    fact zone.x = 0
    fact zone.y = 0
    fact zone.w = 0
    fact zone.h = 0
    fact user_has_face = false
    fact battery.present = false
    fact battery.level = 0
    text clock_text = "--:--"
    text date_text = ""
    text user_name = ""
    text user_initials = ""
    text user_face = ""
    image me = from user_face, 0, 0

    let mid = zone.x + zone.w / 2

    // A warm wash over the lock's backdrop.
    box { from: 0, 0; size: ow, oh; color: #3a1d0e; opacity: if(contrast_on, 0%, 35%) }

    text clock_text { tabular: true
        at: ow / 2, oh * 0.2
        anchor: center center
        size: max(round(oh * 0.12), size_body * 4)
        weight: weight_strong
        color: ink
        family: font
    }
    text date_text {
        at: ow / 2, oh * 0.2 + max(round(oh * 0.12), size_body * 4) * 0.7
        anchor: center top
        size: size_large
        color: ink
        family: font
    }

    group {
        move: mid - 32, zone.y - 64 - space_8 - space_4
        Avatar(64, user_initials, me, user_has_face)
    }
    text user_name {
        at: mid, zone.y - space_4
        anchor: center bottom
        size: size_title
        color: ink
        family: font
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

## 8. A look made on another

A **derived** look starts from a look that is installed, its base, and
carries only what it changes (looks.md, §11). The base is never copied:
when it is updated, yours follows it. The example in
`docs/examples/planum-top/` is Planum with its panel along the top, the
programs' titles on their buttons, and a clock drawn its own way.

Start from the base:

```sh
victi-look new --from victi-planum ~/.local/share/victi/looks/planum-top \
    --name "Planum, top panel with task titles"
```

`look.toml` then names its base and the base's versions it is for, and
lists as comments Planum's options and its extension points. Set the
options' defaults, and a default arrangement of the panel (the names are
Planum's places and items, `victi-shell msg arrange` lists them):

```toml
[look]
id = "planum-top"
name = "Planum, top panel with task titles"
version = "1.0.0"
kind = "derived"

[base]
id = "victi-planum"
version = ">=1.0.0, <2.0.0"

[base.options]
position = "top"
task_titles = true
clock_date = true

[arrangement]
panel_end = ["tray", "status", "clock"]
hidden = ["peek"]                         # no desktop strip at the end
```

That much is a look with nothing to approve, like a style. Values of
`[style.tokens]`, `[style.colors]`, a `[style] wallpaper`, a face or
`[effects]` go in the same file, as in §2 to §5.

**A piece drawn your own way.** An extension point is a file of the base's
tree that holds one component, alone; `new --from` listed them with their
version, parameters and room. Planum's clock is version 1 of `clock`,
`PanelClock(w, h, time, date, two, hover, press, open, ink)` in
`bar/ext/clock.scn`. Copy that file into your look, keep the library's name
and the component's parameters, and draw it otherwise:

```
language 0.9

library PlanumClock {
    component PanelClock(w: number, h: number, time: text, date: text, two: bool, hover: number, press: number, open: number, ink: color) {
        size: w, h
        Veil(w, h, hover, press, open, pl_radius_sm)
        box { from: 4, h - 3; size: w - 8, 2; corner: 1; color: pl_hl; opacity: if(open > 0.5, 100%, 0%) }
        column {
            at: w / 2, h / 2
            anchor: center middle
            align: center
            gap: 0
            text time { size: if(two, size_body, size_body * 1.1); weight: weight_medium; family: font; color: pl_hl; tabular: true }
            text date { size: size_small; weight: weight_regular; family: font; color: fg_2; show: two }
        }
    }
}
```

and name it, with the version of the point it was written for:

```toml
[components.clock]
version = 1
file = "components/clock.scn"
```

It may use what the base's own file uses (`Veil`, `pl_hl`, the shell's
tokens); it has no logic, no zones of its own matter (the panel keeps the
clock's zone and its calendar), and what it draws past its room is cut. A
look with a component asks once to be approved for it ("draws its base's
clock its own way").

A component only draws, because it runs inside the shell's own scene with
everything that scene may do. `victi-look check` reads it as scaena does and
takes only what is on a short list: the file is `language …` and one
`library` of `component`s, `let`s and `spring`s; a component holds the drawn
elements and layouts (`box`, `ellipse`, `arc`, `line`, `path`, `text`,
`image` of what it is handed or of the base's pictures, `body`, `clip`,
`group`, `row`, `column`, `grid`, `space`, `between`, `children`, `zone`),
`let`, `prop`, `spring`, `follow` of its own properties, `measure`, `for`,
`repeat`, calls of the base's components, and their properties; its rules
(`on press`, `on enter`, `on change`, …) move its own properties, and
`emit` only an event its point hands it (`chosen: event`), and only under
the person's hand. Anything else is refused at install with the line and
why: an `import` or `include`, a `terminal`, an `input`, a `popup`, a
`permissions` block, a service, a fact, a picture or a font of its own, a
link, an effect on windows or programs. The shell also runs its own scenes
so that what a library brings into them starts no program (scaena's
`--own-scene`), whatever a check missed.

Check it against the installed base, with scaena for the scenes, then try
it as any look:

```sh
victi-look check ~/.local/share/victi/looks/planum-top --scaena scaena
victi-shell msg look apply planum-top
```

When Planum changes what it hands its clock it bumps the point's version;
your look is then refused with what to do, Planum is applied in its place,
and the person is told once. Make a package of yours for the new version.

**Your own changes, as a look.** `victi-look export -o mine.victilook`
(or Settings, Appearance, **Export my look…**) writes what you set on the
look in use —its options, your arrangement of its places, your frame
colours, your wallpaper— as a derived look of it, ready to share.

## Parts and shells

A `parts` look also brings scenes for named parts (`[parts.bar] scene = "bar/bar.scn"`, the scene named as the shell's own: `bar.scn`, `dock.scn`, `launcher.scn`…), each declaring the services and programs its scenes use and whether it reaches the network. The lock, the login screen, the polkit dialog, the network dialog, the welcome tour and the portal's pickers are never replaced. A `shell` look runs a whole pleamar shell in compatibility mode (`[shell] entry`, `satellites`, `autostart`, its `bin/` on its own PATH). Both are listed with what they ask before anyone installs or applies them: ask for what you need and say why. A shell that replaces a part VictiDE's own bindings talk to (`victi-shell msg launcher toggle`, `osd volume up`…) says what answers those orders in `[shell.msg]` (looks.md §1); `looks/vitreus/` in victi-session is a whole example.

What a part runs is named in its `run` list, each entry the whole command line (`"date"`, `"victi-shell msg launcher toggle"`, `"tesseract …"` when more words follow). Ask for the fewest programs you can, with their words:

- The person sees most entries as "TREAT THIS AS ABLE TO DO ANYTHING YOU CAN DO". Only a few are said plainly: the shell's orders that open, read or hand over (`victi-shell msg …`), metator's view actions (`metator msg action toggle-overview`), a terminal opened bare, `date`, `notify-send` (said to show notifications under any name). A program can be given words, files and a folder that make it do more than its name says, so every other program is shown that way, whole or open. A program that writes files is shown as one that can put a program among those that start at login.
- What repeats is said once (looks.md §4): parts that ask the same are named together in one line, the shell's orders are one line that lists each word for word (the session's own, `session lock|logout|suspend|hibernate|reboot|poweroff`, in capitals), and a program's entries that carry the same warning share a line that keeps every entry's words. The approval still keeps one line per thing asked, so an update that adds any of them asks again.
- Some programs no part runs at all, whatever its words (looks.md §4 lists them): shells and interpreters (versioned names too), command languages, D-Bus and systemd tools, programs that type into windows or write to sockets, VictiDE's own programs, launchers, schedulers and wrappers.
- A part names a program by its name alone (`foot`, never `/usr/bin/foot` or `./foot`); scaena finds it in its own folder and the system's folders, never through the session's `PATH`.
- A part's logic hands its programs no input of its own (`input`, an open `stdin`, a `stdin` file); they start in the home folder (a `cwd` or a terminal's `folder:` may only name it); of variables only `LANG`, `LANGUAGE`, `LC_*`, `TZ`, `TERM`, `COLORTERM`, `NO_COLOR`, `FORCE_COLOR`, `COLUMNS` and `LINES` with plain values; and it types and pastes into none of its terminals.
- `sys.ask("env", NAME)` answers only `LANG`, `LANGUAGE`, `LC_*`, `TZ`, `USER`, `XDG_CURRENT_DESKTOP`, `XDG_SESSION_DESKTOP`, `XDG_SESSION_TYPE`, `DESKTOP_SESSION` and `COLORTERM`; the approval says `env` reads those, and says `clipboard` reads what the person copies. A part never uses the `session` service: it asks the shell (`shell.session`, `victi-shell msg session …`).
- A logic is shipped as its source: compiled Luau (bytecode) is refused.

### What the shell does for a part, and the words that say it

A part asks the shell for things through a line of text the shell follows (a bar's `shell.req`, a dock's `dock.req`, the widgets' `wid.req`, the launcher's `files.q` and `plugins.q`), and is told what it draws (`wm.windows`, `notif.list`, `plugins.bar`…). Your part gets what is harmless for its kind without asking: a bar switches workspaces and layouts, opens the notification centre, the session menu, Settings and a plugin's popup; a dock starts its programs and opens its menu (bringing a window forward is `shell.windows`: the shell cannot tell your dock's press from its logic); widgets enter and leave their edit mode. Everything that touches the person's things needs a word in the part's `services`, which the approval says in its own words (the whole table is in looks.md §4):

| your part does | name in `services` |
|---|---|
| task buttons with titles, or acts on a window by its id (focus, minimize, move, close), a dock that brings its programs' windows forward, minimizes or shows them, a dock's Quit | `shell.windows` |
| shows the notifications' text, or clears them | `shell.notifications` |
| a launcher that finds files or lists folders | `shell.files` |
| shows what a plugin that reaches the network or runs programs shows; chooses in a plugin's menu, presses in its popup, types into its field | `shell.plugins` |
| shows a clipboard-history plugin's entries (in a launcher's answers, say) | `shell.clipboard` |
| keeps or drops programs on the dock or panel | `shell.pins` |
| the list of pending updates, Update now and Later | `shell.updates` |
| widgets that add, remove, move or change widgets | `shell.widgets` |
| the weather's place and forecast | `shell.weather` |
| a screenshot part that shows the frozen screen | `shell.freeze` |

Without its word the request is not done (the shell's log says so: "the look's bar asked shell.req pin …: refused") and the feed is told empty. A part is told only the shell's lines decided for its kind (looks.md §4): declare the ones of your kind; a line of another kind's (a bar declaring `session.blockers`, a dock declaring `wm.windows`) stays at the value the scene gives it. A dock is always said, in its approval, to see which programs run and which one is in use. A launcher's file rows open only documents and media with their programs; anything else is shown in the file manager. Name only the words you use: each is a line of the approval, some of them in capitals. And keep in mind what is never told to a look's part, with any word: a secret window's title, a hidden file or folder or the folders that hold keys and browser profiles, and nothing at all while the session is locked. A launcher part sees everything typed into it, and the approval says so. A surface that holds the whole keyboard (`keyboard: exclusive`) is allowed only in the bar, the dock, the launcher, the notifications, the session menu, the player, the clipboard, the screenshot tool and the widgets, and works only after the person opened that very part (a key, a press on it, a press on VictiDE's own bar or dock, or a press on another part of your look that may take the keyboard itself, whose request or `victi-shell msg` opens it within 5 s; a part your key opened may hand that on once with a `say` to the part it opens, as Planum's launcher does to its panel). A press on your wallpaper opens nothing for typing. Let widgets ask only while a field is written in or their edit mode is on (`keyboard: exclusive while editing or typing`), so windows keep their keys while widgets are shown. Write it with `while` (`keyboard: exclusive while shown`), so it lets the keyboard go when the part closes; opened by the person again, it takes it again. Before that, and in any other part, the surface gets no keys, and while it has them limen draws an amber band along the screen's edges. Only a look installed by VictiDE's package in the system's looks folder, owned by root alone throughout, is drawn no band (looks.md §4); nothing your look says can ask for that. `level: overlay` likewise only in the launcher, the notifications, the on-screen display, the session menu, the player, the clipboard and the screenshot tool; elsewhere it is drawn on the top layer. No part has a `kind: window` or a `kind: lock` surface: refused at install, and scaena does not start such a scene. Your part's saved things (`files.*`) are kept in `~/.local/share/scaena/looks/ID/PART/` (your look's id, the part), which the shell gives it: not in the folder named after your scene file, which VictiDE's own scene of that name uses. `network.import` is never given to a part. A part that shows a text like a password prompt's (a row of dots, "Password", "Log in") is not refused, but the approval says it with a WARNING: if you need the word, say it plainly ("Wi-Fi: wrong password") and nowhere draw a field of dots.

## What approval means and its limits

When a person approves a parts or shell look, they approve what it says it asks for: the services each part uses, the command lines it runs, the network, a shell's own programs. VictiDE holds the look to that list as it runs. The list is not a sandbox, and the person should know where it stops; Settings says so beside each program, and so does this guide:

- A program a look may run can do anything that program can do: with the words, the input and the folder the look gives it, and with keys typed into its terminal. That is why every program outside a short list of understood ones is shown as able to do anything the person can.
- What a look's program starts and lets go of (through systemd, an autostart entry, an application it opens) is no longer the look's: it runs as the person's own, and nothing of the look's approval follows it.
- A program that writes the person's files can change what starts at their next login, and so can a look allowed to run one.
- A shell look runs its own programs with the person's rights. What it says it runs is checked once, when it is installed; what those programs do afterwards is not.

Ask for as little as your look needs: the shorter the list, the more of it the person can believe.

## Showing VictiDE's settings in your look

A shell look with a settings panel of its own can show VictiDE's settings there, every one of them, drawn with its own rows, so that a person has one place for settings while the look is applied. VictiDE's Settings window keeps working beside it, and the two stay in step: a change made in either (or in an editor) shows in the other at once. `looks/vitreus/` (patch 0012, `logic/victi_settings.luau` and `pages/victi.plm`) is a whole example.

**Say so in the manifest.** A look that changes VictiDE's settings says it in `look.toml`:

```toml
[shell]
settings = true
```

`victi-look info` and the install dialog then say, in one line, that the look "shows VictiDE's settings in its own settings and can change every one of them". Without it, the look's processes can read the settings but `set`, `take` and `reset` are refused ("the look … does not say it changes VictiDE's settings"). A look may change any setting, the lock's and the idle times included: what it may not do is change them without saying so.

**The interface.** Each order is one call of `victi-shell msg settings …` (on the supervisor's socket; a sandboxed look reaches it as any other `msg`): the answer is printed on stdout with exit status 0, or the reason on stderr (`victi-shell: …`) with exit status 1. From Luau, `run("victi-shell", {"msg", "settings", …}, cb, {errors = true})` with `victi-shell` in the scene's `run:` permissions. The values are checked against VictiDE's schema and written as VictiDE's Settings writes them (the same code, victi-config's `settings` module): the comments in the file kept, an older file's version migrated, only the key changed.

| Order | Answer |
|---|---|
| `settings pages` | the pages, in the order of VictiDE's Settings: `[{"id", "title", "subtitle", "icon", "rows", "elsewhere"}]` (`rows`: how many plain settings; `elsewhere`: the parts only VictiDE's Settings draws) |
| `settings rows PAGE` | the page's rows, in order (below) |
| `settings get ID` | one row |
| `settings set ID VALUE` | the value checked and written: the row as it now is, or the reason it was refused (`Cursor size must be from 8 px to 256 px`, `conflict: Ctrl Alt K is already “Close window”`) |
| `settings take ID CHORD` | a shortcut given keys another shortcut has: that one loses them; the row |
| `settings reset ID` | the setting back to its default (its key leaves the file); the row |
| `settings watch` | the connection stays open: `ok watching`, then a line for every change from anywhere, once per change: `changed ID ROW` (the row as JSON), or `pages` when rows came or went (a shortcut added or removed: read the page again) |
| `settings open [PAGE]` | VictiDE's Settings window, on that page |

A row is one line of JSON:

| Field | What it is |
|---|---|
| `id` | the setting's id, stable (`scheme`, `wm_mode`, `effects_corner_radius`, `lock_command`); a shortcut's is `bind:N` (its place in metator.toml's list) or `unbound:ACTION`; `note:PAGE:SECTION` is words only; `open:PAGE:PART` a part only VictiDE's Settings draws; `look` the look applied (Appearance) |
| `page`, `section` | where it is: rows of one section go together, under its name |
| `kind` | `toggle`, `number`, `slider` (a number best shown as a slider), `choice`, `text`, `words` (a command), `colour`, `binding` (a shortcut), `note`, `open` |
| `label`, `help` | its name and one line saying what it does |
| `min`, `max`, `step`, `unit`, `decimals` | for `number` and `slider` |
| `choices` | for `choice`: `[{"value", "label"}]`; set the `value`, show the `label` |
| `value`, `shown` | the value as stored (null when the file does not set it), and as words to show (`16 px`, `Tiling`, `Super+Return`) |
| `default`, `modified` | the default, and whether the file sets the key (Reset is offered) |
| `enabled`, `why` | whether it can be changed now, and if not why (`metator.toml has an error: …`, a part not running) |
| `file`, `key` | where it is written: `metator.toml` and `effects.corner_radius` |
| `words` | more words a search should find it by |
| `owner` | the page of yours that has a control of its own for this setting (your `[shell.owns]`), or empty |

What `set` takes: `on` or `off` (also `true`, `false`) for a toggle; a number in range, rounded to the step; a choice's `value`; the text as typed for `text` and `words`; `#rrggbb` for a colour; a chord for a shortcut as VictiDE writes it, modifiers first (`Super+Shift+T`, `Ctrl+Alt+K`, `Super+Page_Up`, `XF86AudioMute`), empty to take its keys off. Keys a look records itself: the chords VictiDE binds never reach a scene, so a recorder should also take the chord typed.

**Each setting once.** Where your shell has a control of its own for one of VictiDE's settings (a theme that sets the accent, a wallpaper page), say so, and the row says which of your pages has it:

```toml
[shell.owns]
accent = "Theme"                          # a setting's id
"open:appearance:pictures" = "Wallpaper"  # or a part only VictiDE's Settings draws
```

Draw such a row as a way to that page (its label, a line saying where it is set, a button that opens the page) and not as a second control: a person then finds each setting once in your panel. The value is still set and read through the interface as any other, and VictiDE's Settings window keeps its own row. An id VictiDE does not have is refused when the look is installed.

**What stays VictiDE's.** Changing the displays is tried, not written: a look with its own display page hands the layout to VictiDE's Settings, `victi-settings --try-displays 'NAME,on|off[,WxH[@HZ][,X,Y[,SCALE[,TRANSFORM]]]];…'`, whose own dialog asks to keep it and puts the old one back when the count runs out. The `open` rows (the keyboard layouts, the shortcut editor, window rules, the wallpaper pictures, About VictiDE and a few more) are VictiDE's Settings' own pages: show them as one button that calls `settings open PAGE`. VictiDE's logo is on VictiDE's own About page only, never in a look.

**Live.** limen, metator and the shell watch their files: a value set this way is taken at once, without logging in again (the X11 server and the graphics card say "from the next session" in their help).

## Glass of your own in a parts or shell look

A scene's body with `glass:` can be drawn by limen with a material of the look's (`material ripple = file "ripple.wgsl" { … }` and `material: ripple(…)` on the body; scaena's `victi/materials.md`). What it costs is the look's to keep low:

- **Reading the time makes frames.** A material that reads `m.time` is animated: limen draws a frame each refresh while it is shown. With `limen_materials_v1` version 6 (`scaena --say NAME glass` says which version the compositor offers) a slow movement can be paced instead: `const MATERIAL_FPS: f32 = 20.0;` in the material (1 to 30) makes limen move its time in steps of 1/20 s and draw only as often, and never while the output is off, covered or locked. `material_time()` is that time, also in `material_outline`, so an edge can move with it.
- **Still while it is not moving.** A paced material with `const PLEAMAR_MOVES_WITH_GROUP: bool = true;` is sent as a still one while the group with a `shader:` it moves with is not there (its box 0 wide), so it costs nothing at rest.
- **Outlines.** A body's own outline (`material_outline`) holds 122 slots at version 6, 58 at version 5: a box or an ellipse takes one, a path one plus one for every four of its points. A body with more on the surface at once goes back to blur strips and says so (`scaena --check`, `--say NAME glass`). A text's letters are always scaena's own glass.
- **Below version 6** a paced material is sent without its pace and its time stands at 0: write it so it looks right standing still. `looks/vitreus/files/waveglass.wgsl` is an example of all of this (the Frame layout's ripple).
