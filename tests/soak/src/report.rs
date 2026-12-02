//! The report of a run, from what the run wrote (`steps.jsonl`,
//! `samples.jsonl`, `events.jsonl`, `logkinds.json`, `end.json`): verdicts
//! first, then memory and the rest per process, latencies, idle, the log.
//! `victi-soak report DIR` writes it again for a finished (or stopped) run.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

fn lines(path: &Path) -> Vec<Value> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// Least squares slope of y over x.
pub fn slope(points: &[(f64, f64)]) -> f64 {
    let n = points.len() as f64;
    if n < 3.0 {
        return 0.0;
    }
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    if sxx == 0.0 { 0.0 } else { sxy / sxx }
}

/// Kendall's tau of y against time: 1 is monotonic growth, 0 none.
pub fn kendall(points: &[(f64, f64)]) -> f64 {
    let step = (points.len() / 200).max(1);
    let p: Vec<&(f64, f64)> = points.iter().step_by(step).collect();
    let (mut c, mut d) = (0i64, 0i64);
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            let s = (p[j].0 - p[i].0) * (p[j].1 - p[i].1);
            if s > 0.0 {
                c += 1;
            } else if s < 0.0 {
                d += 1;
            }
        }
    }
    if c + d == 0 {
        0.0
    } else {
        (c - d) as f64 / (c + d) as f64
    }
}

fn pct(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let i = ((v.len() - 1) as f64 * q).round() as usize;
    v[i]
}

fn mb(kb: f64) -> String {
    format!("{:.1}", kb / 1024.0)
}

/// One process's series: (t, value) per metric, per pid segment.
#[derive(Default, Debug)]
struct Series {
    segments: Vec<(i64, Vec<Value>)>,
}

fn series(samples: &[Value]) -> BTreeMap<String, Series> {
    let mut by: BTreeMap<String, Series> = BTreeMap::new();
    for s in samples {
        let t = s["t"].as_f64().unwrap_or(0.0);
        for p in s["procs"].as_array().map_or(&[][..], Vec::as_slice) {
            if p["core"] != true {
                continue;
            }
            let role = p["role"].as_str().unwrap_or("?").to_string();
            let pid = p["pid"].as_i64().unwrap_or(0);
            let mut p = p.clone();
            p["t"] = json!(t);
            // The host swaps under load: memory counts what was swapped out too.
            if let Some(swap) = p["swap"].as_f64() {
                for key in ["rss", "pss"] {
                    if let Some(v) = p[key].as_f64() {
                        p[key] = json!(v + swap);
                    }
                }
            }
            let e = by.entry(role).or_default();
            match e.segments.last_mut() {
                Some((last, v)) if *last == pid => v.push(p),
                _ => e.segments.push((pid, vec![p])),
            }
        }
    }
    by
}

struct Trend {
    start: f64,
    warm: f64,
    end: f64,
    max: f64,
    per_hour: f64,
    tau: f64,
    span_h: f64,
}

fn trend(seg: &[Value], key: &str, warm_t: f64) -> Option<Trend> {
    let pts: Vec<(f64, f64)> = seg
        .iter()
        .filter_map(|p| Some((p["t"].as_f64()?, p[key].as_f64()?)))
        .collect();
    if pts.is_empty() {
        return None;
    }
    let after: Vec<(f64, f64)> = pts.iter().copied().filter(|p| p.0 >= warm_t).collect();
    let use_pts = if after.len() >= 5 { &after } else { &pts };
    let warm = use_pts.first().map_or(pts[0].1, |p| p.1);
    let span_h = (use_pts.last().unwrap().0 - use_pts.first().unwrap().0) / 3600.0;
    Some(Trend {
        start: pts[0].1,
        warm,
        end: pts.last().unwrap().1,
        max: pts.iter().map(|p| p.1).fold(f64::MIN, f64::max),
        per_hour: slope(use_pts) * 3600.0,
        tau: kendall(use_pts),
        span_h,
    })
}

/// Grows steadily: a clear upward trend over a long enough stretch, by more
/// than noise.
fn grows(tr: &Trend, key: &str) -> bool {
    let growth = tr.end - tr.warm;
    let enough = match key {
        "rss" | "pss" | "anon" => growth > 4096.0 && growth > tr.warm * 0.05,
        "fds" => growth >= 5.0,
        "threads" => growth >= 3.0,
        _ => growth > 0.0,
    };
    tr.span_h > 0.05 && tr.tau > 0.5 && tr.per_hour > 0.0 && enough
}

