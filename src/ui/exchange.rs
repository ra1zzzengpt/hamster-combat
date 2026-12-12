//! Crypto exchange: buy and sell coins that rise and fall over time.
//!
//! A large price chart follows the selected coin and every coin card has its
//! own sparkline. The market ticks once per second and the charts redraw with
//! it.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::cairo::{Context, LinearGradient};
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DrawingArea, Entry, FlowBox, Label, Orientation, PolicyType,
    ScrolledWindow, SelectionMode, ToggleButton,
};

use super::{App, card};
use crate::format::{fmt_amount, fmt_pct, fmt_price};
use crate::market::{CRYPTOS, CryptoDef};
use crate::state::Holding;

const TAU: f64 = std::f64::consts::TAU;
const GREEN: (f64, f64, f64) = (0.29, 0.87, 0.50);
const RED: (f64, f64, f64) = (0.97, 0.44, 0.44);

pub fn build(app: &Rc<App>) -> GtkBox {
    let root = GtkBox::new(Orientation::Vertical, 0);

    let head = Label::new(Some("📈 Exchange"));
    head.add_css_class("title");
    head.set_halign(Align::Start);

    let sub = Label::new(Some(
        "Buy crypto with HMSTR. Prices update every second — sell high to profit.",
    ));
    sub.add_css_class("subtitle");
    sub.set_halign(Align::Start);
    sub.set_wrap(true);

    let header = GtkBox::new(Orientation::Vertical, 2);
    header.set_margin_top(14);
    header.set_margin_start(18);
    header.set_margin_end(18);
    header.append(&head);
    header.append(&sub);

    // --- portfolio summary --------------------------------------------------
    let summary = card();
    let portfolio_value = Label::new(None);
    portfolio_value.set_wrap(true);
    portfolio_value.set_markup("<b>Portfolio value:</b> 0 HMSTR");
    let portfolio_pl = Label::new(None);
    portfolio_pl.add_css_class("subtitle");
    portfolio_pl.set_wrap(true);
    summary.append(&portfolio_value);
    summary.append(&portfolio_pl);

    // --- featured coin chart ------------------------------------------------
    let selected: Rc<RefCell<String>> = Rc::new(RefCell::new("btc".to_string()));

    let chart_card = card();
    chart_card.add_css_class("exchange-chart");

    let chart_sym = Label::new(None);
    chart_sym.add_css_class("card-title");
    let chart_name = Label::new(None);
    chart_name.add_css_class("subtitle");
    let chart_spacer = Label::new(None);
    chart_spacer.set_hexpand(true);
    let chart_price = Label::new(None);
    chart_price.add_css_class("money");
    chart_price.add_css_class("big-num");
    let chart_delta = Label::new(None);
    chart_delta.add_css_class("delta");

    let chart_top = GtkBox::new(Orientation::Horizontal, 10);
    chart_top.append(&chart_sym);
    chart_top.append(&chart_name);
    chart_top.append(&chart_spacer);
    chart_top.append(&chart_price);
    chart_top.append(&chart_delta);

    let chart = DrawingArea::new();
    chart.set_hexpand(true);
    chart.set_size_request(-1, 220);
    chart.set_margin_top(4);

    let draw_app = Rc::clone(app);
    let draw_sel = Rc::clone(&selected);
    chart.set_draw_func(move |_, cr, w, h| {
        let id = draw_sel.borrow().clone();
        let market = draw_app.market.borrow();
        let data: Vec<f64> = market
            .history(&id)
            .map(|h| h.iter().copied().collect())
            .unwrap_or_default();
        let def = CRYPTOS
            .iter()
            .find(|c| c.id == id)
            .copied()
            .unwrap_or(CRYPTOS[0]);
        draw_price_chart(cr, w as f64, h as f64, &data, &def);
    });

    let chart_high_low = Label::new(None);
    chart_high_low.add_css_class("subtitle");
    chart_high_low.set_hexpand(true);
    chart_high_low.set_xalign(0.0);
    let chart_window = Label::new(Some("last 3 min · 1s ticks"));
    chart_window.add_css_class("subtitle");
    chart_window.set_xalign(1.0);

    let chart_footer = GtkBox::new(Orientation::Horizontal, 10);
    chart_footer.append(&chart_high_low);
    chart_footer.append(&chart_window);

    // The update closure is shared by the global ticker and the coin buttons.
    let update_header: Rc<dyn Fn()> = {
        let app = Rc::clone(app);
        let sel = Rc::clone(&selected);
        let sym = chart_sym.clone();
        let name = chart_name.clone();
        let price = chart_price.clone();
        let delta = chart_delta.clone();
        let high_low = chart_high_low.clone();
        let chart = chart.clone();
        Rc::new(move || {
            let id = sel.borrow().clone();
            let def = CRYPTOS
                .iter()
                .find(|c| c.id == id)
                .copied()
                .unwrap_or(CRYPTOS[0]);
            let (p, change, hi, lo) = {
                let market = app.market.borrow();
                let (mut hi, mut lo) = (f64::MIN, f64::MAX);
                if let Some(h) = market.history(&id) {
                    for v in h {
                        hi = hi.max(*v);
                        lo = lo.min(*v);
                    }
                }
                (market.price(&id), market.history_change_pct(&id), hi, lo)
            };

            sym.set_markup(&format!(
                "<span foreground='{}'>{}</span>",
                hex(def.color),
                def.symbol
            ));
            name.set_label(def.name);
            price.set_markup(&format!("{} HMSTR", fmt_price(p)));
            let color = trend_color(change);
            delta.set_markup(&format!(
                "<span foreground='{}'>{}</span>",
                color,
                fmt_pct(change)
            ));
            if hi > lo {
                high_low.set_markup(&format!(
                    "High {}   •   Low {}",
                    fmt_price(hi),
                    fmt_price(lo)
                ));
            } else {
                high_low.set_label("");
            }
            chart.queue_draw();
        })
    };
    update_header();

    // Coin selector chips.
    let coins = FlowBox::new();
    coins.set_selection_mode(SelectionMode::None);
    coins.set_max_children_per_line(5);
    coins.set_min_children_per_line(1);
    coins.set_column_spacing(6);
    coins.set_row_spacing(6);
    coins.set_halign(Align::Start);

    let mut leader: Option<ToggleButton> = None;
    for def in CRYPTOS {
        let b = ToggleButton::new();
        b.set_label(def.symbol);
        b.add_css_class("coin-chip");
        if let Some(l) = &leader {
            b.set_group(Some(l));
        } else {
            leader = Some(b.clone());
        }
        if def.id == "btc" {
            b.set_active(true);
        }
        let sel = Rc::clone(&selected);
        let upd = Rc::clone(&update_header);
        let id = def.id.to_string();
        b.connect_toggled(move |b| {
            if b.is_active() {
                *sel.borrow_mut() = id.clone();
                upd();
            }
        });
        coins.insert(&b, -1);
    }

    chart_card.append(&coins);
    chart_card.append(&chart_top);
    chart_card.append(&chart);
    chart_card.append(&chart_footer);

    let status = Label::new(None);
    status.add_css_class("subtitle");
    status.set_halign(Align::Start);

    // --- market list --------------------------------------------------------
    let list = GtkBox::new(Orientation::Vertical, 10);
    for def in CRYPTOS {
        list.append(&crypto_card(app, def, &status));
    }

    // Everything below the heading scrolls together, so the chart and the
    // market cards both get room.
    let body = GtkBox::new(Orientation::Vertical, 10);
    body.set_margin_bottom(14);
    body.set_margin_start(18);
    body.set_margin_end(18);
    body.append(&summary);
    body.append(&chart_card);
    body.append(&status);
    body.append(&list);

    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&body));
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);

    root.append(&header);
    root.append(&scroll);

    // --- portfolio summary refresher ---------------------------------------
    let refresh_app = Rc::clone(app);
    app.refresh.borrow_mut().push(Rc::new(move || {
        let (total_value, total_invested) = {
            let st = refresh_app.state.borrow();
            let market = refresh_app.market.borrow();
            let mut value = 0.0;
            let mut invested = 0.0;
            for c in CRYPTOS {
                if let Some(h) = st.portfolio.get(c.id) {
                    if h.amount > 1e-12 {
                        value += h.amount * market.price(c.id);
                        invested += h.amount * h.avg_price;
                    }
                }
            }
            (value, invested)
        };
        let pl = total_value - total_invested;
        portfolio_value.set_markup(&format!(
            "<b>Portfolio value:</b> {} HMSTR",
            fmt_amount(total_value)
        ));
        let color = trend_color(pl);
        let pct = if total_invested > 0.0 {
            pl / total_invested * 100.0
        } else {
            0.0
        };
        portfolio_pl.set_markup(&format!(
            "Invested: {} HMSTR   •   P/L: <span foreground='{}'>{}{} HMSTR ({})</span>",
            fmt_amount(total_invested),
            color,
            if pl >= 0.0 { "+" } else { "" },
            fmt_amount(pl),
            fmt_pct(pct)
        ));
    }));

    // Header refresher (runs every tick; the market itself moves every second).
    let tick_header = Rc::clone(&update_header);
    app.refresh
        .borrow_mut()
        .push(Rc::new(move || tick_header()));

    root
}

