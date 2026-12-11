//! Crypto exchange: buy and sell coins that rise and fall over time.

use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Entry, Label, Orientation, PolicyType, ScrolledWindow};

use super::{App, card};
use crate::format::{fmt_amount, fmt_pct, fmt_price};
use crate::market::{CRYPTOS, CryptoDef};
use crate::state::Holding;

pub fn build(app: &Rc<App>) -> GtkBox {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(18);
    root.set_margin_end(18);

    let head = Label::new(Some("📈 Exchange"));
    head.add_css_class("title");
    head.set_halign(Align::Start);

    let sub = Label::new(Some(
        "Buy crypto with HMSTR. Prices move every few seconds — sell high to profit.",
    ));
    sub.add_css_class("subtitle");
    sub.set_halign(Align::Start);
    sub.set_wrap(true);

    // Portfolio summary.
    let summary = card();
    let portfolio_value = Label::new(None);
    portfolio_value.set_wrap(true);
    portfolio_value.set_markup("<b>Portfolio value:</b> 0 HMSTR");
    let portfolio_pl = Label::new(None);
    portfolio_pl.add_css_class("subtitle");
    portfolio_pl.set_wrap(true);
    summary.append(&portfolio_value);
    summary.append(&portfolio_pl);

    let status = Label::new(None);
    status.add_css_class("subtitle");
    status.set_halign(Align::Start);

    let list = GtkBox::new(Orientation::Vertical, 10);
    for def in CRYPTOS {
        list.append(&crypto_card(app, def, &status));
    }

    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&list));
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);

    root.append(&head);
    root.append(&sub);
    root.append(&summary);
    root.append(&status);
    root.append(&scroll);

    // Summary refresher.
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
        let color = if pl >= 0.0 { "#4ade80" } else { "#f87171" };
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

    root
}

fn crypto_card(app: &Rc<App>, def: &'static CryptoDef, status: &Label) -> GtkBox {
    let c = card();

    let (sr, sg, sb) = def.color;

    let header = GtkBox::new(Orientation::Horizontal, 10);
    let sym = Label::new(None);
    sym.set_markup(&format!(
        "<span foreground='#{:02x}{:02x}{:02x}' weight='bold' size='large'>{}</span>",
        (sr * 255.0) as u8,
        (sg * 255.0) as u8,
        (sb * 255.0) as u8,
        def.symbol
    ));
    let name = Label::new(Some(def.name));
    name.add_css_class("subtitle");
    let spacer = Label::new(None);
    spacer.set_hexpand(true);

    let price = Label::new(None);
    price.add_css_class("money");
    let delta = Label::new(None);

    header.append(&sym);
    header.append(&name);
    header.append(&spacer);
    header.append(&price);
    header.append(&delta);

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
    app.refresh.borrow_mut().push(Rc::new(move || {
        let (p, d, coins) = {
            let market = refresh_app.market.borrow();
            let st = refresh_app.state.borrow();
            (market.price(&id), market.delta_pct(&id), st.coins)
        };
        price_label.set_markup(&format!("<b>{}</b> HMSTR", fmt_price(p)));
        let (arrow, color) = if d >= 0.0 {
            ("▲", "#4ade80")
        } else {
            ("▼", "#f87171")
        };
        delta_label.set_markup(&format!(
            "<span foreground='{}'>{}</span>",
            color,
            fmt_pct(d)
        ));
        let _ = arrow;

        let hold = {
            let st = refresh_app.state.borrow();
            st.portfolio.get(&id).cloned()
        };
        match hold {
            Some(h) if h.amount > 1e-12 => {
                let value = h.amount * p;
                let pl = (p - h.avg_price) * h.amount;
                let pl_color = if pl >= 0.0 { "#4ade80" } else { "#f87171" };
                holding_label.set_markup(&format!(
                    "You hold {} {} (≈ {} HMSTR)   •   P/L: <span foreground='{}'>{}{} HMSTR</span>",
                    trim_zeros(format!("{:.6}", h.amount)),
                    def.symbol,
                    fmt_amount(value),
                    pl_color,
                    if pl >= 0.0 { "+" } else { "" },
                    fmt_amount(pl)
                ));
            }
            _ => {
                holding_label.set_label("You don't own any of this coin.");
            }
        }
        let _ = coins;
    }));

    c
}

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
