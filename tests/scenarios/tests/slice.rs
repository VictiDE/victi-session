//! The first-milestone slice, headless: `victi-session` starts limen,
//! metator and the shell (the bar); stub clients open one, two and three
//! windows, each in metator's frame (a thin border while tiled, a title bar
//! when stacked); metator's socket switches to stacking (`set-mode`) and
//! the toggle-mode binding (from stacking, the next mode is scrolling) back;
//! the close binding closes the focused window.
//!
//! Every step checks the geometry limen reports on its debug socket and
//! the picture of the last frame. Pictures (`NN-step.png`) and scene dumps
//! (`NN-step.json`) are kept in the output directory for people to look at.

use victi_scenarios::{
    Image, Session, focused, framed, key, layer, output_dir, rect, titled, window,
};

/// The columns layout made explicit, so the expected geometry below does
/// not depend on metator's defaults. The bindings are the defaults. The
/// mode as files before scrolling was a mode of its own say it: tiling with
/// scrolling columns, which is scrolling.
const METATOR_TOML: &str = "\
version = 1
mode = \"tiling\"
[columns]
default_width = 0.5
gap = 8.0
outer_gap = 8.0
";

const OUTPUT: [i32; 4] = [0, 0, 1280, 720];
/// The bar reserves 46 px (victi-shell/bar/bar.scn): its islands, 30 px high
/// (`[bar] height`), and a gap of 8 px above and below them. Its surface is
/// the whole output (its sheets drop from the islands on it); the pointer
/// goes through it everywhere but its islands.
const BAR_HEIGHT: i32 = 46;
const ISLAND: f64 = 30.0;
const ISLAND_GAP: f64 = 8.0;
/// Half the islands' rim (`border_w`, a stroke on their edge): materials
/// version 6 hands the stroked box to limen as part of the glass's outline,
/// so an island's glass is the island and the rim's outer half, 32 px high.
const RIM_OUT: f64 = 1.0;
const USABLE: [i32; 4] = [0, BAR_HEIGHT, 1280, 720 - BAR_HEIGHT];
/// limen's background, where nothing is drawn.
const BACKGROUND: [u8; 3] = [0x20, 0x28, 0x38];

const RED: (&str, [u8; 3]) = ("c03030", [0xc0, 0x30, 0x30]);
const GREEN: (&str, [u8; 3]) = ("30c030", [0x30, 0xc0, 0x30]);
const BLUE: (&str, [u8; 3]) = ("3030c0", [0x30, 0x30, 0xc0]);

/// Where the scrolling-columns layout puts column `column` (0 is the first
/// column the view shows): the usable area less `outer_gap`, half of its
/// width per column (a column owns half the gap on each side), `gap`
/// between columns.
fn tile(column: i32) -> [i32; 4] {
    let gap = 8;
    let outer = 8;
    let inner_x = USABLE[0] + outer - gap / 2;
    let inner_w = USABLE[2] - 2 * (outer - gap / 2);
    let width = inner_w / 2;
    [
        inner_x + column * width + gap / 2,
        USABLE[1] + outer,
        width - gap,
        USABLE[3] - 2 * outer,
    ]
}

