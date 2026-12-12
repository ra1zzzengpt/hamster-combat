#![allow(unused_must_use)]

//! Casino: animated roulette wheel and slot reels.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::cairo::{Context, FontSlant, FontWeight};
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DrawingArea, Grid, Label, Orientation, PolicyType,
    ScrolledWindow, SpinButton, Stack, StackSwitcher, ToggleButton,
};
use rand::Rng;

use super::{App, card, section_title};
use crate::format::fmt_amount;

const TAU: f64 = std::f64::consts::TAU;
const RED_NUMBERS: [i32; 18] = [
    1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36,
];

fn is_red(n: i32) -> bool {
    RED_NUMBERS.contains(&n)
}

// ---------------------------------------------------------------------------
// Roulette bet model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Bet {
    Red,
    Black,
    Odd,
    Even,
    Low,
    High,
    Number(i32),
}

impl Bet {
    fn label(self) -> String {
        match self {
            Bet::Red => "Red".into(),
            Bet::Black => "Black".into(),
            Bet::Odd => "Odd".into(),
            Bet::Even => "Even".into(),
            Bet::Low => "1–18".into(),
            Bet::High => "19–36".into(),
            Bet::Number(n) => format!("Number {n}"),
        }
    }
    fn multiplier(self) -> f64 {
        match self {
            Bet::Number(_) => 36.0,
            _ => 2.0,
        }
    }
    fn wins(self, n: i32) -> bool {
        match self {
            Bet::Red => n != 0 && is_red(n),
            Bet::Black => n != 0 && !is_red(n),
            Bet::Odd => n != 0 && n % 2 == 1,
            Bet::Even => n != 0 && n % 2 == 0,
            Bet::Low => (1..=18).contains(&n),
            Bet::High => (19..=36).contains(&n),
            Bet::Number(x) => n == x,
        }
    }
}

// ---------------------------------------------------------------------------
// Screen
// ---------------------------------------------------------------------------

pub fn build(app: &Rc<App>) -> GtkBox {
    let root = GtkBox::new(Orientation::Vertical, 8);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(14);
    root.set_margin_end(14);

    let head = GtkBox::new(Orientation::Horizontal, 12);
    let title = Label::new(Some("🎰 Casino"));
    title.add_css_class("title");
    title.set_hexpand(true);
    title.set_halign(Align::Start);
    let net = Label::new(None);
    net.add_css_class("subtitle");
    head.append(&title);
    head.append(&net);

    let stack = Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.add_titled(&roulette_page(app), Some("roulette"), "🎡 Roulette");
    stack.add_titled(&slots_page(app), Some("slots"), "🎰 Slots");

    let switcher = StackSwitcher::new();
    switcher.set_stack(Some(&stack));
    switcher.set_halign(Align::Center);

    root.append(&head);
    root.append(&switcher);
    root.append(&stack);

    let refresh_app = Rc::clone(app);
    app.refresh.borrow_mut().push(Rc::new(move || {
        let st = refresh_app.state.borrow();
        let netv = st.casino_net;
        let color = if netv >= 0.0 { "#4ade80" } else { "#f87171" };
        net.set_markup(&format!(
            "Net result: <span foreground='{}'>{}{} HMSTR</span>",
            color,
            if netv >= 0.0 { "+" } else { "" },
            fmt_amount(netv)
        ));
    }));

    root
}

// ---------------------------------------------------------------------------
// Roulette page
// ---------------------------------------------------------------------------

