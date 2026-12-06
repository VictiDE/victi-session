//! Animation shaders checked as limen checks them (limen's
//! docs/animation-shaders.md, "Checking a shader"): at most 64 KiB, no
//! entry points, resources or overrides, no `limen_` names, the function
//! for its kind with its signature, and the whole module validated by naga
//! (the version limen uses) with limen's declarations beside it.

/// What limen adds after the user's code; the pictures are stand-ins with
/// the same signatures.
const PRELUDE: &str = r#"
struct WindowAnim {
    progress: f32,
    progress_raw: f32,
    time: f32,
    seed: f32,
    size: vec2<f32>,
    size_from: vec2<f32>,
    size_to: vec2<f32>,
    scale: f32,
}
fn window_picture(coords: vec2<f32>) -> vec4<f32> { return vec4<f32>(coords, 0.0, 1.0); }
fn window_prev_picture(coords: vec2<f32>) -> vec4<f32> { return vec4<f32>(0.0); }
"#;

pub const MAX: usize = 64 * 1024;

/// Checks the WGSL of an animation shader of `kind` (`open`, `close`, `resize`).
pub fn check_animation(kind: &str, source: &str) -> Result<(), String> {
    if source.len() > MAX {
        return Err("larger than 64 KiB".into());
    }
    for (word, what) in [
        ("@vertex", "an entry point"),
        ("@fragment", "an entry point"),
        ("@compute", "an entry point"),
        ("@group", "a resource"),
        ("@binding", "a resource"),
        ("var<uniform", "a resource"),
        ("var<storage", "a resource"),
        ("var<workgroup", "a resource"),
        ("override ", "an override"),
        ("limen_", "a name starting with limen_ (limen's own)"),
    ] {
        if source.contains(word) {
            return Err(format!("declares {what} ({word})"));
        }
    }
    for reserved in [
        "struct WindowAnim",
        "fn window_picture",
        "fn window_prev_picture",
    ] {
        if source.contains(reserved) {
            return Err(format!("declares {reserved}, which limen declares"));
        }
    }
    let name = format!("{kind}_color");
    let whole = format!(
        "{source}\n{PRELUDE}\n@fragment\nfn limen_check(@location(0) c: vec2<f32>) -> @location(0) vec4<f32> {{\n    var a: WindowAnim;\n    return {name}(c, a);\n}}\n"
    );
    let module = naga::front::wgsl::parse_str(&whole).map_err(|e| {
        let at = e
            .location(&whole)
            .map(|l| format!("{}:{}: ", l.line_number, l.line_position))
            .unwrap_or_default();
        format!("{at}{}", e.message())
    })?;
    let f = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some(name.as_str()))
        .map(|(_, f)| f)
        .ok_or_else(|| format!("has no fn {name}"))?;
    if f.arguments.len() != 2 {
        return Err(format!(
            "fn {name} takes (coords: vec2<f32>, anim: WindowAnim)"
        ));
    }
    let ret_ok = f.result.as_ref().is_some_and(|r| {
        matches!(
            module.types[r.ty].inner,
            naga::TypeInner::Vector { size: naga::VectorSize::Quad, scalar } if scalar == naga::Scalar::F32
        )
    });
    if !ret_ok {
        return Err(format!("fn {name} returns vec4<f32>"));
    }
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|e| format!("does not validate: {}", e.into_inner()))?;
    Ok(())
}

/// What can be told of a material file without its compositor: its size
/// and that it declares nothing of its own beyond `fn material`.
pub fn check_material(source: &str) -> Result<(), String> {
    if source.len() > MAX {
        return Err("larger than 64 KiB".into());
    }
    for word in [
        "@vertex",
        "@fragment",
        "@compute",
        "@group",
        "@binding",
        "var<uniform",
        "var<storage",
        "override ",
    ] {
        if source.contains(word) {
            return Err(format!("declares {word}"));
        }
    }
    if !source.contains("fn material(") {
        return Err("has no fn material(m: MaterialIn) -> vec4<f32>".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_good_shader_passes() {
        let s = "fn open_color(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32> {\n    let a = anim.progress;\n    return window_picture(coords) * a;\n}\n";
        check_animation("open", s).unwrap();
    }

    #[test]
    fn bad_shaders_are_refused_with_why() {
        let e = check_animation(
            "open",
            "fn close_color(c: vec2<f32>, a: WindowAnim) -> vec4<f32> { return vec4<f32>(1.0); }",
        )
        .unwrap_err();
        assert!(e.contains("open_color"), "{e}");
        let e = check_animation("open", "@group(0) @binding(0) var<uniform> x: f32;\nfn open_color(c: vec2<f32>, a: WindowAnim) -> vec4<f32> { return vec4<f32>(x); }").unwrap_err();
        assert!(e.contains("resource"), "{e}");
        let e = check_animation("open", "fn open_color(c: vec2<f32>, a: WindowAnim) -> vec4<f32> { return vec4<f32>(1.0) + nope; }").unwrap_err();
        assert!(e.contains("1:") || e.contains("nope"), "{e}");
        let e = check_animation(
            "open",
            "fn open_color(c: vec2<f32>, a: WindowAnim) -> vec3<f32> { return vec3<f32>(1.0); }",
        )
        .unwrap_err();
        assert!(
            e.contains("vec4") || e.contains("validate") || e.contains("type"),
            "{e}"
        );
        assert!(
            check_animation("open", &"x".repeat(MAX + 1))
                .unwrap_err()
                .contains("64 KiB")
        );
    }
}