/// The bar: a top layer over the whole output that reserves 46 px at its
/// top, with three islands of glass there (one at each end, the clock's in
/// the middle), their rims lit, the clock's text in the middle and nothing
/// drawn between them.
fn check_bar(state: &serde_json::Value, image: &Image) -> Result<(), String> {
    macro_rules! ensure {
        ($cond:expr, $($msg:tt)+) => {
            let holds: bool = $cond;
            if !holds {
                return Err(format!("{} ({})", format!($($msg)+), image.path.display()));
            }
        };
    }
    let bar = bar_layer(state).ok_or("no bar layer surface")?;
    ensure!(
        rect(&bar["rect"]) == OUTPUT,
        "the bar's geometry is {:?}",
        rect(&bar["rect"])
    );
    ensure!(
        bar["exclusive_zone"] == BAR_HEIGHT,
        "the bar reserves {}",
        bar["exclusive_zone"]
    );
    ensure!(
        rect(&state["output"]["usable_area"]) == USABLE,
        "the usable area is {:?}",
        rect(&state["output"]["usable_area"])
    );

    // The glass is limen's (limen_materials_v1): the bar declares a material
    // region for each island, and the scene leaves their pixels to the
    // compositor.
    let glass = bar["glass"]
        .as_array()
        .ok_or("limen reports no glass for the bar")?;
    let islands: Vec<[f64; 4]> = glass
        .iter()
        .map(|g| std::array::from_fn(|i| g["rect"][i].as_f64().unwrap_or(f64::NAN)))
        .filter(|r: &[f64; 4]| {
            (r[1] - ISLAND_GAP).abs() <= RIM_OUT + 1.0
                && r[3] >= ISLAND - 1.0
                && r[3] <= ISLAND + 2.0 * RIM_OUT + 1.0
        })
        .collect();
    let at_left = islands.iter().any(|r| r[0] <= ISLAND_GAP + 1.0);
    let at_right = islands
        .iter()
        .any(|r| r[0] + r[2] >= f64::from(OUTPUT[2]) - ISLAND_GAP - 1.0);
    let middle = islands
        .iter()
        .any(|r| r[0] <= 640.0 && r[0] + r[2] >= 640.0);
    ensure!(
        at_left && at_right && middle,
        "the bar's glass is not its islands (one at each end, one in the middle): {glass:?}"
    );
    let mid_y = BAR_HEIGHT / 2;
    for r in &islands {
        // The rim of each island is lit along its top edge.
        let x = (r[0] + r[2] / 2.0) as i32;
        let y = ISLAND_GAP as i32;
        let luma = image.luma(x, y);
        ensure!(
            luma > 100.0,
            "no lit rim at ({x}, {y}) of the island {r:?}: luma {luma:.0}"
        );
        // Inside, it is not the desktop background, and no window shows.
        let px = image.pixel(r[0] as i32 + 4, mid_y);
        ensure!(
            px != BACKGROUND,
            "the island {r:?} is the bare background at its left end"
        );
        for color in [RED.1, GREEN.1, BLUE.1] {
            ensure!(
                px.iter().zip(color).any(|(a, b)| a.abs_diff(b) > 40),
                "a window shows through the island {r:?}"
            );
        }
    }
    // Between the islands nothing is drawn: no window comes up into the
    // bar's room.
    for x in [300, 1000] {
        let px = image.pixel(x, mid_y);
        ensure!(
            px == BACKGROUND,
            "({x}, {mid_y}) between the islands is {px:?}, not the bare background"
        );
    }
    // The clock: bright text, centred in the middle island.
    let clock = image
        .bright_box([540, ISLAND_GAP as i32 + 3, 200, ISLAND as i32 - 6], 150.0)
        .ok_or("no clock text in the middle of the bar")?;
    let [x0, y0, x1, y1] = clock;
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    ensure!(
        (cx - 640).abs() <= 8,
        "the clock is not centred across: {clock:?}"
    );
    ensure!(
        (cy - mid_y).abs() <= 4,
        "the clock is not centred in the bar's height: {clock:?}"
    );
    ensure!(
        // The time and the date (victi-config's default clock).
        (10..=180).contains(&(x1 - x0)),
        "the clock text has an odd width: {clock:?}"
    );
    Ok(())
}

fn assert_bar(state: &serde_json::Value, image: &Image) {
    if let Err(e) = check_bar(state, image) {
        panic!("{e}");
    }
}

fn bar_layer(state: &serde_json::Value) -> Option<&serde_json::Value> {
    state["layers"]
        .as_array()?
        .iter()
        .find(|l| l["layer"] == "top" && l["exclusive_zone"] == BAR_HEIGHT && l["mapped"] == true)
}

/// Checks that the listed windows, and only they, exist, are shown and are
/// where expected.
fn assert_geometry(state: &serde_json::Value, expected: &[(&str, [i32; 4])]) {
    let count = state["windows"].as_array().map_or(0, Vec::len);
    assert_eq!(count, expected.len(), "number of windows");
    for (app_id, r) in expected {
        let w = window(state, app_id).unwrap_or_else(|| panic!("no window {app_id}"));
        assert_eq!(rect(&w["rect"]), *r, "geometry of window {app_id}");
        assert_eq!(w["visible"], true, "window {app_id} is not shown");
    }
}