fn roulette_page(app: &Rc<App>) -> ScrolledWindow {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.set_margin_top(14);
    page.set_margin_bottom(14);
    page.set_margin_start(14);
    page.set_margin_end(14);
    page.set_valign(Align::Start);

    let rot = Rc::new(Cell::new(0.0_f64));
    let wheel = DrawingArea::new();
    wheel.set_size_request(360, 360);
    wheel.set_halign(Align::Center);
    wheel.set_hexpand(false);
    wheel.set_vexpand(false);
    let rot_draw = Rc::clone(&rot);
    wheel.set_draw_func(move |_, cr, w, h| {
        draw_wheel(cr, w as f64, h as f64, rot_draw.get());
    });

    let result = Label::new(Some("Place your bet and spin!"));
    result.add_css_class("subtitle");
    result.set_halign(Align::Center);
    result.set_wrap(true);
    result.set_justify(gtk4::Justification::Center);
    result.set_size_request(360, -1);

    let history = Label::new(None);
    history.add_css_class("subtitle");
    history.set_halign(Align::Center);

    let left = GtkBox::new(Orientation::Vertical, 10);
    left.set_valign(Align::Start);
    left.set_halign(Align::Center);
    left.set_vexpand(false);
    left.append(&wheel);
    left.append(&result);
    left.append(&history);

    // --- controls -----------------------------------------------------------
    let right = GtkBox::new(Orientation::Vertical, 8);
    right.set_size_request(420, -1);
    right.set_valign(Align::Start);
    right.set_halign(Align::Center);
    right.set_vexpand(false);

    let c = card();
    c.append(&section_title("Place your bet"));

    let amount_row = GtkBox::new(Orientation::Horizontal, 8);
    let amount_lbl = Label::new(Some("Amount:"));
    let bet_spin = SpinButton::with_range(1.0, 1_000_000_000_000.0, 100.0);
    bet_spin.set_value(100.0);
    bet_spin.set_numeric(true);
    bet_spin.set_digits(0);
    bet_spin.set_size_request(150, -1);
    amount_row.append(&amount_lbl);
    amount_row.append(&bet_spin);

    let chips = GtkBox::new(Orientation::Horizontal, 6);
    for (label, add) in [
        ("+100", 100.0),
        ("+1K", 1_000.0),
        ("+10K", 10_000.0),
        ("+100K", 100_000.0),
    ] {
        let b = Button::with_label(label);
        b.add_css_class("btn-slot");
        let spin_clone = bet_spin.clone();
        b.connect_clicked(move |_| spin_clone.set_value(spin_clone.value() + add));
        chips.append(&b);
    }

    c.append(&amount_row);
    c.append(&chips);

    let selected: Rc<RefCell<Option<Bet>>> = Rc::new(RefCell::new(Some(Bet::Red)));
    let summary = Label::new(None);
    summary.set_halign(Align::Start);
    summary.set_markup("Bet: <b>Red</b>");

    // Bet-type toggles share one radio group with the numbers.
    let leader = ToggleButton::new();
    leader.set_label("Red");
    leader.add_css_class("bet-btn");
    leader.add_css_class("num-red");
    leader.set_active(true);

    let type_grid = Grid::new();
    type_grid.set_column_spacing(6);
    type_grid.set_row_spacing(6);
    type_grid.attach(&leader, 0, 0, 1, 1);
    register_bet_toggle(&leader, Bet::Red, &selected, &summary);

    for (i, (bet, label)) in [
        (Bet::Black, "Black"),
        (Bet::Odd, "Odd"),
        (Bet::Even, "Even"),
        (Bet::Low, "1–18"),
        (Bet::High, "19–36"),
    ]
    .into_iter()
    .enumerate()
    {
        let b = ToggleButton::new();
        b.set_label(label);
        b.add_css_class("bet-btn");
        if matches!(bet, Bet::Black) {
            b.add_css_class("num-black");
        }
        b.set_group(Some(&leader));
        let row = (i + 1) / 3;
        let col = (i + 1) % 3;
        type_grid.attach(&b, col as i32, row as i32, 1, 1);
        register_bet_toggle(&b, bet, &selected, &summary);
    }

    // Number grid 1..36 in 9 columns + zero.
    let num_grid = Grid::new();
    num_grid.set_column_spacing(4);
    num_grid.set_row_spacing(4);
    num_grid.set_margin_top(6);

    let zero = ToggleButton::new();
    zero.set_label("0");
    zero.add_css_class("num-green");
    zero.set_group(Some(&leader));
    zero.set_size_request(40, 32);
    num_grid.attach(&zero, 0, 0, 9, 1);
    register_bet_toggle(&zero, Bet::Number(0), &selected, &summary);

    for n in 1..=36 {
        let b = ToggleButton::new();
        b.set_label(&n.to_string());
        b.add_css_class(if is_red(n) { "num-red" } else { "num-black" });
        b.set_group(Some(&leader));
        b.set_size_request(40, 32);
        let idx = n - 1;
        let row = 1 + idx / 9;
        let col = idx % 9;
        num_grid.attach(&b, col, row, 1, 1);
        register_bet_toggle(&b, Bet::Number(n), &selected, &summary);
    }

    let spin_btn = Button::with_label("SPIN");
    spin_btn.add_css_class("btn-gold");
    spin_btn.set_size_request(-1, 46);

    c.append(&type_grid);
    c.append(&num_grid);
    c.append(&summary);
    c.append(&spin_btn);

    right.append(&c);

    // --- spin logic ----------------------------------------------------------
    let spinning = Rc::new(Cell::new(false));
    let spin_app = Rc::clone(app);
    let spin_rot = Rc::clone(&rot);
    let spin_wheel = wheel.clone();
    let spin_selected = Rc::clone(&selected);
    let spin_result = result.clone();
    let spin_history = history.clone();
    let spin_flag = Rc::clone(&spinning);
    let spin_button = spin_btn.clone();
    let spin_amount = bet_spin.clone();

    spin_btn.connect_clicked(move |_| {
        if spin_flag.get() {
            return;
        }
        let amount = spin_amount.value().max(1.0);
        let bet = match *spin_selected.borrow() {
            Some(b) => b,
            None => {
                spin_result.set_markup("<span foreground='#f87171'>Pick a bet first!</span>");
                return;
            }
        };
        {
            let mut st = spin_app.state.borrow_mut();
            if !st.try_pay(amount) {
                drop(st);
                spin_result.set_markup("<span foreground='#f87171'>Not enough HMSTR!</span>");
                return;
            }
        }
        spin_app.run_refresh();
        spin_flag.set(true);
        spin_button.set_sensitive(false);
        spin_result.set_label("Spinning…");

        let winner: i32 = rand::thread_rng().gen_range(0..=36);
        let start = spin_rot.get();
        let sa = TAU / 37.0;
        let desired = (-(winner as f64) * sa - sa / 2.0 - std::f64::consts::FRAC_PI_2)
            .rem_euclid(TAU);
        let mut target = desired + TAU * (5.0 + rand::thread_rng().gen_range(0..3) as f64);
        while target < start + TAU * 3.0 {
            target += TAU;
        }

        let t0 = Instant::now();
        let duration = 3.6;
        let anim_app = Rc::clone(&spin_app);
        let anim_rot = Rc::clone(&spin_rot);
        let anim_wheel = spin_wheel.clone();
        let anim_result = spin_result.clone();
        let anim_history = spin_history.clone();
        let anim_flag = Rc::clone(&spin_flag);
        let anim_button = spin_button.clone();

        glib::timeout_add_local(Duration::from_millis(16), move || {
            let t = (t0.elapsed().as_secs_f64() / duration).min(1.0);
            if t >= 1.0 {
                anim_rot.set(target);
                anim_wheel.queue_draw();

                let won = bet.wins(winner);
                let ret = if won { amount * bet.multiplier() } else { 0.0 };
                {
                    let mut st = anim_app.state.borrow_mut();
                    st.add_coins(ret);
                    st.casino_net += ret - amount;
                    st.casino_rolls += 1;
                }

                if won {
                    anim_result.set_markup(&format!(
                        "<span foreground='#4ade80' weight='bold' size='large'>You won {} HMSTR!</span>",
                        fmt_amount(ret)
                    ));
                } else {
                    anim_result.set_markup(&format!(
                        "<span foreground='#f87171' weight='bold' size='large'>You lost {} HMSTR</span>",
                        fmt_amount(amount)
                    ));
                }
                let col = if winner == 0 {
                    "#22c55e"
                } else if is_red(winner) {
                    "#ef4444"
                } else {
                    "#cbd5e1"
                };
                anim_history.set_markup(&format!(
                    "Last number: <span foreground='{}' weight='bold'>{}</span>",
                    col, winner
                ));

                anim_flag.set(false);
                anim_button.set_sensitive(true);
                anim_app.run_refresh();
                glib::ControlFlow::Break
            } else {
                let eased = 1.0 - (1.0 - t).powi(3);
                anim_rot.set(start + (target - start) * eased);
                anim_wheel.queue_draw();
                glib::ControlFlow::Continue
            }
        });
    });

    // Wheel on the left, betting controls on the right. Narrow windows get a
    // horizontal scrollbar instead of a squashed layout.
    let columns = Grid::new();
    columns.set_column_spacing(24);
    columns.set_row_spacing(16);
    columns.set_halign(Align::Center);
    columns.set_valign(Align::Start);
    columns.attach(&left, 0, 0, 1, 1);
    columns.attach(&right, 1, 0, 1, 1);
    page.append(&columns);

    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&page));
    scroll.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    scroll
}

