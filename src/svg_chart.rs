//! Static SVG drawing of ECharts-style option JSON.
//!
//! Supports line, scatter, bar (grouped), boxplot and heatmap series with
//! titled, labelled axes (nice ticks, grid, category labels), a legend and a
//! colour bar. It reproduces the information of the interactive charts, not
//! their tooltips or animations.

use serde_json::Value;

const FONT: &str = "Helvetica, Arial, sans-serif";
const TICK_PX: f64 = 12.5;
const NAME_PX: f64 = 13.5;
const TITLE_PX: f64 = 16.0;
const GRID: &str = "#e3e0d8";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn f(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite())
}

fn text_of<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut c = v;
    for k in path {
        c = c.get(*k)?;
    }
    c.as_str()
}

/// Rounded tick values covering [lo, hi] with about `n` intervals.
pub fn nice_ticks(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite()) || hi <= lo {
        return vec![lo];
    }
    let raw = (hi - lo) / n.max(1) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step = mag
        * if norm < 1.5 {
            1.0
        } else if norm < 3.5 {
            2.0
        } else if norm < 7.5 {
            5.0
        } else {
            10.0
        };
    let mut t = (lo / step).ceil() * step;
    let mut out = Vec::new();
    while t <= hi + step * 1e-9 {
        out.push(if t.abs() < step * 1e-9 { 0.0 } else { t });
        t += step;
    }
    out
}

/// Compact tick label: thousands separators, no trailing zeros, scientific when huge or tiny.
pub fn fmt_tick(v: f64, step: f64) -> String {
    if v == 0.0 {
        let d = if step >= 1.0 {
            0
        } else {
            (-step.log10().floor()).max(0.0) as usize
        };
        return format!("{:.d$}", 0.0);
    }
    let a = v.abs();
    if !(1e-3..1e7).contains(&a) {
        let s = format!("{v:.1e}");
        return s.replace(".0e", "e");
    }
    let decimals = if step >= 1.0 {
        0
    } else {
        (-step.log10().floor()).max(0.0) as usize
    };
    let s = format!("{v:.decimals$}");
    if decimals == 0 && a >= 10000.0 {
        let neg = v < 0.0;
        let digits = format!("{:.0}", a);
        let mut out = String::new();
        for (i, c) in digits.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        let mut out: String = out.chars().rev().collect();
        if neg {
            out.insert(0, '-');
        }
        return out;
    }
    s
}

struct Frame {
    lw: f64,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

struct Legend {
    entries: Vec<(String, String, bool)>, // name, colour, dashed
}

fn colour_of(series: &Value, idx: usize) -> String {
    const FALLBACK: [&str; 6] = [
        "#14110d", "#c8533a", "#7a8c5a", "#3d6a8a", "#a39c8e", "#8c5a7a",
    ];
    text_of(series, &["lineStyle", "color"])
        .or_else(|| text_of(series, &["itemStyle", "color"]))
        .or_else(|| text_of(series, &["itemStyle", "borderColor"]))
        .map(str::to_string)
        .unwrap_or_else(|| FALLBACK[idx % FALLBACK.len()].to_string())
}

fn series_xy(item: &Value) -> Vec<(f64, f64)> {
    item.get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let a = p
                .as_array()
                .or_else(|| p.get("value").and_then(Value::as_array))?;
            Some((f(a.first()?)?, f(a.get(1)?)?))
        })
        .collect()
}

fn axis_range(axis: Option<&Value>, lo: f64, hi: f64) -> (f64, f64) {
    let mut lo = axis.and_then(|a| a.get("min")).and_then(f).unwrap_or(lo);
    let mut hi = axis.and_then(|a| a.get("max")).and_then(f).unwrap_or(hi);
    if !lo.is_finite() || !hi.is_finite() {
        lo = 0.0;
        hi = 1.0;
    }
    if hi <= lo {
        hi = lo + 1.0;
    }
    (lo, hi)
}

