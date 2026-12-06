// VictiDE: Vitreus's bar glass as limen draws it, bent by the bar's wave.
//
// Upstream, the bar is one group with a group shader (wave.wgsl) that bends
// everything the group holds, its glass included, because pleamar draws the
// glass itself. On VictiDE limen draws the glass under the surface, where a
// group shader cannot reach, so the glass stood still while the text and the
// controls on it waved. This material is scaena's own body glass
// (scaena src/body_glass.wgsl: the bevel's bend with its dispersion, the
// dome, the tint, the rim lit from the pointer) with wave.wgsl's packet
// added: the backdrop and the outline are read where the wave moved them.
//
// It never reads the time: like wave.wgsl it costs nothing while nothing
// plays, the scene's springs (the beat's ring) are its clock. wave.wgsl's
// slow ripple along the screen's edges (the Frame layout) and the Retro's
// pixelation are not drawn here (they read the time, or the opening's
// place): see docs/look-vitreus.md.
//
//   m.params[0].x  refraction (the body's `refraction:`, 1 = 100 %)
//   m.params[1].x  dispersion (`dispersion:`)
//   m.params[2].x  dome (`dome:`)
//   m.params[3]    the tint: the body's colour, its alpha the tint's amount
//   m.params[4].x  the rim light's intensity (limen's rim light: 0.3 × mirror)
//   m.params[5].x  how far the wave bends, px (wave.wgsl's s.b.x)
//   m.params[6].x  how hard the bass is right now, 0..1 (s.a.x)
//   m.params[7].x  4 × round(where the packet starts × 1000) + how far it
//                  has travelled (0..1): two numbers in one parameter, as a
//                  body's own material has eight

const WG_IOR: f32 = 1.5;

fn wg_deviation(s: f32, ior: f32) -> f32 {
    return tan(asin(s) - asin(s / ior));
}

fn material(m: MaterialIn) -> vec4<f32> {
    let refr = m.params[0].x;
    let disp = m.params[1].x;
    let dome = m.params[2].x;
    let tint = m.params[3];
    let rim = m.params[4].x;
    let amp = m.params[5].x;
    let pulse = m.params[6].x;
    let packed = max(m.params[7].x, 0.0);
    let k = floor(packed / 4.0);
    let ring = clamp(packed - 4.0 * k, 0.0, 1.0);
    let src = k / 1000.0 * m.size.x;

    // wave.wgsl's packet: a few crests in a soft envelope leaving `src`,
    // and a tremble with the bass. The glass at p shows the glass at q.
    let p = m.position;
    var q = p;
    if amp > 0.0 {
        let reach = m.size.x;
        let d = abs(p.x - src);
        let ahead = d - ring * reach;
        let env = exp(-pow(ahead / 34.0, 2.0)) * (1.0 - ring);
        let crest = sin(ahead * 0.2) * env;
        let side = sign(p.x - src);
        let tremble = sin(p.x * 0.05 - ring * 16.0) * 0.6 + sin(p.x * 0.13 + ring * 23.0) * 0.3;
        q = p + vec2<f32>(amp * 0.4 * crest * side, amp * (crest + pulse * 0.35 * tremble));
    }
    // The outline where the wave moved it (to first order: the distance
    // grows along the normal by how far q is from p that way). limen's own
    // edge is the unbent outline, so the glass can only give way inside it.
    let dist = m.distance + dot(m.normal, q - p);
    let cover = clamp(0.5 - dist, 0.0, 1.0);
    if cover <= 0.0 {
        return vec4<f32>(0.0);
    }

    // The bevel's bend, as limen's glass and scaena's body glass make it:
    // a third of the short side (4 to 30 px), bent at most a quarter of it
    // at 100 %, red, green and blue each by its own index.
    let band = clamp(min(m.size.x, m.size.y) / 3.0, 4.0, 30.0);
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
        let reach = max(min(m.size.x, m.size.y) * 0.5, 1.0);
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
    colour = colour * (1.0 - tint.a) + tint.rgb;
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
    return vec4<f32>(colour, 1.0) * cover;
}
