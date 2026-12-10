// VictiDE: Vitreus's bar glass as limen draws it, bent by the bar's wave.
//
// Upstream, the bar is one group with a group shader (wave.wgsl) that bends
// everything the group holds, its glass included, because pleamar draws the
// glass itself. On VictiDE limen draws the glass under the surface, where a
// group shader cannot reach, so the glass stood still while the text and the
// controls on it waved. This material is scaena's own body glass
// (scaena src/body_glass.wgsl: the bevel's bend with its dispersion, the
// dome, the tint, the rim lit from the pointer) bent by wave.wgsl's own
// function: the glass at p is the glass the group shows at q = bend(p), its
// outline included (`material_outline`, built on the body's outline scaena
// appends, `pleamar_body_outline`), so the edge rises and dips with the
// crests, outwards too: the box limen draws in is grown by PLEAMAR_MARGIN.
//
// The beat's wave reads no time: the scene's springs (the beat's ring) are
// its clock. wave.wgsl's slow ripple along the screen's edges (the Frame
// layout) does read it: here it is `material_time()`, paced
// (`limen_materials_v1` version 6, MATERIAL_FPS below), so limen draws the
// glass 20 times a second while it ripples, not at the output's rate. As
// wave.wgsl does, it ripples only while the bar's group has its shader on
// (`PLEAMAR_MOVES_WITH_GROUP`: scaena sends the same material still while
// it is off), so at rest nothing is drawn; on the Island not at all. The
// glass's ripple runs on limen's clock and the text's on the scene's: the
// same wave, not in the same phase. With limen of version 5 the time stands
// at 0 (scaena appends a `material_time()` that says 0): no ripple, as
// before.
//
// Where the group's shader is: scaena gives the box of the group it is in
// (`material_param(127)`, the group's box from the region's corner, as
// wave.wgsl's `s.pos` and `s.size` are measured; 0 wide while the group's
// shader is off, and then nothing bends). The Retro's squares line up with
// the group's because they are measured from that box.
//
//   m.params[0].x  refraction (the body's `refraction:`, 1 = 100 %)
//   m.params[1].x  dispersion (`dispersion:`)
//   m.params[2].x  dome (`dome:`)
//   m.params[3]    the tint: the body's colour, its alpha the tint's amount
//                  (22 %, more with smoke: see `wg_backing`)
//   m.params[4].x  the rim light's intensity (0..0.3) + 2 × the frame's
//                  thickness (wave.wgsl's s.b.w: plus 1000 on the Island)
//   m.params[5].x  how far the wave bends, px (s.b.x, below 8) + 8 × how far
//                  its front goes (s.b.y, the bar's width)
//   m.params[6].x  how hard the bass is (s.a.x, 0..1.99) + 2 × (4 × the
//                  Retro's square, px (s.b.z) + 256 × the strip's width
//                  (s.a.w, at most 1023))
//   m.params[7].x  4 × round(where the packet starts × 1000) + how far it
//                  has travelled (0..1): s.a.z and s.a.y
// Numbers packed so, because a material has eight parameters.

const WG_IOR: f32 = 1.5;

// How far out of the body's shapes the bent edge may go: the wave's crest
// (amp ≤ 3.6 px, with the bass's tremble ≤ 4.7), the ripple along the
// screen's edges (5 px) and half a Retro square.
const PLEAMAR_MARGIN: f32 = 16.0;

// The ripple's steps a second (version 6: `paced`), and that it moves only
// while the bar's group has its shader on (scaena).
const MATERIAL_FPS: f32 = 20.0;
const PLEAMAR_MOVES_WITH_GROUP: bool = true;

fn wg_deviation(s: f32, ior: f32) -> f32 {
    return tan(asin(s) - asin(s / ior));
}

