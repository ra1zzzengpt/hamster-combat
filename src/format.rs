/// Number formatting helpers for the UI.
const SUFFIXES: [&str; 8] = ["", "K", "M", "B", "T", "Qa", "Qi", "Sx"];

/// 1234 -> "1.23K", 12_500_000 -> "12.5M" etc.
pub fn fmt_amount(v: f64) -> String {
    let neg = v < 0.0;
    let v = v.abs();
    if !v.is_finite() {
        return "0".to_string();
    }
    let mut idx = 0usize;
    let mut val = v;
    while val >= 1000.0 && idx < SUFFIXES.len() - 1 {
        val /= 1000.0;
        idx += 1;
    }
    let s = if idx == 0 {
        format!("{:.0}", val)
    } else if val >= 100.0 {
        format!("{:.0}", val)
    } else if val >= 10.0 {
        format!("{:.1}", val)
    } else {
        format!("{:.2}", val)
    };
    format!("{}{}{}", if neg { "-" } else { "" }, s, SUFFIXES[idx])
}

/// Price formatting that keeps more precision for small numbers.
pub fn fmt_price(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    if v >= 1000.0 {
        fmt_amount(v)
    } else if v >= 100.0 {
        format!("{:.1}", v)
    } else if v >= 1.0 {
        format!("{:.2}", v)
    } else {
        format!("{:.4}", v)
    }
}

/// Compact signed percentage, e.g. "+3.21%"
pub fn fmt_pct(v: f64) -> String {
    let sign = if v >= 0.0 { "+" } else { "-" };
    format!("{sign}{:.2}%", v.abs())
}
