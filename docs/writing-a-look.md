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

## 5. Try it

```sh
victi-look check dusk                 # the manifest, the files, the shaders
victi-shell msg look apply dusk       # checked whole, applied, tried
victi-shell msg look status
victi-shell msg look revert
```

If a part does not come up the shell turns the look back by itself and says why (`msg look status`). Take previews of each scheme (`victi-shell msg screenshot output`), crop them to about 640 × 360 and put them in `previews/`.

## 6. Pack and share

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