fn value_axis(
    out: &mut String,
    fr: &Frame,
    lo: f64,
    hi: f64,
    vertical: bool,
    name: &str,
    ink: &str,
    grid: bool,
) -> (f64, f64) {
    let mut ticks = nice_ticks(lo, hi, 5);
    if ticks.len() > 1 {
        let step = ticks[1] - ticks[0];
        if ticks[ticks.len() - 1] < hi - step * 1e-6 {
            ticks.push(ticks[ticks.len() - 1] + step);
        }
        if ticks[0] > lo + step * 1e-6 {
            ticks.insert(0, ticks[0] - step);
        }
    }
    let (lo, hi) = (
        lo.min(*ticks.first().unwrap_or(&lo)),
        hi.max(*ticks.last().unwrap_or(&hi)),
    );
    let step = if ticks.len() > 1 {
        ticks[1] - ticks[0]
    } else {
        1.0
    };
    for t in &ticks {
        let frac = (t - lo) / (hi - lo);
        let label = fmt_tick(*t, step);
        if vertical {
            let y = fr.bottom - frac * (fr.bottom - fr.top);
            if grid {
                out.push_str(&format!(r#"<line x1="{:.1}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{GRID}" stroke-width="1"/>"#, fr.left, fr.right));
            }
            out.push_str(&format!(r#"<text x="{:.1}" y="{:.1}" text-anchor="end" font-size="{TICK_PX}" fill="{ink}" font-family="{FONT}">{label}</text>"#, fr.left - 5.0, y + 4.0));
        } else {
            let x = fr.left + frac * (fr.right - fr.left);
            if grid {
                out.push_str(&format!(r#"<line x1="{x:.1}" y1="{:.1}" x2="{x:.1}" y2="{:.1}" stroke="{GRID}" stroke-width="1"/>"#, fr.top, fr.bottom));
            }
            out.push_str(&format!(r#"<line x1="{x:.1}" y1="{:.1}" x2="{x:.1}" y2="{:.1}" stroke="{ink}" stroke-width="1"/>"#, fr.bottom, fr.bottom + 4.0));
            out.push_str(&format!(r#"<text x="{x:.1}" y="{:.1}" text-anchor="middle" font-size="{TICK_PX}" fill="{ink}" font-family="{FONT}">{label}</text>"#, fr.bottom + 16.0));
        }
    }
    if !name.is_empty() {
        if vertical {
            let cy = (fr.top + fr.bottom) / 2.0;
            out.push_str(&format!(r#"<text transform="translate({:.1},{cy:.1}) rotate(-90)" text-anchor="middle" font-size="{NAME_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, fr.left - fr.lw - 5.0, esc(name)));
        } else {
            out.push_str(&format!(r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="{NAME_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, (fr.left + fr.right) / 2.0, fr.bottom + 31.0, esc(name)));
        }
    }
    (lo, hi)
}

fn value_axis_x(
    log: bool,
    out: &mut String,
    fr: &Frame,
    lo: f64,
    hi: f64,
    name: &str,
    ink: &str,
    grid: bool,
) -> (f64, f64) {
    if !log {
        return value_axis(out, fr, lo, hi, false, name, ink, grid);
    }
    let (lo, hi) = (lo.floor(), hi.ceil().max(lo.floor() + 1.0));
    let mut k = lo;
    while k <= hi + 1e-9 {
        let x = fr.left + (k - lo) / (hi - lo) * (fr.right - fr.left);
        out.push_str(&format!(r#"<line x1="{x:.1}" y1="{:.1}" x2="{x:.1}" y2="{:.1}" stroke="{GRID}" stroke-width="1"/>"#, fr.top, fr.bottom));
        out.push_str(&format!(r#"<text x="{x:.1}" y="{:.1}" text-anchor="middle" font-size="{TICK_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, fr.bottom + 16.0, fmt_tick(10f64.powf(k), 10f64.powf(k.min(0.0)))));
        k += 1.0;
    }
    if !name.is_empty() {
        out.push_str(&format!(r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="{NAME_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, (fr.left + fr.right) / 2.0, fr.bottom + 31.0, esc(name)));
    }
    (lo, hi)
}

fn category_axis(
    out: &mut String,
    fr: &Frame,
    cats: &[String],
    vertical: bool,
    name: &str,
    ink: &str,
) {
    let n = cats.len().max(1);
    let span = if vertical {
        fr.bottom - fr.top
    } else {
        fr.right - fr.left
    };
    let slot = span / n as f64;
    let max_chars = cats.iter().map(|c| c.chars().count()).max().unwrap_or(1) as f64;
    let every = if vertical {
        ((TICK_PX * 1.4 / slot).ceil() as usize).max(1)
    } else {
        ((max_chars * TICK_PX * 0.6 / slot).ceil() as usize).max(1)
    };
    for (i, c) in cats.iter().enumerate() {
        if i % every != 0 {
            continue;
        }
        if vertical {
            let y = fr.top + (i as f64 + 0.5) * slot;
            out.push_str(&format!(r#"<text x="{:.1}" y="{:.1}" text-anchor="end" font-size="{TICK_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, fr.left - 5.0, y + 4.0, esc(c)));
        } else {
            let x = fr.left + (i as f64 + 0.5) * slot;
            out.push_str(&format!(r#"<text x="{x:.1}" y="{:.1}" text-anchor="middle" font-size="{TICK_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, fr.bottom + 16.0, esc(c)));
        }
    }
    if !name.is_empty() {
        if vertical {
            let cy = (fr.top + fr.bottom) / 2.0;
            out.push_str(&format!(r#"<text transform="translate({:.1},{cy:.1}) rotate(-90)" text-anchor="middle" font-size="{NAME_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, fr.left - fr.lw - 5.0, esc(name)));
        } else {
            out.push_str(&format!(r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="{NAME_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, (fr.left + fr.right) / 2.0, fr.bottom + 31.0, esc(name)));
        }
    }
}

fn axis_name(option: &Value, axis: &str) -> String {
    option
        .get(axis)
        .and_then(|a| a.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn categories(option: &Value, axis: &str) -> Vec<String> {
    option
        .get(axis)
        .and_then(|a| a.get("data"))
        .and_then(Value::as_array)
        .map(|v| {
            v.iter()
                .map(|c| {
                    c.as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| c.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

fn heat_colour(t: f64) -> String {
    // cream -> peach -> terracotta -> brick -> deep brown, lightness falling steadily
    const STOPS: [(f64, f64, f64); 5] = [
        (253.0, 244.0, 224.0),
        (242.0, 196.0, 160.0),
        (224.0, 138.0, 98.0),
        (176.0, 74.0, 50.0),
        (92.0, 30.0, 22.0),
    ];
    let t = t.clamp(0.0, 1.0) * 4.0;
    let i = (t.floor() as usize).min(3);
    let u = t - i as f64;
    let (a, b) = (STOPS[i], STOPS[i + 1]);
    format!(
        "rgb({:.0},{:.0},{:.0})",
        a.0 + (b.0 - a.0) * u,
        a.1 + (b.1 - a.1) * u,
        a.2 + (b.2 - a.2) * u
    )
}

fn draw_legend(out: &mut String, lg: &Legend, width: f64, y: f64, ink: &str) {
    if lg.entries.is_empty() {
        return;
    }
    let widths: Vec<f64> = lg
        .entries
        .iter()
        .map(|(n, _, _)| 30.0 + n.chars().count() as f64 * 6.8 + 16.0)
        .collect();
    let total: f64 = widths.iter().sum();
    let mut x = (width - total) / 2.0;
    for ((name, col, dashed), w) in lg.entries.iter().zip(widths) {
        let dash = if *dashed {
            r#" stroke-dasharray="5 3""#
        } else {
            ""
        };
        out.push_str(&format!(r#"<line x1="{x:.1}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{col}" stroke-width="3"{dash}/>"#, x + 22.0));
        out.push_str(&format!(r#"<text x="{:.1}" y="{:.1}" font-size="{TICK_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, x + 27.0, y + 4.0, esc(name)));
        x += w;
    }
}

pub fn render(option: &Value, width: u32, height: u32) -> Result<String, String> {
    let series = option
        .get("series")
        .and_then(Value::as_array)
        .ok_or("option JSON must contain a series array")?;
    let (w, h) = (width as f64, height as f64);
    let bg = option
        .get("backgroundColor")
        .and_then(Value::as_str)
        .unwrap_or("white");
    let ink = text_of(option, &["textStyle", "color"]).unwrap_or("#14110d");
    let title = option
        .get("title")
        .and_then(|t| {
            t.as_array()
                .and_then(|a| a.first())
                .unwrap_or(t)
                .get("text")
        })
        .and_then(Value::as_str)
        .unwrap_or("");
    let kind = series
        .first()
        .and_then(|s| s.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("line");

    // legend entries
    let mut lg = Legend {
        entries: Vec::new(),
    };
    let named: Vec<(usize, &Value)> = series
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            s.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| !n.is_empty())
        })
        .collect();
    if kind != "heatmap" && named.len() > 1 {
        for (i, s) in &named {
            if s.get("type").and_then(Value::as_str) == Some("scatter")
                && s.get("symbolSize").is_none()
                && kind == "boxplot"
            {
                continue;
            }
            let dashed = text_of(s, &["lineStyle", "type"]) == Some("dashed");
            lg.entries.push((
                s["name"].as_str().unwrap().to_string(),
                colour_of(s, *i),
                dashed,
            ));
        }
    }

    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" role="img">"#
    );
    out.push_str(&format!(
        r#"<rect width="100%" height="100%" fill="{bg}"/>"#
    ));
    let mut top = 2.0;
    if !title.is_empty() {
        out.push_str(&format!(r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="{TITLE_PX}" font-weight="600" fill="{ink}" font-family="{FONT}">{}</text>"#, w / 2.0, top + TITLE_PX - 3.0, esc(title)));
        top += TITLE_PX + 10.0;
    }
    if !lg.entries.is_empty() {
        draw_legend(&mut out, &lg, w, top + 8.0, ink);
        top += 20.0;
    }
    let has_xname = !axis_name(option, "xAxis").is_empty();
    let right_margin = if kind == "heatmap" { 62.0 } else { 16.0 };
    let y_chars = if kind == "heatmap" {
        categories(option, "yAxis")
            .iter()
            .map(|c| c.chars().count())
            .max()
            .unwrap_or(3) as f64
    } else {
        4.5
    };
    let lw = y_chars * 8.2 + 6.0;
    let left = lw
        + if axis_name(option, "yAxis").is_empty() {
            4.0
        } else {
            18.0
        };
    let bottom_pad = if has_xname { 40.0 } else { 22.0 };
    let fr = Frame {
        lw,
        left,
        right: w - right_margin,
        top: top + 8.0,
        bottom: h - bottom_pad,
    };
    if fr.bottom - fr.top < 20.0 || fr.right - fr.left < 20.0 {
        return Err("chart is too small to draw".to_string());
    }

    match kind {
        "bar" | "boxplot" => {
            let cats = categories(option, "xAxis");
            let n = cats.len().max(1);
            let slot = (fr.right - fr.left) / n as f64;
            let (lo, hi) = if kind == "bar" {
                let hi = series
                    .iter()
                    .filter_map(|s| s.get("data").and_then(Value::as_array))
                    .flatten()
                    .filter_map(|p| p.get("value").unwrap_or(p).as_f64())
                    .fold(0.0_f64, f64::max);
                axis_range(option.get("yAxis"), 0.0, hi.max(1e-12))
            } else {
                let vals = series
                    .iter()
                    .filter_map(|s| s.get("data").and_then(Value::as_array))
                    .flatten()
                    .filter_map(Value::as_array)
                    .flatten()
                    .filter_map(f);
                let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
                for v in vals {
                    a = a.min(v);
                    b = b.max(v);
                }
                let pad = (b - a).abs() * 0.05;
                axis_range(
                    option.get("yAxis"),
                    if a >= 0.0 {
                        (a - pad).max(0.0)
                    } else {
                        a - pad
                    },
                    b + pad,
                )
            };
            let (lo, hi) = value_axis(
                &mut out,
                &fr,
                lo,
                hi,
                true,
                &axis_name(option, "yAxis"),
                ink,
                true,
            );
            out.push_str(&format!(r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{ink}" stroke-width="1.2"/>"#, fr.left, fr.bottom, fr.right, fr.bottom));
            category_axis(
                &mut out,
                &fr,
                &cats,
                false,
                &axis_name(option, "xAxis"),
                ink,
            );
            let ys = |v: f64| fr.bottom - (v - lo) / (hi - lo) * (fr.bottom - fr.top);
            let bars: Vec<(usize, &Value)> = series
                .iter()
                .enumerate()
                .filter(|(_, s)| s.get("type").and_then(Value::as_str) == Some(kind))
                .collect();
            let m = bars.len().max(1) as f64;
            let group = slot * 0.7;
            let bw = (group / m).min(56.0);
            for (si, (idx, s)) in bars.iter().enumerate() {
                let col = colour_of(s, *idx);
                let data = s
                    .get("data")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                for (ci, p) in data.iter().enumerate() {
                    let x0 = fr.left + ci as f64 * slot + (slot - bw * m) / 2.0 + si as f64 * bw;
                    if kind == "bar" {
                        if let Some(v) = p.get("value").unwrap_or(p).as_f64() {
                            let y = ys(v.max(lo));
                            let pc = text_of(p, &["itemStyle", "color"]).unwrap_or(&col);
                            out.push_str(&format!(r#"<rect x="{x0:.1}" y="{y:.1}" width="{:.1}" height="{:.1}" fill="{pc}"/>"#, bw * 0.92, (ys(lo.max(0.0)) - y).max(0.0)));
                        }
                    } else if let Some(a) = p.as_array().filter(|a| a.len() >= 5) {
                        let v: Vec<f64> = a.iter().filter_map(f).collect();
                        if v.len() < 5 {
                            continue;
                        }
                        let cx = x0 + bw * 0.46;
                        let bwi = bw * 0.62;
                        out.push_str(&format!(r#"<line x1="{cx:.1}" y1="{:.1}" x2="{cx:.1}" y2="{:.1}" stroke="{col}" stroke-width="1.6"/>"#, ys(v[0]), ys(v[1])));
                        out.push_str(&format!(r#"<line x1="{cx:.1}" y1="{:.1}" x2="{cx:.1}" y2="{:.1}" stroke="{col}" stroke-width="1.6"/>"#, ys(v[3]), ys(v[4])));
                        for e in [v[0], v[4]] {
                            out.push_str(&format!(r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{col}" stroke-width="1.6"/>"#, cx - bwi / 4.0, ys(e), cx + bwi / 4.0, ys(e)));
                        }
                        out.push_str(&format!(r#"<rect x="{:.1}" y="{:.1}" width="{bwi:.1}" height="{:.1}" fill="{col}" fill-opacity="0.18" stroke="{col}" stroke-width="1.8"/>"#, cx - bwi / 2.0, ys(v[3]), (ys(v[1]) - ys(v[3])).max(1.0)));
                        out.push_str(&format!(r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{col}" stroke-width="2.6"/>"#, cx - bwi / 2.0, ys(v[2]), cx + bwi / 2.0, ys(v[2])));
                    }
                }
            }
            // box-plot outliers drawn as scatter series on the same category axis
            for (idx, s) in series
                .iter()
                .enumerate()
                .filter(|(_, s)| s.get("type").and_then(Value::as_str) == Some("scatter"))
            {
                let col = colour_of(s, idx);
                for (x, y) in series_xy(s) {
                    let cx = fr.left + (x + 0.5) * slot;
                    out.push_str(&format!(r#"<circle cx="{cx:.1}" cy="{:.1}" r="2.6" fill="none" stroke="{col}" stroke-width="1.2"/>"#, ys(y)));
                }
            }
        }
        "heatmap" => {
            let xc = categories(option, "xAxis");
            let yc = categories(option, "yAxis");
            let data: Vec<&Vec<Value>> = series
                .first()
                .and_then(|s| s.get("data"))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_array)
                .collect();
            let vm = option.get("visualMap");
            let vmax = vm
                .and_then(|v| v.get("max"))
                .and_then(f)
                .unwrap_or_else(|| {
                    data.iter()
                        .filter_map(|p| p.get(2).and_then(f))
                        .fold(0.0, f64::max)
                })
                .max(1e-12);
            let vmin = vm.and_then(|v| v.get("min")).and_then(f).unwrap_or(0.0);
            let (nx, ny) = (xc.len().max(1), yc.len().max(1));
            let (cw, ch) = (
                (fr.right - fr.left) / nx as f64,
                (fr.bottom - fr.top) / ny as f64,
            );
            for p in &data {
                if p.len() < 3 {
                    continue;
                }
                let (xi, yi) = (
                    p[0].as_u64().unwrap_or(0) as f64,
                    p[1].as_u64().unwrap_or(0) as f64,
                );
                let t = (f(&p[2]).unwrap_or(0.0) - vmin) / (vmax - vmin).max(1e-12);
                out.push_str(&format!(
                    r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{}"/>"#,
                    fr.left + xi * cw,
                    fr.top + yi * ch,
                    cw + 0.4,
                    ch + 0.4,
                    heat_colour(t)
                ));
            }
            category_axis(&mut out, &fr, &xc, false, &axis_name(option, "xAxis"), ink);
            category_axis(&mut out, &fr, &yc, true, &axis_name(option, "yAxis"), ink);
            // colour bar
            let bx = fr.right + 16.0;
            let steps = 40;
            for i in 0..steps {
                let t0 = i as f64 / steps as f64;
                out.push_str(&format!(
                    r#"<rect x="{bx:.1}" y="{:.1}" width="12" height="{:.2}" fill="{}"/>"#,
                    fr.bottom - (t0 + 1.0 / steps as f64) * (fr.bottom - fr.top),
                    (fr.bottom - fr.top) / steps as f64 + 0.4,
                    heat_colour(t0 + 0.5 / steps as f64)
                ));
            }
            let ticks = nice_ticks(vmin, vmax, 4);
            let step = if ticks.len() > 1 {
                ticks[1] - ticks[0]
            } else {
                1.0
            };
            for t in ticks {
                let y = fr.bottom - (t - vmin) / (vmax - vmin) * (fr.bottom - fr.top);
                out.push_str(&format!(r#"<text x="{:.1}" y="{:.1}" font-size="{TICK_PX}" fill="{ink}" font-family="{FONT}">{}</text>"#, bx + 17.0, y + 4.0, fmt_tick(t, step)));
            }
        }
        _ => {
            let xlog =
                text_of(option.get("xAxis").unwrap_or(&Value::Null), &["type"]) == Some("log");
            let xt = |x: f64| if xlog { x.log10() } else { x };
            let pts: Vec<(f64, f64)> = series
                .iter()
                .flat_map(series_xy)
                .filter(|p| !xlog || p.0 > 0.0)
                .map(|(x, y)| (xt(x), y))
                .collect();
            let (mut x0, mut x1, mut y0, mut y1) = (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            );
            for &(x, y) in &pts {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
            let pad_x = if option.get("xAxis").and_then(|a| a.get("min")).is_none() && !xlog {
                (x1 - x0) * 0.03
            } else {
                0.0
            };
            let (xlo, xhi) = axis_range(option.get("xAxis"), x0 - pad_x, x1 + pad_x);
            let (ylo, yhi) = axis_range(
                option.get("yAxis"),
                y0.min(if y0 > 0.0 && y0 < 0.3 * y1 { 0.0 } else { y0 }),
                y1,
            );
            let (ylo, yhi) = value_axis(
                &mut out,
                &fr,
                ylo,
                yhi,
                true,
                &axis_name(option, "yAxis"),
                ink,
                true,
            );
            let (xlo, xhi) = value_axis_x(
                xlog,
                &mut out,
                &fr,
                xlo,
                xhi,
                &axis_name(option, "xAxis"),
                ink,
                true,
            );
            out.push_str(&format!(r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{ink}" stroke-width="1.2"/>"#, fr.left, fr.bottom, fr.right, fr.bottom));
            let sx = |x: f64| fr.left + (x - xlo) / (xhi - xlo) * (fr.right - fr.left);
            let sy = |y: f64| fr.bottom - (y - ylo) / (yhi - ylo) * (fr.bottom - fr.top);
            for (idx, s) in series.iter().enumerate() {
                let col = colour_of(s, idx);
                let pts: Vec<(f64, f64)> = series_xy(s)
                    .into_iter()
                    .filter(|p| !xlog || p.0 > 0.0)
                    .map(|(x, y)| (xt(x), y))
                    .map(|(x, y)| (sx(x), sy(y)))
                    .collect();
                if pts.is_empty() {
                    continue;
                }
                match s.get("type").and_then(Value::as_str).unwrap_or("line") {
                    "scatter" => {
                        let r = s
                            .get("symbolSize")
                            .and_then(f)
                            .map(|v| v / 2.0)
                            .unwrap_or(3.6)
                            .clamp(1.5, 8.0);
                        for (x, y) in pts {
                            out.push_str(&format!(r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r:.1}" fill="{col}" fill-opacity="0.55"/>"#));
                        }
                    }
                    _ => {
                        let dash = if text_of(s, &["lineStyle", "type"]) == Some("dashed") {
                            r#" stroke-dasharray="6 4""#
                        } else {
                            ""
                        };
                        let poly = pts
                            .iter()
                            .map(|(x, y)| format!("{x:.1},{y:.1}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        out.push_str(&format!(r#"<polyline points="{poly}" fill="none" stroke="{col}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"{dash}/>"#));
                    }
                }
            }
        }
    }
    out.push_str("</svg>");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ticks_are_rounded_and_cover_range() {
        assert_eq!(nice_ticks(0.0, 1.0, 5).len(), 6);
        let t = nice_ticks(0.0, 12000.0, 6);
        assert_eq!(t.first(), Some(&0.0));
        assert!(*t.last().unwrap() >= 12000.0 - 1e-6);
    }

    #[test]
    fn tick_labels_group_thousands() {
        assert_eq!(fmt_tick(12000.0, 2000.0), "12,000");
        assert_eq!(fmt_tick(0.25, 0.05), "0.25");
        assert_eq!(fmt_tick(3.0, 1.0), "3");
    }

    #[test]
    fn line_chart_has_tick_labels_axis_names_and_legend() {
        let svg = render(
            &json!({"xAxis": {"type": "value", "name": "km"}, "yAxis": {"type": "value", "name": "F(X)", "min": 0, "max": 1},
                    "legend": {"data": ["a", "b"]},
                    "series": [{"name": "a", "type": "line", "data": [[0, 0], [10, 1]], "lineStyle": {"color": "#111"}},
                               {"name": "b", "type": "line", "data": [[0, 0], [5, 1]], "lineStyle": {"color": "#c33", "type": "dashed"}}]}),
            520,
            340,
        )
        .unwrap();
        assert!(svg.contains(">km<") && svg.contains(">F(X)<"));
        assert!(svg.contains(">0.4<") && svg.contains(">a<") && svg.contains("stroke-dasharray"));
    }

    #[test]
    fn bar_and_box_charts_label_categories() {
        let bar = render(&json!({"xAxis": {"type": "category", "data": ["home", "work"]}, "yAxis": {"type": "value"}, "series": [{"type": "bar", "data": [3, 5]}]}), 400, 300).unwrap();
        assert!(bar.contains(">home<") && bar.contains(">work<"));
        let boxp = render(&json!({"xAxis": {"type": "category", "data": ["A"]}, "yAxis": {"type": "value"}, "series": [{"type": "boxplot", "data": [[1, 2, 3, 4, 5]]}]}), 400, 300).unwrap();
        assert!(boxp.contains(">A<") && boxp.contains("<rect"));
    }

    #[test]
    fn log_x_axis_labels_decades() {
        let svg = render(&json!({"xAxis": {"type": "log"}, "yAxis": {"type": "value"}, "series": [{"type": "line", "data": [[0.1, 0], [100, 1]]}]}), 300, 200).unwrap();
        assert!(svg.contains(">0.1<") && svg.contains(">10<") && svg.contains(">100<"));
    }

    #[test]
    fn heatmap_has_colour_bar_and_labels() {
        let svg = render(&json!({"xAxis": {"type": "category", "data": ["a", "b"]}, "yAxis": {"type": "category", "data": ["c", "d"]}, "visualMap": {"min": 0, "max": 4}, "series": [{"type": "heatmap", "data": [[0, 0, 1], [1, 1, 4]]}]}), 400, 300).unwrap();
        assert!(svg.contains(">a<") && svg.contains(">d<") && svg.contains(">4<"));
    }
}