pub fn write(dir: &Path, warmup_minutes: f64) -> Result<PathBuf, String> {
    let steps = lines(&dir.join("steps.jsonl"));
    let samples = lines(&dir.join("samples.jsonl"));
    let events = lines(&dir.join("events.jsonl"));
    let config: Value = fs::read_to_string(dir.join("config.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let end: Value = fs::read_to_string(dir.join("end.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let logs: Value = fs::read_to_string(dir.join("logkinds.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    if steps.is_empty() && samples.is_empty() {
        return Err(format!("nothing in {}", dir.display()));
    }
    let duration = end["seconds"]
        .as_f64()
        .or_else(|| samples.last().and_then(|s| s["t"].as_f64()))
        .unwrap_or(0.0);
    let warm_t = (warmup_minutes * 60.0).min(duration * 0.25);
    let mut r = String::new();
    let mut summary = serde_json::Map::new();
    let _ = writeln!(r, "# Soak report\n");
    let _ = writeln!(
        r,
        "Seed **{}**, {}, {} planned{}; ran **{:.1} min**, **{} steps**. Ending: {}.\n",
        config["seed"],
        if config["gpu"] == true {
            "RTX 4060 (hardware Vulkan)"
        } else {
            "lavapipe (software Vulkan)"
        },
        config["only"]
            .as_array()
            .map_or(format!("{} min", config["minutes"]), |o| format!(
                "loop of `{}` ×{}",
                o[0].as_str().unwrap_or("?"),
                o[1]
            )),
        if config["outputs"].is_string() {
            format!(", outputs `{}`", config["outputs"].as_str().unwrap())
        } else {
            String::new()
        },
        duration / 60.0,
        steps.len(),
        end["ending"]
            .as_str()
            .unwrap_or("(no end.json: the run was stopped)"),
    );
    if let Some(caps) = events.iter().find(|e| e["event"] == "caps") {
        let missing: Vec<String> = caps["data"]
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(_, v)| **v == false)
                    .map(|(k, _)| k.clone())
                    .collect()
            })
            .unwrap_or_default();
        let _ = writeln!(
            r,
            "Not available here: {}.\n",
            if missing.is_empty() {
                "nothing".into()
            } else {
                missing.join(", ")
            }
        );
    }
    for p in end["stop_problems"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
    {
        let _ = writeln!(
            r,
            "- Stopping the session: {}",
            p.as_str().unwrap_or("").lines().next().unwrap_or("")
        );
    }

    // ---- verdicts
    let _ = writeln!(r, "\n## Verdicts\n");
    let hangs: Vec<&Value> = events.iter().filter(|e| e["event"] == "hang").collect();
    for h in &hangs {
        let _ = writeln!(
            r,
            "- **HANG/CRASH** at step {}: {}",
            h["step"],
            h["data"]["reason"].as_str().unwrap_or("")
        );
    }
    let mut groups: BTreeMap<String, (u64, u64, String, BTreeSet<String>)> = BTreeMap::new();
    for e in events.iter().filter(|e| e["event"] == "violation") {
        let msg = e["data"]["message"].as_str().unwrap_or("");
        let key = crate::logscan::fold(msg)
            .chars()
            .take(140)
            .collect::<String>();
        let class = e["data"]["class"].as_str().unwrap_or("?").to_string();
        let g = groups.entry(key).or_insert((
            0,
            e["step"].as_u64().unwrap_or(0),
            msg.to_string(),
            BTreeSet::new(),
        ));
        g.0 += 1;
        g.3.insert(class);
    }
    let mut gv: Vec<_> = groups.iter().collect();
    gv.sort_by_key(|a| std::cmp::Reverse(a.1.0));
    if gv.is_empty() && hangs.is_empty() {
        let _ = writeln!(r, "No hang, no crash, no failed check.");
    }
    for (_, (n, first, example, classes)) in &gv {
        let _ = writeln!(
            r,
            "- **{n}×** (first at step {first}, in {}): {}",
            classes.iter().cloned().collect::<Vec<_>>().join(", "),
            example.chars().take(400).collect::<String>()
        );
    }
    summary.insert("violations".into(), json!(gv.iter().map(|(_, (n, f, e, c))| json!({"count": n, "first_step": f, "example": e, "classes": c})).collect::<Vec<_>>()));

    // ---- memory and friends
    let by = series(&samples);
    let _ = writeln!(
        r,
        "\n## Processes (start → after warm-up → end; growth after warm-up)\n"
    );
    let _ = writeln!(
        r,
        "Warm-up: the first {:.0} min. Growth is flagged when Kendall's τ > 0.5 over the stretch after warm-up and it grew by more than noise (memory 4 MB and 5 %, 5 fds, 3 threads). Memory is resident plus swapped out (`smaps_rollup` Swap), since the host swaps under load.\n",
        warm_t / 60.0
    );
    let _ = writeln!(
        r,
        "| process | pids | RSS+swap MB | PSS+swap MB | fds | threads | RSS+swap slope MB/h (τ) | PSS+swap slope MB/h (τ) | flag |"
    );
    let _ = writeln!(r, "|---|---|---|---|---|---|---|---|---|");
    let mut flagged: Vec<(String, String, f64)> = Vec::new();
    let mut table = Vec::new();
    for (role, s) in &by {
        // The longest segment after warm-up stands for the process.
        let seg = s
            .segments
            .iter()
            .max_by_key(|(_, v)| {
                v.iter()
                    .filter(|p| p["t"].as_f64().unwrap_or(0.0) >= warm_t)
                    .count()
            })
            .map(|(_, v)| v.as_slice())
            .unwrap_or(&[]);
        let cell = |key: &str, kb: bool| -> (String, Option<Trend>) {
            match trend(seg, key, warm_t) {
                Some(t) => (
                    if kb {
                        format!("{} → {} → {}", mb(t.start), mb(t.warm), mb(t.end))
                    } else {
                        format!("{:.0} → {:.0} → {:.0}", t.start, t.warm, t.end)
                    },
                    Some(t),
                ),
                None => ("–".into(), None),
            }
        };
        let (rss, trss) = cell("rss", true);
        let (pss, tpss) = cell("pss", true);
        let (fds, tfds) = cell("fds", false);
        let (thr, tthr) = cell("threads", false);
        let mut flags = Vec::new();
        for (key, t) in [
            ("rss", &trss),
            ("pss", &tpss),
            ("fds", &tfds),
            ("threads", &tthr),
        ] {
            if let Some(t) = t
                && grows(t, key)
            {
                let rate = if key == "rss" || key == "pss" {
                    t.per_hour / 1024.0
                } else {
                    t.per_hour
                };
                flags.push(format!("{key} +{rate:.1}/h"));
                flagged.push((role.clone(), key.to_string(), rate));
            }
        }
        let sl = |t: &Option<Trend>| {
            t.as_ref().map_or("–".into(), |t| {
                format!("{:+.2} ({:.2})", t.per_hour / 1024.0, t.tau)
            })
        };
        let _ = writeln!(
            r,
            "| {role} | {} | {rss} | {pss} | {fds} | {thr} | {} | {} | {} |",
            s.segments.len(),
            sl(&trss),
            sl(&tpss),
            if flags.is_empty() {
                String::new()
            } else {
                format!("**{}**", flags.join(", "))
            }
        );
        table.push(json!({
            "role": role, "pids": s.segments.len(),
            "rss": trss.as_ref().map(|t| [t.start, t.warm, t.end, t.max, t.per_hour, t.tau]),
            "pss": tpss.as_ref().map(|t| [t.start, t.warm, t.end, t.max, t.per_hour, t.tau]),
            "fds": tfds.as_ref().map(|t| [t.start, t.warm, t.end, t.max, t.per_hour, t.tau]),
            "threads": tthr.as_ref().map(|t| [t.start, t.warm, t.end, t.max, t.per_hour, t.tau]),
            "flags": flags,
        }));
    }
    summary.insert("processes".into(), json!(table));
    summary.insert("flagged".into(), json!(flagged));

    // GPU memory.
    let gpu_rows: Vec<String> = by
        .iter()
        .filter_map(|(role, s)| {
            let seg = s.segments.last()?.1.as_slice();
            let t = trend(seg, "gpu", warm_t)?;
            Some(format!(
                "| {role} | {:.0} | {:.0} | {:.0} | {:+.1} ({:.2}) |",
                t.start, t.end, t.max, t.per_hour, t.tau
            ))
        })
        .collect();
    if !gpu_rows.is_empty() {
        let _ = writeln!(
            r,
            "\nGPU memory (nvidia-smi, MiB):\n\n| process | start | end | max | slope MiB/h (τ) |\n|---|---|---|---|---|"
        );
        for row in gpu_rows {
            let _ = writeln!(r, "{row}");
        }
    }

    // CPU over the run.
    let _ = writeln!(
        r,
        "\nCPU time over the whole run (s), per process (all its pids):\n"
    );
    let tps = crate::monitor::ticks_per_second();
    let mut cpu_rows = Vec::new();
    for (role, s) in &by {
        let total: f64 = s
            .segments
            .iter()
            .map(|(_, v)| {
                let a = v.first().and_then(|p| p["cpu"].as_f64()).unwrap_or(0.0);
                let b = v.last().and_then(|p| p["cpu"].as_f64()).unwrap_or(0.0);
                (b - a).max(0.0)
            })
            .sum::<f64>()
            / tps;
        cpu_rows.push(format!("{role} {total:.0}"));
    }
    let _ = writeln!(r, "{}\n", cpu_rows.join(" · "));

    // ---- correlation of growth with action classes
    let _ = writeln!(r, "\n## What grows with what\n");
    let _ = writeln!(
        r,
        "Mean change of resident memory (KB) and open files of each core process across one step of each class (from the samples taken after every step; same pid before and after).\n"
    );
    let mut per: BTreeMap<(String, String), (f64, f64, f64, u64)> = BTreeMap::new();
    let mut prev: Option<&Value> = None;
    for s in &steps {
        if let Some(p) = prev {
            let class = s["class"].as_str().unwrap_or("?").to_string();
            if let (Some(a), Some(b)) = (p["q"].as_object(), s["q"].as_object()) {
                for (k, vb) in b {
                    if let Some(va) = a.get(k) {
                        let role = k.split('#').next().unwrap_or(k).to_string();
                        let drss = vb[0].as_f64().unwrap_or(0.0) - va[0].as_f64().unwrap_or(0.0);
                        let dfd = vb[1].as_f64().unwrap_or(0.0) - va[1].as_f64().unwrap_or(0.0);
                        let e = per
                            .entry((role, class.clone()))
                            .or_insert((0.0, 0.0, 0.0, 0));
                        e.0 += drss;
                        e.1 += drss * drss;
                        e.2 += dfd;
                        e.3 += 1;
                    }
                }
            }
        }
        prev = Some(s);
    }
    let roles: BTreeSet<String> = per.keys().map(|(r, _)| r.clone()).collect();
    let mut corr = Vec::new();
    for role in &roles {
        let mut rows: Vec<(String, f64, f64, f64, u64)> = per
            .iter()
            .filter(|((r, _), _)| r == role)
            .map(|((_, c), (s, s2, fd, n))| {
                let n_f = *n as f64;
                let mean = s / n_f;
                let var = (s2 / n_f - mean * mean).max(0.0);
                let tstat = if var > 0.0 {
                    mean / (var / n_f).sqrt()
                } else {
                    0.0
                };
                (c.clone(), mean, tstat, fd / n_f, *n)
            })
            .collect();
        rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let top: Vec<String> = rows
            .iter()
            .filter(|r| r.1 > 4.0 && r.4 >= 5)
            .take(4)
            .map(|(c, m, t, fd, n)| format!("{c} {m:+.0} KB (t {t:.1}, fds {fd:+.2}, n {n})"))
            .collect();
        if !top.is_empty() {
            let _ = writeln!(r, "- **{role}**: {}", top.join("; "));
        }
        corr.push(json!({"role": role, "classes": rows.iter().map(|(c, m, t, fd, n)| json!({"class": c, "kb": m, "t": t, "fds": fd, "n": n})).collect::<Vec<_>>()}));
    }
    summary.insert("per_class".into(), json!(corr));

    // ---- steps by class
    let _ = writeln!(
        r,
        "\n## Steps by class\n\n| class | steps | ok | skipped | failed | median ms | p95 ms |\n|---|---|---|---|---|---|---|"
    );
    let mut classes: BTreeMap<String, (u64, u64, u64, u64, Vec<f64>)> = BTreeMap::new();
    for s in &steps {
        let c = classes
            .entry(s["class"].as_str().unwrap_or("?").to_string())
            .or_default();
        c.0 += 1;
        match s["outcome"].as_str() {
            Some("ok") => c.1 += 1,
            Some("skip") => c.2 += 1,
            _ => c.3 += 1,
        }
        c.4.push(s["ms"].as_f64().unwrap_or(0.0));
    }
    for (name, (n, ok, sk, bad, ms)) in classes.iter_mut() {
        let p50 = pct(ms, 0.5);
        let p95 = pct(ms, 0.95);
        let _ = writeln!(
            r,
            "| {name} | {n} | {ok} | {sk} | {bad} | {p50:.0} | {p95:.0} |"
        );
    }
    let skips: BTreeMap<String, u64> =
        steps
            .iter()
            .filter(|s| s["outcome"] == "skip")
            .fold(BTreeMap::new(), |mut m, s| {
                *m.entry(format!(
                    "{}: {}",
                    s["class"].as_str().unwrap_or(""),
                    s["message"].as_str().unwrap_or("")
                ))
                .or_default() += 1;
                m
            });
    if !skips.is_empty() {
        let _ = writeln!(
            r,
            "\nSkipped steps: {}",
            skips
                .iter()
                .map(|(k, v)| format!("{k} ({v})"))
                .collect::<Vec<_>>()
                .join("; ")
        );
    }

    // ---- latencies and drift
    let _ = writeln!(
        r,
        "\n## Latencies (ms) and drift\n\n| what | n | median | p95 | max | median 1st quarter | median last quarter | drift |\n|---|---|---|---|---|---|---|---|"
    );
    let mut lat: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
    for s in &steps {
        let t = s["t"].as_f64().unwrap_or(0.0);
        for l in s["lat"].as_array().map_or(&[][..], Vec::as_slice) {
            if let (Some(n), Some(ms)) = (l[0].as_str(), l[1].as_f64()) {
                lat.entry(n.to_string()).or_default().push((t, ms));
            }
        }
    }
    let mut lat_json = Vec::new();
    for (name, v) in &lat {
        let mut all: Vec<f64> = v.iter().map(|p| p.1).collect();
        let q = duration / 4.0;
        let mut first: Vec<f64> = v.iter().filter(|p| p.0 < q).map(|p| p.1).collect();
        let mut last: Vec<f64> = v.iter().filter(|p| p.0 >= 3.0 * q).map(|p| p.1).collect();
        let (m1, m4) = (pct(&mut first, 0.5), pct(&mut last, 0.5));
        let drift = if m1.is_finite() && m4.is_finite() && m1 > 0.0 {
            m4 / m1
        } else {
            f64::NAN
        };
        let p50 = pct(&mut all, 0.5);
        let p95 = pct(&mut all, 0.95);
        let max = all.iter().cloned().fold(f64::MIN, f64::max);
        let mark = if drift.is_finite() && drift > 1.5 && first.len() >= 5 && last.len() >= 5 {
            " **slower**"
        } else {
            ""
        };
        let _ = writeln!(
            r,
            "| {name} | {} | {p50:.0} | {p95:.0} | {max:.0} | {m1:.0} | {m4:.0} | {drift:.2}{mark} |",
            v.len()
        );
        lat_json.push(json!({"name": name, "n": v.len(), "p50": p50, "p95": p95, "max": max, "q1": m1, "q4": m4, "drift": drift}));
    }
    summary.insert("latency".into(), json!(lat_json));

    // ---- idle
    let idles: Vec<&Value> = events.iter().filter(|e| e["event"] == "idle").collect();
    if !idles.is_empty() {
        let quiet: Vec<&&Value> = idles
            .iter()
            .filter(|e| {
                e["data"]["busy_clients"]
                    .as_array()
                    .is_some_and(|a| a.is_empty())
            })
            .collect();
        let _ = writeln!(
            r,
            "\n## Idle\n\n{} idle periods, {} with nothing animating.",
            idles.len(),
            quiet.len()
        );
        if !quiet.is_empty() {
            let mut fpm: Vec<f64> = quiet
                .iter()
                .filter_map(|e| e["data"]["frames_per_min"].as_f64())
                .collect();
            let _ = writeln!(
                r,
                "Frames drawn while nothing animated: median {:.1}/min, max {:.1}/min.",
                pct(&mut fpm.clone(), 0.5),
                fpm.iter().cloned().fold(0.0, f64::max)
            );
            fpm.clear();
            let mut cpu: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            let mut wake: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            for e in &quiet {
                for (k, v) in e["data"]["cpu_ms_per_s"].as_object().into_iter().flatten() {
                    cpu.entry(k.clone())
                        .or_default()
                        .push(v.as_f64().unwrap_or(0.0));
                }
                for (k, v) in e["data"]["wakeups_per_s"].as_object().into_iter().flatten() {
                    wake.entry(k.clone())
                        .or_default()
                        .push(v.as_f64().unwrap_or(0.0));
                }
            }
            let _ = writeln!(
                r,
                "\n| process | CPU ms/s (median, max) | wake-ups/s (median, max) |\n|---|---|---|"
            );
            for (k, v) in cpu.iter_mut() {
                let w = wake.get_mut(k).cloned().unwrap_or_default();
                let mut w2 = w.clone();
                let _ = writeln!(
                    r,
                    "| {k} | {:.2}, {:.2} | {:.1}, {:.1} |",
                    pct(v, 0.5),
                    v.iter().cloned().fold(0.0, f64::max),
                    pct(&mut w2, 0.5),
                    w.iter().cloned().fold(0.0, f64::max)
                );
            }
            // By thread (the busiest of each period, `threads`): which
            // thread of a part wakes, and in how many periods.
            let mut by_thread: BTreeMap<(String, String), Vec<(f64, f64)>> = BTreeMap::new();
            for e in &quiet {
                for t in e["data"]["threads"].as_array().into_iter().flatten() {
                    by_thread
                        .entry((
                            t["role"].as_str().unwrap_or("?").to_string(),
                            t["comm"].as_str().unwrap_or("?").to_string(),
                        ))
                        .or_default()
                        .push((
                            t["wakes"].as_f64().unwrap_or(0.0),
                            t["cpu_ms"].as_f64().unwrap_or(0.0),
                        ));
                }
            }
            if !by_thread.is_empty() {
                let mut rows: Vec<_> = by_thread.into_iter().collect();
                rows.sort_by(|a, b| {
                    let m = |v: &Vec<(f64, f64)>| v.iter().map(|x| x.0).fold(0.0, f64::max);
                    m(&b.1).total_cmp(&m(&a.1))
                });
                let _ = writeln!(
                    r,
                    "\nBy thread (periods in which it was among the busiest, of {}): wake-ups/s and CPU ms/s, median and max.\n\n| process | thread | periods | wake-ups/s | CPU ms/s |\n|---|---|---|---|---|",
                    quiet.len()
                );
                for ((role, comm), v) in rows.iter().take(30) {
                    let mut w: Vec<f64> = v.iter().map(|x| x.0).collect();
                    let mut c: Vec<f64> = v.iter().map(|x| x.1).collect();
                    let (wm, cm) = (
                        w.iter().cloned().fold(0.0, f64::max),
                        c.iter().cloned().fold(0.0, f64::max),
                    );
                    let _ = writeln!(
                        r,
                        "| {role} | {comm} | {} | {:.1}, {:.1} | {:.2}, {:.2} |",
                        v.len(),
                        pct(&mut w, 0.5),
                        wm,
                        pct(&mut c, 0.5),
                        cm
                    );
                }
            }
        }
    }

    // ---- the log
    let _ = writeln!(r, "\n## The log\n");
    let bytes = logs["bytes"].as_f64().unwrap_or(0.0);
    let _ = writeln!(
        r,
        "session.log: {:.1} MB in {:.0} min ({:.0} KB/min); lines by level: {}.\n",
        bytes / 1048576.0,
        duration / 60.0,
        bytes / 1024.0 / (duration / 60.0).max(1.0),
        logs["lines"]
    );
    let mut kinds: Vec<&Value> = logs["kinds"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let rank = |l: &str| match l {
        "panic" => 0,
        "protocol" => 1,
        "error" => 2,
        _ => 3,
    };
    kinds.sort_by(|a, b| {
        rank(a["level"].as_str().unwrap_or(""))
            .cmp(&rank(b["level"].as_str().unwrap_or("")))
            .then(b["count"].as_u64().cmp(&a["count"].as_u64()))
    });
    let _ = writeln!(
        r,
        "{} kinds of panic, protocol, error and warning lines:\n",
        kinds.len()
    );
    for k in kinds.iter().take(60) {
        let _ = writeln!(
            r,
            "- {} ×{} (from step {}, last {}): `{}`",
            k["level"].as_str().unwrap_or(""),
            k["count"],
            k["first_step"],
            k["last_step"],
            k["example"]
                .as_str()
                .unwrap_or("")
                .replace('`', "'")
                .chars()
                .take(260)
                .collect::<String>()
        );
    }
    if kinds.len() > 60 {
        let _ = writeln!(r, "- … {} more in logkinds.json", kinds.len() - 60);
    }
    let _ = writeln!(r, "\nMost frequent other lines:\n");
    for c in logs["chatter"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .take(8)
    {
        let _ = writeln!(
            r,
            "- ×{}: `{}`",
            c[1],
            c[0].as_str().unwrap_or("").replace('`', "'")
        );
    }
    let client_errors: Vec<&Value> = events
        .iter()
        .filter(|e| e["event"] == "client-errors")
        .collect();
    if !client_errors.is_empty() {
        let mut kinds: BTreeMap<String, u64> = BTreeMap::new();
        for e in &client_errors {
            for l in e["data"]["lines"].as_array().map_or(&[][..], Vec::as_slice) {
                *kinds
                    .entry(format!(
                        "{}: {}",
                        e["data"]["kind"].as_str().unwrap_or(""),
                        l.as_str().unwrap_or("")
                    ))
                    .or_default() += 1;
            }
        }
        let _ = writeln!(
            r,
            "\nErrors in clients' own output ({} clients):\n",
            client_errors.len()
        );
        for (k, n) in kinds.iter().take(30) {
            let _ = writeln!(
                r,
                "- ×{n}: `{}`",
                k.replace('`', "'").chars().take(220).collect::<String>()
            );
        }
    }

    // ---- restarts, runtime dir, zombies
    let _ = writeln!(r, "\n## Restarts, files, zombies\n");
    if let Some(last) = samples.last() {
        let _ = writeln!(
            r,
            "Starts by the launcher (the first included): {}.",
            last["starts"]
        );
    }
    let gaveup: Vec<&Value> = logs["launcher_events"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|e| {
                    e[2].as_str()
                        .is_some_and(|s| s.contains("given up") || s.contains("giving up"))
                })
                .collect()
        })
        .unwrap_or_default();
    for g in gaveup {
        let _ = writeln!(r, "- **given up** at step {}: {}", g[0], g[2]);
    }
    if let (Some(a), Some(b)) = (samples.first(), samples.last()) {
        let _ = writeln!(
            r,
            "Runtime directory: {} → {} files, {} → {} sockets, {:.1} → {:.1} MB. Output directory {:.1} → {:.1} MB.",
            a["runtime"]["files"],
            b["runtime"]["files"],
            a["runtime"]["sockets"],
            b["runtime"]["sockets"],
            a["runtime"]["bytes"].as_f64().unwrap_or(0.0) / 1048576.0,
            b["runtime"]["bytes"].as_f64().unwrap_or(0.0) / 1048576.0,
            a["out_bytes"].as_f64().unwrap_or(0.0) / 1048576.0,
            b["out_bytes"].as_f64().unwrap_or(0.0) / 1048576.0
        );
        let pts: Vec<(f64, f64)> = samples
            .iter()
            .filter_map(|s| {
                Some((
                    s["t"].as_f64()?,
                    s["runtime"]["files"].as_f64()? + s["runtime"]["sockets"].as_f64()?,
                ))
            })
            .collect();
        let _ = writeln!(
            r,
            "Runtime directory entries: slope {:+.1}/h (τ {:.2}).",
            slope(&pts) * 3600.0,
            kendall(&pts)
        );
        let lw: Vec<(f64, f64)> = samples
            .iter()
            .filter_map(|s| Some((s["t"].as_f64()?, s["limen"]["windows"].as_f64()?)))
            .collect();
        let ll: Vec<(f64, f64)> = samples
            .iter()
            .filter_map(|s| Some((s["t"].as_f64()?, s["limen"]["layers"].as_f64()?)))
            .collect();
        let _ = writeln!(
            r,
            "limen: windows {} → {}, layer surfaces {} → {} (mapped {} → {}), shell surfaces {} → {}, capture {} → {}.",
            a["limen"]["windows"],
            b["limen"]["windows"],
            a["limen"]["layers"],
            b["limen"]["layers"],
            a["limen"]["mapped_layers"],
            b["limen"]["mapped_layers"],
            a["limen"]["shells"],
            b["limen"]["shells"],
            a["limen"]["capture"],
            b["limen"]["capture"]
        );
        let _ = writeln!(
            r,
            "limen's layer surfaces: slope {:+.1}/h (τ {:.2}); windows {:+.1}/h.",
            slope(&ll) * 3600.0,
            kendall(&ll),
            slope(&lw) * 3600.0
        );
        let zmax = samples
            .iter()
            .map(|s| s["zombies"].as_array().map_or(0, Vec::len))
            .max()
            .unwrap_or(0);
        let _ = writeln!(
            r,
            "Zombies (children of the session's processes): at most {zmax} at once."
        );
        let zs: BTreeSet<String> = samples
            .iter()
            .flat_map(|s| s["zombies"].as_array().cloned().unwrap_or_default())
            .map(|z| z[2].as_str().unwrap_or("").to_string())
            .collect();
        if !zs.is_empty() {
            let _ = writeln!(r, "Zombie programs seen: {zs:?}.");
        }
        let tmp_max = samples
            .iter()
            .flat_map(|s| s["procs"].as_array().cloned().unwrap_or_default())
            .filter(|p| p["core"] == true)
            .map(|p| {
                (
                    p["role"].as_str().unwrap_or("").to_string(),
                    p["tmp_files"].as_u64().unwrap_or(0),
                    p["deleted"].as_u64().unwrap_or(0),
                )
            })
            .fold(
                BTreeMap::new(),
                |mut m: BTreeMap<String, (u64, u64)>, (r, t, d)| {
                    let e = m.entry(r).or_default();
                    e.0 = e.0.max(t);
                    e.1 = e.1.max(d);
                    m
                },
            );
        let odd: Vec<String> = tmp_max
            .iter()
            .filter(|(_, (t, d))| *t > 0 || *d > 20)
            .map(|(r, (t, d))| format!("{r}: {t} under /tmp, {d} deleted"))
            .collect();
        if !odd.is_empty() {
            let _ = writeln!(r, "Open files (most at once): {}.", odd.join("; "));
        }
    }
    if let Some(rt) = events
        .iter()
        .rev()
        .find(|e| e["event"] == "runtime-at-stop")
    {
        let _ = writeln!(
            r,
            "Runtime directory before the stop: {}.",
            rt["data"]["entries"]
        );
    }
    objects_section(&mut r, &samples, warm_t);
    let path = dir.join("report.md");
    fs::write(&path, &r).map_err(|e| e.to_string())?;
    let _ = fs::write(
        dir.join("summary.json"),
        serde_json::to_string_pretty(&Value::Object(summary)).unwrap_or_default(),
    );
    Ok(path)
}

/// Wayland objects per client (limen's `clients`, by the part that is the
/// client) and the frames each part holds open (dmabufs, syncobjs, memfds).
/// A restarted part is shown by its longest-lived pid.
fn objects_section(r: &mut String, samples: &[Value], warm_t: f64) {
    let _ = writeln!(
        r,
        "\n## Wayland objects per client, frames held\n\n| part | pid | objects first → after warm-up → end (max) | slope/h after warm-up (τ) | most objects at the end | dmabuf | syncobj | memfd |\n|---|---|---|---|---|---|---|---|"
    );
    // role -> pid -> [(t, objects, top)]
    type Points = Vec<(f64, f64, Value)>;
    let mut by: BTreeMap<String, BTreeMap<i64, Points>> = BTreeMap::new();
    for s in samples {
        let t = s["t"].as_f64().unwrap_or(0.0);
        for o in s["objects"].as_array().map_or(&[][..], Vec::as_slice) {
            let role = o["role"].as_str().unwrap_or("?").to_string();
            if role.starts_with("client:") {
                continue;
            }
            by.entry(role)
                .or_default()
                .entry(o["pid"].as_i64().unwrap_or(0))
                .or_default()
                .push((t, o["objects"].as_f64().unwrap_or(0.0), o["top"].clone()));
        }
    }
    // role -> pid -> [(dmabuf, syncobj, memfd)]
    let mut fds: BTreeMap<(String, i64), Vec<[u64; 3]>> = BTreeMap::new();
    for s in samples {
        for p in s["procs"].as_array().map_or(&[][..], Vec::as_slice) {
            if p["dmabuf"].is_null() {
                continue;
            }
            fds.entry((
                p["role"].as_str().unwrap_or("?").to_string(),
                p["pid"].as_i64().unwrap_or(0),
            ))
            .or_default()
            .push([
                p["dmabuf"].as_u64().unwrap_or(0),
                p["syncobj"].as_u64().unwrap_or(0),
                p["memfd"].as_u64().unwrap_or(0),
            ]);
        }
    }
    let mut flagged = Vec::new();
    for (role, pids) in &by {
        let Some((pid, pts)) = pids.iter().max_by_key(|(_, v)| v.len()) else {
            continue;
        };
        let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
            continue;
        };
        let warm = pts.iter().find(|p| p.0 >= warm_t).unwrap_or(first);
        let max = pts.iter().map(|p| p.1).fold(0.0, f64::max);
        let after: Vec<(f64, f64)> = pts
            .iter()
            .filter(|p| p.0 >= warm_t)
            .map(|p| (p.0, p.1))
            .collect();
        let (sl, tau) = if after.len() >= 4 {
            (slope(&after) * 3600.0, kendall(&after))
        } else {
            (0.0, 0.0)
        };
        let grew = last.1 - warm.1;
        if tau > 0.5 && grew > 100.0 && grew > warm.1 * 0.2 {
            flagged.push(format!("{role} {:.0} → {:.0}", warm.1, last.1));
        }
        let top = last.2.as_array().map_or(String::new(), |a| {
            a.iter()
                .map(|i| format!("{} {}", i[0].as_str().unwrap_or("?"), i[1]))
                .collect::<Vec<_>>()
                .join(", ")
        });
        let f = fds.get(&(role.clone(), *pid));
        let fd = |k: usize| {
            f.and_then(|v| {
                Some(format!(
                    "{} → {} (max {})",
                    v.first()?[k],
                    v.last()?[k],
                    v.iter().map(|x| x[k]).max()?
                ))
            })
            .unwrap_or_else(|| "–".into())
        };
        let _ = writeln!(
            r,
            "| {role} | {pid}{} | {:.0} → {:.0} → {:.0} ({max:.0}) | {sl:+.0} ({tau:.2}) | {top} | {} | {} | {} |",
            if pids.len() > 1 {
                format!(" (of {})", pids.len())
            } else {
                String::new()
            },
            first.1,
            warm.1,
            last.1,
            fd(0),
            fd(1),
            fd(2)
        );
    }
    if by.is_empty() {
        let _ = writeln!(r, "\n(no `clients` in limen's state: an older limen)");
    }
    if !flagged.is_empty() {
        let _ = writeln!(
            r,
            "\n**Objects growing after warm-up**: {}.",
            flagged.join("; ")
        );
    }
    let inconsistent = samples
        .iter()
        .filter(|s| s["limen"]["keyboard"]["grab_consistent"] == false)
        .count();
    let moving = samples
        .iter()
        .filter(|s| s["limen"]["motion"]["moving"] == true)
        .count();
    let last_motion = samples.last().map(|s| s["limen"]["motion"].clone());
    let _ = writeln!(
        r,
        "\nlimen's oracles in the {} samples: `keyboard.grab_consistent` false in {inconsistent}; `motion.moving` in {moving}; motion at the end {}.",
        samples.len(),
        last_motion.unwrap_or(Value::Null)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_and_tau() {
        let up: Vec<(f64, f64)> = (0..50).map(|i| (i as f64, 2.0 * i as f64 + 1.0)).collect();
        assert!((slope(&up) - 2.0).abs() < 1e-9);
        assert!((kendall(&up) - 1.0).abs() < 1e-9);
        let flat: Vec<(f64, f64)> = (0..50)
            .map(|i| (i as f64, if i % 2 == 0 { 1.0 } else { 2.0 }))
            .collect();
        assert!(kendall(&flat).abs() < 0.1);
    }
}