fn crypto_card(app: &Rc<App>, def: &'static CryptoDef, status: &Label) -> GtkBox {
    let c = card();

    let header = GtkBox::new(Orientation::Horizontal, 10);
    let sym = Label::new(None);
    sym.set_markup(&format!(
        "<span foreground='{}' weight='bold' size='large'>{}</span>",
        hex(def.color),
        def.symbol
    ));
    let name = Label::new(Some(def.name));
    name.add_css_class("subtitle");
    let spacer = Label::new(None);
    spacer.set_hexpand(true);

    let price = Label::new(None);
    price.add_css_class("money");
    let delta = Label::new(None);
    delta.add_css_class("delta");

    header.append(&sym);
    header.append(&name);
    header.append(&spacer);
    header.append(&price);
    header.append(&delta);

    // Sparkline of the whole visible history.
    let spark = DrawingArea::new();
    spark.set_hexpand(true);
    spark.set_size_request(-1, 46);
    spark.set_margin_top(2);
    let spark_app = Rc::clone(app);
    let spark_id = def.id.to_string();
    spark.set_draw_func(move |_, cr, w, h| {
        let market = spark_app.market.borrow();
        let data: Vec<f64> = market
            .history(&spark_id)
            .map(|h| h.iter().copied().collect())
            .unwrap_or_default();
        draw_sparkline(cr, w as f64, h as f64, &data);
    });

    let holding = Label::new(None);
    holding.add_css_class("subtitle");
    holding.set_xalign(0.0);
    holding.set_wrap(true);

    let controls = GtkBox::new(Orientation::Horizontal, 8);
    let qty = Entry::new();
    qty.set_text("1");
    qty.set_width_chars(8);
    qty.set_max_width_chars(12);
    qty.set_placeholder_text(Some("amount"));

    let buy = Button::with_label("Buy");
    buy.add_css_class("btn-green");
    let sell = Button::with_label("Sell");
    sell.add_css_class("btn-red");
    let sell_all = Button::with_label("Sell all");
    sell_all.add_css_class("btn-slot");

    controls.append(&qty);
    controls.append(&buy);
    controls.append(&sell);
    controls.append(&sell_all);

    c.append(&header);
    c.append(&spark);
    c.append(&holding);
    c.append(&controls);

    // --- buy ---------------------------------------------------------------
    let buy_app = Rc::clone(app);
    let buy_id = def.id.to_string();
    let buy_name = def.name;
    let buy_entry = qty.clone();
    let buy_status = status.clone();
    buy.connect_clicked(move |_| {
        let amount: f64 = buy_entry.text().parse().unwrap_or(0.0);
        if amount <= 0.0 {
            flash(&buy_status, "#f87171", "Enter a valid amount.");
            return;
        }
        let price = buy_app.market.borrow().price(&buy_id);
        let cost = price * amount;
        {
            let mut st = buy_app.state.borrow_mut();
            if !st.try_pay(cost) {
                drop(st);
                flash(
                    &buy_status,
                    "#f87171",
                    "Not enough HMSTR for this purchase.",
                );
                return;
            }
            let h = st
                .portfolio
                .entry(buy_id.clone())
                .or_insert(Holding::default());
            let new_amount = h.amount + amount;
            h.avg_price = if new_amount > 0.0 {
                (h.amount * h.avg_price + amount * price) / new_amount
            } else {
                price
            };
            h.amount = new_amount;
        }
        flash(
            &buy_status,
            "#4ade80",
            &format!(
                "Bought {} {} for {} HMSTR.",
                trim_zeros(format!("{amount:.6}")),
                buy_name,
                fmt_amount(cost)
            ),
        );
        buy_app.run_refresh();
    });

    // --- sell --------------------------------------------------------------
    let sell_app = Rc::clone(app);
    let sell_id = def.id.to_string();
    let sell_name = def.name;
    let sell_entry = qty.clone();
    let sell_status = status.clone();
    sell.connect_clicked(move |_| {
        let want: f64 = sell_entry.text().parse().unwrap_or(0.0);
        if want <= 0.0 {
            flash(&sell_status, "#f87171", "Enter a valid amount.");
            return;
        }
        let price = sell_app.market.borrow().price(&sell_id);
        let sold = {
            let mut st = sell_app.state.borrow_mut();
            let had = st.portfolio.get(&sell_id).map(|h| h.amount).unwrap_or(0.0);
            let sold = want.min(had);
            if sold <= 1e-12 {
                drop(st);
                flash(&sell_status, "#f87171", "You don't own any of this coin.");
                return;
            }
            st.add_coins(sold * price);
            if let Some(h) = st.portfolio.get_mut(&sell_id) {
                h.amount -= sold;
                if h.amount <= 1e-12 {
                    st.portfolio.remove(&sell_id);
                }
            }
            sold
        };
        flash(
            &sell_status,
            "#4ade80",
            &format!(
                "Sold {} {} for {} HMSTR.",
                trim_zeros(format!("{sold:.6}")),
                sell_name,
                fmt_amount(sold * price)
            ),
        );
        sell_app.run_refresh();
    });

    // --- sell all ----------------------------------------------------------
    let all_app = Rc::clone(app);
    let all_id = def.id.to_string();
    let all_name = def.name;
    let all_status = status.clone();
    sell_all.connect_clicked(move |_| {
        let price = all_app.market.borrow().price(&all_id);
        let sold = {
            let mut st = all_app.state.borrow_mut();
            let sold = st.portfolio.get(&all_id).map(|h| h.amount).unwrap_or(0.0);
            if sold <= 1e-12 {
                drop(st);
                flash(&all_status, "#f87171", "You don't own any of this coin.");
                return;
            }
            st.add_coins(sold * price);
            st.portfolio.remove(&all_id);
            sold
        };
        flash(
            &all_status,
            "#4ade80",
            &format!(
                "Sold all {} {} for {} HMSTR.",
                trim_zeros(format!("{sold:.6}")),
                all_name,
                fmt_amount(sold * price)
            ),
        );
        all_app.run_refresh();
    });

    // --- refresh -----------------------------------------------------------
    let refresh_app = Rc::clone(app);
    let id = def.id.to_string();
    let price_label = price.clone();
    let delta_label = delta.clone();
    let holding_label = holding.clone();
    let spark_refresh = spark.clone();
    app.refresh.borrow_mut().push(Rc::new(move || {
        let (p, change) = {
            let market = refresh_app.market.borrow();
            (market.price(&id), market.history_change_pct(&id))
        };
        price_label.set_markup(&format!("<b>{}</b> HMSTR", fmt_price(p)));
        delta_label.set_markup(&format!(
            "<span foreground='{}'>{}</span>",
            trend_color(change),
            fmt_pct(change)
        ));

        let hold = {
            let st = refresh_app.state.borrow();
            st.portfolio.get(&id).cloned()
        };
        match hold {
            Some(h) if h.amount > 1e-12 => {
                let value = h.amount * p;
                let pl = (p - h.avg_price) * h.amount;
                holding_label.set_markup(&format!(
                    "You hold {} {} (≈ {} HMSTR)   •   P/L: <span foreground='{}'>{}{} HMSTR</span>",
                    trim_zeros(format!("{:.6}", h.amount)),
                    def.symbol,
                    fmt_amount(value),
                    trend_color(pl),
                    if pl >= 0.0 { "+" } else { "" },
                    fmt_amount(pl)
                ));
            }
            _ => {
                holding_label.set_label("You don't own any of this coin.");
            }
        }
        spark_refresh.queue_draw();
    }));

    c
}