fn register_bet_toggle(
    btn: &ToggleButton,
    bet: Bet,
    selected: &Rc<RefCell<Option<Bet>>>,
    summary: &Label,
) {
    let sel = Rc::clone(selected);
    let sum = summary.clone();
    btn.connect_toggled(move |b| {
        if b.is_active() {
            *sel.borrow_mut() = Some(bet);
            sum.set_markup(&format!("Bet: <b>{}</b>", bet.label()));
        }
    });
}

fn sector_color(n: i32) -> (f64, f64, f64) {
    if n == 0 {
        (0.05, 0.38, 0.18)
    } else if is_red(n) {
        (0.68, 0.13, 0.13)
    } else {
        (0.09, 0.09, 0.13)
    }
}

fn draw_wheel(cr: &Context, w: f64, h: f64, rot: f64) {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let r = w.min(h) / 2.0 - 14.0;
    let sa = TAU / 37.0;

    // shadow
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.4);
    cr.arc(cx, cy, r + 6.0, 0.0, TAU);
    cr.fill();

    for i in 0..37 {
        let a0 = rot + i as f64 * sa;
        let a1 = a0 + sa;
        let (rr, gg, bb) = sector_color(i as i32);
        cr.set_source_rgb(rr, gg, bb);
        cr.move_to(cx, cy);
        cr.arc(cx, cy, r, a0, a1);
        cr.close_path();
        cr.fill();

        // separator
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
        cr.set_line_width(1.0);
        cr.move_to(cx, cy);
        cr.line_to(cx + r * a0.cos(), cy + r * a0.sin());
        cr.stroke();

        // number label
        let mid = a0 + sa / 2.0;
        let tx = cx + r * 0.80 * mid.cos();
        let ty = cy + r * 0.80 * mid.sin();
        cr.save();
        cr.translate(tx, ty);
        cr.rotate(mid + std::f64::consts::FRAC_PI_2);
        cr.select_font_face("Sans", FontSlant::Normal, FontWeight::Bold);
        cr.set_font_size(11.0);
        let text = i.to_string();
        let ext = cr.text_extents(&text).unwrap();
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.move_to(-ext.width() / 2.0, ext.height() / 2.0);
        cr.show_text(&text);
        cr.restore();
        // show_text leaves a current point behind; drop the path so the next
        // shape (rim/hub/pointer) does not get a stray radial line attached.
        cr.new_path();
    }

    // golden rim
    cr.new_path();
    cr.set_source_rgb(0.98, 0.84, 0.26);
    cr.set_line_width(5.0);
    cr.arc(cx, cy, r, 0.0, TAU);
    cr.stroke();

    // hub
    cr.new_path();
    cr.set_source_rgb(0.12, 0.09, 0.20);
    cr.arc(cx, cy, r * 0.18, 0.0, TAU);
    cr.fill();
    cr.new_path();
    cr.set_source_rgb(0.98, 0.84, 0.26);
    cr.set_line_width(3.0);
    cr.arc(cx, cy, r * 0.18, 0.0, TAU);
    cr.stroke();

    // pointer
    cr.new_path();
    cr.set_source_rgb(1.0, 1.0, 1.0);
    cr.move_to(cx, cy - r - 4.0);
    cr.line_to(cx - 11.0, cy - r + 16.0);
    cr.line_to(cx + 11.0, cy - r + 16.0);
    cr.close_path();
    cr.fill();
}