// wave.wgsl's bend: the point whose glass is seen at p.
fn wg_bend(p: vec2<f32>) -> vec2<f32> {
    let g = material_param(127u);
    if g.z <= 0.0 {
        return p;
    }
    let s_pos = p - g.xy;
    let size = g.zw;
    let a5 = max(material_param(5u).x, 0.0);
    let reach = floor(a5 / 8.0);
    let amp = a5 - 8.0 * reach;
    let a6 = max(material_param(6u).x, 0.0);
    let retro = floor(a6 / 2.0);
    let pulse = a6 - 2.0 * retro;
    let strip = floor(retro / 256.0);
    let k = (retro - 256.0 * strip) / 4.0;
    let a4 = max(material_param(4u).x, 0.0);
    var fth = floor(a4 / 2.0);
    if fth > 500.0 {
        fth = fth - 1000.0;
    }
    let a7 = max(material_param(7u).x, 0.0);
    let at = floor(a7 / 4.0);
    let ring = clamp(a7 - 4.0 * at, 0.0, 1.0);
    let src = at / 1000.0 * size.x;

    var q = s_pos;
    if amp > 0.0 {
        let d = abs(s_pos.x - src);
        let ahead = d - ring * reach;
        let env = exp(-pow(ahead / 34.0, 2.0)) * (1.0 - ring);
        let crest = sin(ahead * 0.2) * env;
        let side = sign(s_pos.x - src);
        let tremble = sin(s_pos.x * 0.05 - ring * 16.0) * 0.6 + sin(s_pos.x * 0.13 + ring * 23.0) * 0.3;
        q = s_pos + vec2<f32>(amp * 0.4 * crest * side, amp * (crest + pulse * 0.35 * tremble));
    }
    // The ripple along the screen's edges (not on the Island): about 5 px
    // at right angles to each edge, fading over 40 px, a slow wave
    // travelling round the screen, as wave.wgsl moves it.
    if floor(a4 / 2.0) < 500.0 {
        let t = material_time();
        let wt = exp(-s_pos.y / 40.0);
        let wb = exp(-(size.y - s_pos.y) / 40.0);
        let wl = exp(-s_pos.x / 40.0);
        let wr = exp(-(size.x - s_pos.x) / 40.0);
        let ay = 5.0 * (wt + wb) * (0.65 * sin(s_pos.x * 0.0125 - t * 2.0) + 0.35 * sin(s_pos.x * 0.0053 + t * 1.2 + 1.7));
        let ax = 5.0 * (wl + wr) * (0.65 * sin(s_pos.y * 0.0125 - t * 2.0 + 2.0) + 0.35 * sin(s_pos.y * 0.0053 + t * 1.2 + 4.1));
        q = q + vec2<f32>(ax, ay);
    }
    // The Retro's pixelation, inside the screen's opening only.
    if k > 1.5 {
        let inner = s_pos.x > strip + k && s_pos.x < size.x - fth - k && s_pos.y > fth + k && s_pos.y < size.y - fth - k;
        if inner {
            q = (floor(q / k) + vec2<f32>(0.5, 0.5)) * k;
        }
    }
    return q + g.xy;
}

// The glass's edge where the wave moved it: limen cuts, antialiases and
// lights the glass along it.
fn material_outline(p: vec2<f32>) -> f32 {
    return pleamar_body_outline(wg_bend(p));
}

// What the bar's words lie on. Upstream, on Hyprland, this glass is its
// colour at 36 % (pleamar's fill over a blur, glass 100 %), mixed in sRGB
// values over Hyprland's blur, which takes some contrast out of what it
// shows (its defaults: contrast 0.8916, brightness 0.8172; white comes to
// about 0.77); the `tint:` it is given here (22 %, more with smoke) is for
// pleamar's own lens, and as a linear mix it backed the words with about
// half of that. Then, as the desktop widgets' glass (patch 0040), limen's
// adaptive dim: lightness above WG_CEILING is brought down to it, so a
// light wallpaper under the bar, the Control Center and the drawers is a
// grey the light words read on at 4.5:1 or better, and a dark one is left
// as it is. (A 30 % grey: at 40 % the cards Vitreus lays on this glass,
// lighter than it, came to about 3:1 under the words over a light and busy
// wallpaper. The bodies drawn with this material say the same dim, `dim:
// 70%` where their words are lighter than their glass, for limen's own
// glass when it switches the material off: patch 0042.)
const WG_FILL: f32 = 0.36;
const WG_BLUR_CONTRAST: f32 = 0.8916;
const WG_BLUR_BRIGHTNESS: f32 = 0.8172;
const WG_CEILING: f32 = 0.30;
const WG_LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);

fn wg_encode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}

fn wg_decode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((x + 0.055) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}