// ---------------------------------------------------------------------------
// Chart rendering
// ---------------------------------------------------------------------------

fn trend_color(change: f64) -> &'static str {
    if change >= 0.0 { "#4ade80" } else { "#f87171" }
}

fn hex((r, g, b): (f64, f64, f64)) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8
    )
}

fn draw_price_chart(cr: &Context, w: f64, h: f64, data: &[f64], _def: &CryptoDef) {
    if w <= 20.0 || h <= 20.0 {
        return;
    }

    // Panel.
    rounded_rect(cr, 0.5, 0.5, w - 1.0, h - 1.0, 10.0);
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.22);
    cr.fill();

    if data.len() < 2 {
        cr.select_font_face(
            "Sans",
            gtk4::cairo::FontSlant::Normal,
            gtk4::cairo::FontWeight::Normal,
        );
        cr.set_font_size(12.0);
        cr.set_source_rgba(0.72, 0.69, 0.81, 0.85);
        let msg = "Collecting price data…";
        let ext = cr.text_extents(msg).unwrap();
        cr.move_to((w - ext.width()) / 2.0, h / 2.0);
        cr.show_text(msg);
        cr.new_path();
        return;
    }

    let pad_l = 10.0;
    let pad_r = 70.0;
    let pad_t = 14.0;
    let pad_b = 20.0;
    let pw = (w - pad_l - pad_r).max(10.0);
    let ph = (h - pad_t - pad_b).max(10.0);

    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for &v in data {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if !lo.is_finite() || !hi.is_finite() {
        return;
    }
    let span = (hi - lo).max(hi.abs() * 0.002).max(1e-9);
    lo -= span * 0.10;
    hi += span * 0.10;
    let range = (hi - lo).max(1e-12);

    let n = data.len();
    let x_at = |i: usize| pad_l + pw * i as f64 / (n - 1) as f64;
    let y_at = |v: f64| pad_t + ph * (1.0 - (v - lo) / range);

    let first = data[0];
    let last = *data.last().unwrap();
    let (lr, lg, lb) = if last >= first { GREEN } else { RED };

    cr.select_font_face(
        "Sans",
        gtk4::cairo::FontSlant::Normal,
        gtk4::cairo::FontWeight::Normal,
    );
    cr.set_font_size(9.5);

    // Horizontal grid + price labels on the right.
    for k in 0..=4 {
        let frac = k as f64 / 4.0;
        let y = pad_t + ph * frac;
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.055);
        cr.set_line_width(1.0);
        cr.move_to(pad_l, y);
        cr.line_to(pad_l + pw, y);
        cr.stroke();
        cr.new_path();

        let label = fmt_price(hi - range * frac);
        let ext = cr.text_extents(&label).unwrap();
        cr.set_source_rgba(0.66, 0.63, 0.76, 0.85);
        cr.move_to(pad_l + pw + 9.0, y + ext.height() / 2.0);
        cr.show_text(&label);
        cr.new_path();
    }

    // Vertical grid.
    for k in 0..=3 {
        let x = pad_l + pw * k as f64 / 3.0;
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.035);
        cr.set_line_width(1.0);
        cr.move_to(x, pad_t);
        cr.line_to(x, pad_t + ph);
        cr.stroke();
        cr.new_path();
    }

    // Filled area under the curve.
    let grad = LinearGradient::new(0.0, pad_t, 0.0, pad_t + ph);
    grad.add_color_stop_rgba(0.0, lr, lg, lb, 0.32);
    grad.add_color_stop_rgba(1.0, lr, lg, lb, 0.0);
    cr.set_source(&grad);
    cr.move_to(x_at(0), pad_t + ph);
    for i in 0..n {
        cr.line_to(x_at(i), y_at(data[i]));
    }
    cr.line_to(x_at(n - 1), pad_t + ph);
    cr.close_path();
    cr.fill();

    // Glowing price line.
    cr.new_path();
    cr.move_to(x_at(0), y_at(data[0]));
    for i in 1..n {
        cr.line_to(x_at(i), y_at(data[i]));
    }
    cr.set_source_rgba(lr, lg, lb, 0.22);
    cr.set_line_width(6.0);
    cr.stroke_preserve();
    cr.set_source_rgba(lr, lg, lb, 1.0);
    cr.set_line_width(2.2);
    cr.stroke();

    // Dashed marker at the last price.
    let lx = x_at(n - 1);
    let ly = y_at(last);
    cr.new_path();
    cr.set_dash(&[4.0, 4.0], 0.0);
    cr.set_source_rgba(lr, lg, lb, 0.40);
    cr.set_line_width(1.0);
    cr.move_to(pad_l, ly);
    cr.line_to(lx, ly);
    cr.stroke();
    cr.set_dash(&[], 0.0);

    cr.new_path();
    cr.set_source_rgba(lr, lg, lb, 0.20);
    cr.arc(lx, ly, 7.0, 0.0, TAU);
    cr.fill();
    cr.new_path();
    cr.set_source_rgba(lr, lg, lb, 1.0);
    cr.arc(lx, ly, 3.0, 0.0, TAU);
    cr.fill();
}