// ---------------------------------------------------------------------------
// Slots
// ---------------------------------------------------------------------------

const SYMBOLS: [(&str, (f64, f64, f64)); 7] = [
    ("7", (0.98, 0.84, 0.26)),
    ("DIAMOND", (0.32, 0.85, 0.95)),
    ("STAR", (0.98, 0.90, 0.32)),
    ("BELL", (0.95, 0.60, 0.18)),
    ("CHERRY", (0.92, 0.28, 0.36)),
    ("LEMON", (0.72, 0.90, 0.22)),
    ("BAR", (0.68, 0.68, 0.76)),
];

fn slot_multiplier(a: usize, b: usize, c: usize) -> f64 {
    if a == b && b == c {
        match a {
            0 => 20.0,
            1 => 12.0,
            2 => 8.0,
            3 => 5.0,
            4 => 4.0,
            5 => 3.0,
            6 => 2.0,
            _ => 0.0,
        }
    } else if a == b || b == c || a == c {
        1.0
    } else {
        0.0
    }
}

fn slots_page(app: &Rc<App>) -> ScrolledWindow {
    let page = GtkBox::new(Orientation::Vertical, 14);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_halign(Align::Center);
    page.set_valign(Align::Start);

    let title = Label::new(Some("🎰 Lucky Reels"));
    title.add_css_class("title");

    let reel_indices = [
        Rc::new(Cell::new(0usize)),
        Rc::new(Cell::new(1usize)),
        Rc::new(Cell::new(2usize)),
    ];

    let reels_row = GtkBox::new(Orientation::Horizontal, 12);
    reels_row.set_halign(Align::Center);
    let areas: Vec<DrawingArea> = reel_indices
        .iter()
        .map(|idx| {
            let area = DrawingArea::new();
            area.set_size_request(124, 220);
            area.set_hexpand(false);
            area.set_vexpand(false);
            let idx = Rc::clone(idx);
            area.set_draw_func(move |_, cr, w, h| {
                draw_reel(cr, w as f64, h as f64, idx.get());
            });
            area
        })
        .collect();
    for a in &areas {
        reels_row.append(a);
    }

    let payout = Label::new(None);
    payout.add_css_class("subtitle");
    payout.set_halign(Align::Center);
    payout.set_wrap(true);
    payout.set_justify(gtk4::Justification::Center);
    payout.set_markup(
        "<b>Payouts</b>   7·7·7 ×20   ◆×12   ★×8   BELL×5   CHERRY×4   LEMON×3   BAR×2   •   two of a kind ×1",
    );

    let controls = card();
    controls.set_halign(Align::Center);

    let amount_row = GtkBox::new(Orientation::Horizontal, 8);
    let amount_lbl = Label::new(Some("Bet:"));
    let bet_spin = SpinButton::with_range(1.0, 100_000_000.0, 100.0);
    bet_spin.set_value(100.0);
    bet_spin.set_numeric(true);
    bet_spin.set_digits(0);
    bet_spin.set_size_request(150, -1);
    amount_row.append(&amount_lbl);
    amount_row.append(&bet_spin);

    let spin_btn = Button::with_label("SPIN");
    spin_btn.add_css_class("btn-gold");
    spin_btn.set_size_request(-1, 44);
    amount_row.append(&spin_btn);

    let result = Label::new(Some("Press SPIN to play."));
    result.add_css_class("subtitle");
    result.set_halign(Align::Center);

    controls.append(&amount_row);
    controls.append(&result);

    page.append(&title);
    page.append(&reels_row);
    page.append(&payout);
    page.append(&controls);

    let spinning = Rc::new(Cell::new(false));
    let spin_app = Rc::clone(app);
    let spin_flag = Rc::clone(&spinning);
    let spin_btn2 = spin_btn.clone();
    let spin_result = result.clone();
    let spin_bet = bet_spin.clone();
    let idx0 = Rc::clone(&reel_indices[0]);
    let idx1 = Rc::clone(&reel_indices[1]);
    let idx2 = Rc::clone(&reel_indices[2]);
    let area0 = areas[0].clone();
    let area1 = areas[1].clone();
    let area2 = areas[2].clone();

    spin_btn.connect_clicked(move |_| {
        if spin_flag.get() {
            return;
        }
        let amount = spin_bet.value().max(1.0);
        {
            let mut st = spin_app.state.borrow_mut();
            if !st.try_pay(amount) {
                drop(st);
                spin_result.set_markup("<span foreground='#f87171'>Not enough HMSTR!</span>");
                return;
            }
        }
        spin_app.run_refresh();
        spin_flag.set(true);
        spin_btn2.set_sensitive(false);
        spin_result.set_label("Spinning…");

        let mut rng = rand::thread_rng();
        let finals = [
            rng.gen_range(0..SYMBOLS.len()),
            rng.gen_range(0..SYMBOLS.len()),
            rng.gen_range(0..SYMBOLS.len()),
        ];
        let stops = [0.8, 1.3, 1.8];
        let total = 1.95;
        let t0 = Instant::now();

        let anim_app = Rc::clone(&spin_app);
        let anim_flag = Rc::clone(&spin_flag);
        let anim_btn = spin_btn2.clone();
        let anim_result = spin_result.clone();
        let idx0 = Rc::clone(&idx0);
        let idx1 = Rc::clone(&idx1);
        let idx2 = Rc::clone(&idx2);
        let area0 = area0.clone();
        let area1 = area1.clone();
        let area2 = area2.clone();

        glib::timeout_add_local(Duration::from_millis(55), move || {
            let t = t0.elapsed().as_secs_f64();
            let n = SYMBOLS.len();
            let idxs = [&idx0, &idx1, &idx2];
            let areas = [&area0, &area1, &area2];

            for i in 0..3 {
                let cur = idxs[i].get();
                if t < stops[i] {
                    let mut rng = rand::thread_rng();
                    let next = rng.gen_range(0..n);
                    if next != cur {
                        idxs[i].set(next);
                    }
                } else if cur != finals[i] {
                    idxs[i].set(finals[i]);
                }
                areas[i].queue_draw();
            }

            if t >= total {
                let mult = slot_multiplier(finals[0], finals[1], finals[2]);
                let ret = amount * mult;
                {
                    let mut st = anim_app.state.borrow_mut();
                    st.add_coins(ret);
                    st.casino_net += ret - amount;
                    st.slots_spins += 1;
                }
                if mult >= 2.0 {
                    anim_result.set_markup(&format!(
                        "<span foreground='#4ade80' weight='bold' size='large'>JACKPOT! Won {} HMSTR (×{:.0})</span>",
                        fmt_amount(ret),
                        mult
                    ));
                } else if mult >= 1.0 {
                    anim_result.set_markup(&format!(
                        "<span foreground='#fbbf24' weight='bold'>Two of a kind — returned {} HMSTR</span>",
                        fmt_amount(ret)
                    ));
                } else {
                    anim_result.set_markup(&format!(
                        "<span foreground='#f87171' weight='bold'>No win — lost {} HMSTR</span>",
                        fmt_amount(amount)
                    ));
                }
                anim_flag.set(false);
                anim_btn.set_sensitive(true);
                anim_app.run_refresh();
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    });

    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&page));
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll
}

fn draw_reel(cr: &Context, w: f64, h: f64, idx: usize) {
    rounded_rect(cr, 2.0, 2.0, w - 4.0, h - 4.0, 14.0);
    cr.set_source_rgb(0.07, 0.05, 0.12);
    cr.fill();

    let n = SYMBOLS.len();
    let row_h = h / 3.0;

    // center highlight
    rounded_rect(cr, 6.0, row_h + 4.0, w - 12.0, row_h - 8.0, 10.0);
    cr.set_source_rgba(0.49, 0.20, 0.90, 0.30);
    cr.fill();

    let items = [(idx + n - 1) % n, idx, (idx + 1) % n];
    for row in 0..3 {
        let sym = &SYMBOLS[items[row]];
        let (alpha, scale) = if row == 1 { (1.0, 1.0) } else { (0.30, 0.8) };
        draw_symbol(
            cr,
            w / 2.0,
            row as f64 * row_h + row_h / 2.0,
            sym,
            alpha,
            scale,
        );
    }

    // border
    rounded_rect(cr, 2.0, 2.0, w - 4.0, h - 4.0, 14.0);
    cr.set_source_rgba(0.49, 0.20, 0.90, 0.6);
    cr.set_line_width(2.0);
    cr.stroke();
}

fn draw_symbol(
    cr: &Context,
    cx: f64,
    cy: f64,
    sym: &(&str, (f64, f64, f64)),
    alpha: f64,
    scale: f64,
) {
    let label = sym.0;
    let (r, g, b) = sym.1;
    let s = 44.0 * scale;
    let tau = 2.0 * std::f64::consts::PI;

    cr.save();

    // Text symbols.
    if label == "7" || label == "BAR" {
        cr.select_font_face("Sans", FontSlant::Normal, FontWeight::Bold);
        let fs = if label.chars().count() <= 2 {
            40.0
        } else {
            19.0
        } * scale;
        cr.set_font_size(fs);
        let ext = cr.text_extents(label).unwrap();
        cr.set_source_rgba(r, g, b, alpha);
        cr.move_to(cx - ext.width() / 2.0, cy + ext.height() / 2.0);
        cr.show_text(label);
        cr.restore();
        return;
    }

    match label {
        "DIAMOND" => {
            cr.move_to(cx, cy - s * 0.52);
            cr.line_to(cx + s * 0.42, cy);
            cr.line_to(cx, cy + s * 0.52);
            cr.line_to(cx - s * 0.42, cy);
            cr.close_path();
            cr.set_source_rgba(r, g, b, alpha);
            cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, alpha * 0.75);
            cr.set_line_width(s * 0.045);
            cr.stroke();
            // facet lines
            cr.set_source_rgba(1.0, 1.0, 1.0, alpha * 0.45);
            cr.set_line_width(s * 0.025);
            cr.move_to(cx - s * 0.42, cy);
            cr.line_to(cx, cy - s * 0.18);
            cr.line_to(cx + s * 0.42, cy);
            cr.stroke();
        }
        "STAR" => {
            let outer = s * 0.50;
            let inner = s * 0.21;
            for i in 0..10 {
                let ang = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::PI / 5.0;
                let rad = if i % 2 == 0 { outer } else { inner };
                let x = cx + rad * ang.cos();
                let y = cy + rad * ang.sin();
                if i == 0 {
                    cr.move_to(x, y);
                } else {
                    cr.line_to(x, y);
                }
            }
            cr.close_path();
            cr.set_source_rgba(r, g, b, alpha);
            cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, alpha * 0.7);
            cr.set_line_width(s * 0.04);
            cr.stroke();
        }
        "BELL" => {
            cr.set_source_rgba(r, g, b, alpha);
            // dome
            cr.move_to(cx - s * 0.37, cy + s * 0.16);
            cr.curve_to(
                cx - s * 0.35,
                cy - s * 0.42,
                cx + s * 0.35,
                cy - s * 0.42,
                cx + s * 0.37,
                cy + s * 0.16,
            );
            cr.close_path();
            cr.fill();
            // base bar
            cr.rectangle(cx - s * 0.43, cy + s * 0.16, s * 0.86, s * 0.12);
            cr.fill();
            // top knob
            cr.arc(cx, cy - s * 0.40, s * 0.06, 0.0, tau);
            cr.fill();
            // clapper
            cr.arc(cx, cy + s * 0.37, s * 0.085, 0.0, tau);
            cr.fill();
            // shine
            cr.set_source_rgba(1.0, 1.0, 1.0, alpha * 0.35);
            cr.arc(cx - s * 0.14, cy - s * 0.16, s * 0.07, 0.0, tau);
            cr.fill();
        }
        "CHERRY" => {
            // stems
            cr.set_source_rgba(0.36, 0.72, 0.28, alpha);
            cr.set_line_width(s * 0.05);
            cr.move_to(cx - s * 0.20, cy + s * 0.10);
            cr.curve_to(
                cx - s * 0.12,
                cy - s * 0.12,
                cx - s * 0.02,
                cy - s * 0.22,
                cx + s * 0.02,
                cy - s * 0.38,
            );
            cr.stroke();
            cr.move_to(cx + s * 0.20, cy + s * 0.08);
            cr.curve_to(
                cx + s * 0.16,
                cy - s * 0.10,
                cx + s * 0.07,
                cy - s * 0.22,
                cx + s * 0.02,
                cy - s * 0.38,
            );
            cr.stroke();
            // leaf
            cr.save();
            cr.translate(cx + s * 0.06, cy - s * 0.36);
            cr.rotate(-0.55);
            cr.scale(s * 0.16, s * 0.07);
            cr.arc(0.0, 0.0, 1.0, 0.0, tau);
            cr.restore();
            cr.fill();
            // cherries
            cr.set_source_rgba(r, g, b, alpha);
            cr.arc(cx - s * 0.22, cy + s * 0.24, s * 0.20, 0.0, tau);
            cr.fill();
            cr.arc(cx + s * 0.22, cy + s * 0.20, s * 0.20, 0.0, tau);
            cr.fill();
            // highlights
            cr.set_source_rgba(1.0, 1.0, 1.0, alpha * 0.45);
            cr.arc(cx - s * 0.28, cy + s * 0.17, s * 0.055, 0.0, tau);
            cr.fill();
            cr.arc(cx + s * 0.16, cy + s * 0.13, s * 0.055, 0.0, tau);
            cr.fill();
        }
        "LEMON" => {
            // lemon body
            cr.save();
            cr.translate(cx, cy + s * 0.03);
            cr.rotate(-0.45);
            cr.scale(s * 0.40, s * 0.28);
            cr.arc(0.0, 0.0, 1.0, 0.0, tau);
            cr.restore();
            cr.set_source_rgba(r, g, b, alpha);
            cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, alpha * 0.5);
            cr.set_line_width(s * 0.03);
            cr.stroke();
            // leaf
            cr.save();
            cr.translate(cx + s * 0.22, cy - s * 0.24);
            cr.rotate(-0.7);
            cr.scale(s * 0.14, s * 0.065);
            cr.arc(0.0, 0.0, 1.0, 0.0, tau);
            cr.restore();
            cr.set_source_rgba(0.36, 0.72, 0.28, alpha);
            cr.fill();
            // shine
            cr.set_source_rgba(1.0, 1.0, 1.0, alpha * 0.55);
            cr.save();
            cr.translate(cx - s * 0.10, cy - s * 0.02);
            cr.rotate(-0.45);
            cr.scale(s * 0.10, s * 0.045);
            cr.arc(0.0, 0.0, 1.0, 0.0, tau);
            cr.restore();
            cr.fill();
        }
        _ => {}
    }

    cr.restore();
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