/// [`assert_geometry`], and each window on screen is filled with its
/// colour in the picture.
fn assert_windows(
    state: &serde_json::Value,
    image: &Image,
    expected: &[(&str, [i32; 4], [u8; 3])],
) {
    let geometry: Vec<(&str, [i32; 4])> = expected.iter().map(|(id, r, _)| (*id, *r)).collect();
    assert_geometry(state, &geometry);
    for (app_id, r, color) in expected {
        if r[0] + r[2] > 0 && r[0] < OUTPUT[2] {
            image.assert_filled(*r, *color, &format!("window {app_id}"));
        }
    }
}

#[test]
fn thin_slice() {
    let out = output_dir("slice");
    // No wallpaper (victi-shell draws one since 684fc88): the slice checks
    // the layout against limen's bare background.
    let mut s = Session::start_with_files(
        "slice",
        "limen,metator,shell",
        &out,
        METATOR_TOML,
        &[("shell.toml", "version = 1\n[wallpaper]\nenabled = false\n")],
    );

    // 1. The bar alone.
    let state = s.wait_for("the bar and the usable area below it", |st| {
        bar_layer(st).is_some() && rect(&st["output"]["usable_area"]) == USABLE
    });
    // scaena lays the clock out over its first frames (its text and the
    // pill's size are measured as it goes), so the picture is waited for too.
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    let image = loop {
        let image = s.snapshot("01-bar");
        match check_bar(&state, &image) {
            Ok(()) => break image,
            Err(e) if std::time::Instant::now() > deadline => {
                s.fail(&format!("the bar never looked right: {e}"))
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    };
    image.assert_color(640, 400, BACKGROUND, 2, "the empty desktop");
    assert!(layer(&state, "nothing").is_none());

    // 2. One window: the first column, focused.
    s.open_window("a", RED.0);
    let state = s.wait_for("one window in the first column", |st| {
        window(st, "a").is_some_and(|w| rect(&w["rect"]) == framed(tile(0)))
            && focused(st).as_deref() == Some("a")
    });
    let image = s.snapshot("02-one-window");
    assert_bar(&state, &image);
    assert_windows(&state, &image, &[("a", framed(tile(0)), RED.1)]);
    image.assert_color(900, 400, BACKGROUND, 2, "right of the only column");

    // 3. Two windows: side by side, the newest focused, a gap between.
    s.open_window("b", GREEN.0);
    let state = s.wait_for("two columns", |st| {
        window(st, "b").is_some_and(|w| rect(&w["rect"]) == framed(tile(1)))
            && focused(st).as_deref() == Some("b")
    });
    let image = s.snapshot("03-two-windows");
    assert_bar(&state, &image);
    assert_windows(
        &state,
        &image,
        &[
            ("a", framed(tile(0)), RED.1),
            ("b", framed(tile(1)), GREEN.1),
        ],
    );
    image.assert_color(640, 400, BACKGROUND, 2, "the gap between the columns");
    // The bar's surface covers the output, but only its islands take the
    // pointer: a click on a window below them reaches the window (metator
    // focuses it), and so does one on the other again.
    for (id, column) in [("a", 0), ("b", 1)] {
        let (x, y) = {
            let [x, y, w, h] = tile(column);
            (x + w / 2, y + h / 2)
        };
        s.click(f64::from(x), f64::from(y));
        s.wait_for(
            &format!("a click through the bar's surface to focus {id}"),
            |st| focused(st).as_deref() == Some(id),
        );
    }

    // 4. Three windows: the strip scrolls so the newest column is whole.
    s.open_window("c", BLUE.0);
    let three = [
        ("a", framed(tile(-1)), RED.1),
        ("b", framed(tile(0)), GREEN.1),
        ("c", framed(tile(1)), BLUE.1),
    ];
    let state = s.wait_for("three columns, scrolled", |st| {
        three
            .iter()
            .all(|(id, r, _)| window(st, id).is_some_and(|w| rect(&w["rect"]) == *r))
            && focused(st).as_deref() == Some("c")
    });
    let image = s.snapshot("04-three-windows");
    assert_bar(&state, &image);
    assert_windows(&state, &image, &three);

    // 5. Stacking (`set-mode stacking`; Super+Space would go to tiling
    // first). Windows on screen keep their place and size; the one
    // scrolled off is gathered in the middle of the usable area, keeping
    // its size.
    assert_eq!(s.metator(&["state"])["state"]["mode"], "scrolling");
    s.metator(&["action", "set-mode", "stacking"]);
    let gathered = {
        let [_, _, w, h] = tile(0);
        [
            USABLE[0] + (USABLE[2] - w) / 2,
            USABLE[1] + (USABLE[3] - h) / 2,
            w,
            h,
        ]
    };
    // Stacked, every window gets a title bar inside the box it had.
    let stacked = [
        ("a", titled(gathered)),
        ("b", titled(tile(0))),
        ("c", titled(tile(1))),
    ];
    let state = s.wait_for("stacking mode", |st| {
        stacked
            .iter()
            .all(|(id, r)| window(st, id).is_some_and(|w| rect(&w["rect"]) == *r))
    });
    let image = s.snapshot("05-stacking");
    assert_bar(&state, &image);
    assert_geometry(&state, &stacked);
    image.assert_filled(titled(tile(0)), GREEN.1, "window b");
    image.assert_filled(titled(tile(1)), BLUE.1, "window c");
    // a is gathered but stays below b and c: only its middle strip, in the
    // gap between them, shows.
    // (The frames of b and c cast a soft shadow into the gap, so a is
    // darkened there a little.)
    let [r, g, b] = image.pixel(640, 400);
    assert!(
        (150..=200).contains(&r) && g < 70 && b < 70,
        "window a between b and c: pixel (640, 400) of {} is {:?}",
        image.path.display(),
        [r, g, b]
    );
    assert_eq!(
        focused(&state).as_deref(),
        Some("c"),
        "focus kept by the mode switch"
    );

    // 6. Super+Space: from stacking the next mode is scrolling, back to
    // the columns.
    s.chord(&[key::LEFTMETA], key::SPACE);
    let state = s.wait_for("scrolling mode again", |st| {
        three
            .iter()
            .all(|(id, r, _)| window(st, id).is_some_and(|w| rect(&w["rect"]) == *r))
    });
    let image = s.snapshot("06-scrolling-again");
    assert_bar(&state, &image);
    assert_windows(&state, &image, &three);

    // 7. Super+Q closes the focused window (c); the others close up and the
    // neighbour gets the focus.
    s.chord(&[key::LEFTMETA], key::Q);
    let state = s.wait_for("c closed and the rest laid out again", |st| {
        window(st, "c").is_none()
            && window(st, "a").is_some_and(|w| rect(&w["rect"]) == framed(tile(0)))
            && window(st, "b").is_some_and(|w| rect(&w["rect"]) == framed(tile(1)))
            && focused(st).as_deref() == Some("b")
    });
    let image = s.snapshot("07-closed");
    assert_bar(&state, &image);
    assert_windows(
        &state,
        &image,
        &[
            ("a", framed(tile(0)), RED.1),
            ("b", framed(tile(1)), GREEN.1),
        ],
    );
    image.assert_color(640, 400, BACKGROUND, 2, "the gap between the columns");
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    while !s.stub("c").has_exited() {
        assert!(
            std::time::Instant::now() < deadline,
            "the stub client of c did not exit after its window closed"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    // 8. A client going away closes its window too.
    s.stub("a").kill();
    let state = s.wait_for("a gone, b alone", |st| {
        window(st, "a").is_none()
            && window(st, "b").is_some_and(|w| rect(&w["rect"]) == framed(tile(0)))
    });
    let image = s.snapshot("08-last-window");
    assert_bar(&state, &image);
    assert_windows(&state, &image, &[("b", framed(tile(0)), GREEN.1)]);

    s.stop();
}