fn draw_sparkline(cr: &Context, w: f64, h: f64, data: &[f64]) {
    if data.len() < 2 || w < 10.0 || h < 6.0 {
        return;
    }

    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for &v in data {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if !lo.is_finite() || !hi.is_finite() {
        return;
    }
    let span = (hi - lo).max(hi.abs() * 0.002).max(1e-9);
    lo -= span * 0.15;
    hi += span * 0.15;
    let range = (hi - lo).max(1e-12);

    let n = data.len();
    let x_at = |i: usize| 1.0 + (w - 2.0) * i as f64 / (n - 1) as f64;
    let y_at = |v: f64| 2.0 + (h - 4.0) * (1.0 - (v - lo) / range);

    let first = data[0];
    let last = *data.last().unwrap();
    let (r, g, b) = if last >= first { GREEN } else { RED };

    let grad = LinearGradient::new(0.0, 0.0, 0.0, h);
    grad.add_color_stop_rgba(0.0, r, g, b, 0.26);
    grad.add_color_stop_rgba(1.0, r, g, b, 0.0);
    cr.set_source(&grad);
    cr.move_to(x_at(0), h);
    for i in 0..n {
        cr.line_to(x_at(i), y_at(data[i]));
    }
    cr.line_to(x_at(n - 1), h);
    cr.close_path();
    cr.fill();

    cr.new_path();
    cr.move_to(x_at(0), y_at(data[0]));
    for i in 1..n {
        cr.line_to(x_at(i), y_at(data[i]));
    }
    cr.set_source_rgba(r, g, b, 0.95);
    cr.set_line_width(1.7);
    cr.stroke();

    // Last value dot.
    cr.new_path();
    cr.set_source_rgba(r, g, b, 1.0);
    cr.arc(x_at(n - 1), y_at(last), 2.4, 0.0, TAU);
    cr.fill();
}

fn rounded_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(
        x + r,
        y + h - r,
        r,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
    );
    cr.arc(
        x + r,
        y + r,
        r,
        std::f64::consts::PI,
        1.5 * std::f64::consts::PI,
    );
    cr.close_path();
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn flash(label: &Label, color: &str, text: &str) {
    label.set_markup(&format!(
        "<span foreground='{}'>{}</span>",
        color,
        glib_escape(text)
    ));
}

fn glib_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn trim_zeros(mut s: String) -> String {
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    s
}