fn wg_backing(behind: vec3<f32>, tint: vec4<f32>) -> vec3<f32> {
    // Hyprland's blur, on the encoded values.
    var e = ((wg_encode(behind) - 0.5) * WG_BLUR_CONTRAST + 0.5) * WG_BLUR_BRIGHTNESS;
    var c = wg_decode(e);
    // The dim: limen's curve (a soft minimum of the lightness and the
    // ceiling), the colour kept. Only under a dark glass (its colour under
    // a mid grey), whose words are light: a theme with a light glass and
    // dark words keeps what is behind as it is (as the bodies' `dim:`).
    let a = max(tint.a, 1e-4);
    let y = dot(c, WG_LUMA);
    if y > 0.0 && dot(tint.rgb / a, WG_LUMA) < 0.18 {
        let l = wg_encode(vec3<f32>(y)).x;
        let k = 1.0 / (WG_CEILING * WG_CEILING * WG_CEILING) - 1.0;
        let l2 = l * pow(1.0 + k * l * l * l, -1.0 / 3.0);
        c = c * (wg_decode(vec3<f32>(l2)).x / y);
    }
    // The fill: the body's colour (premultiplied by its tint here) at
    // upstream's 36 %, and what the tint has above 22 % is the smoke's
    // black veil (35 % at full smoke), as pleamar lays it.
    let smoke = clamp((tint.a - 0.22) / 0.45, 0.0, 1.0);
    e = mix(wg_encode(c), wg_encode(tint.rgb / a), WG_FILL);
    e = e * (1.0 - 0.35 * smoke);
    return wg_decode(e);
}

fn material(m: MaterialIn) -> vec4<f32> {
    let refr = m.params[0].x;
    let disp = m.params[1].x;
    let dome = m.params[2].x;
    let tint = m.params[3];
    let rim = m.params[4].x - 2.0 * floor(max(m.params[4].x, 0.0) / 2.0);
    let p = m.position;
    let q = wg_bend(p);
    // The body's own box: the region's, without the margin.
    let size = max(m.size - vec2<f32>(2.0 * PLEAMAR_MARGIN), vec2<f32>(1.0));
    let dist = m.distance;

    // The bevel's bend, as limen's glass and scaena's body glass make it:
    // a third of the short side (4 to 30 px), bent at most a quarter of it
    // at 100 %, red, green and blue each by its own index.
    let band = clamp(min(size.x, size.y) / 3.0, 4.0, 30.0);
    let depth = min(0.25 * refr, 0.5) * band;
    var shift = vec3<f32>(0.0);
    if depth > 0.0 {
        let u = clamp(1.0 + dist / band, 0.0, 1.0);
        let tilt = 0.9;
        let spread = 0.02 * disp;
        shift = depth / wg_deviation(tilt, WG_IOR) * vec3<f32>(
            wg_deviation(tilt * u, WG_IOR - spread),
            wg_deviation(tilt * u, WG_IOR),
            wg_deviation(tilt * u, WG_IOR + 1.5 * spread),
        );
    }
    // The dome: the middle magnified.
    var at = q;
    if dome != 0.0 {
        let centre = m.size * 0.5;
        let reach = max(min(size.x, size.y) * 0.5, 1.0);
        let inner = clamp(-dist / reach, 0.0, 1.0);
        at = centre + (at - centre) / (1.0 + dome * inner * inner);
    }
    let sigma = m.blur;
    var colour: vec3<f32>;
    if shift.g > 0.01 {
        colour = vec3<f32>(
            backdrop_blur(at - m.normal * shift.r, sigma).r,
            backdrop_blur(at - m.normal * shift.g, sigma).g,
            backdrop_blur(at - m.normal * shift.b, sigma).b,
        );
    } else {
        colour = backdrop_blur(at, sigma).rgb;
    }
    colour = wg_backing(colour, tint);
    // The rim light, from the pointer when it is over the output, else from
    // the top left.
    if rim > 0.0 {
        var toward = vec2<f32>(-0.371391, -0.928477);
        if m.has_pointer > 0.5 {
            let d = m.pointer - p;
            let l = length(d);
            if l > 1e-3 {
                toward = d / l;
            }
        }
        let width = clamp(0.15 * band, 1.0, 4.0);
        let falloff = 1.0 - clamp(max(-dist, 0.0) / width, 0.0, 1.0);
        let facing = dot(m.normal, toward);
        let lit = 0.25 + 0.75 * max(facing, 0.0) + 0.4 * max(-facing, 0.0);
        colour += vec3<f32>(rim * 0.55 * lit * falloff * falloff);
    }
    return vec4<f32>(colour, 1.0);
}
