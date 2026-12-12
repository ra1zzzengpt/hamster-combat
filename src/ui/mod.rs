#![allow(unused_must_use)]

//! Shared application shell: window, navigation, global ticker, styling and
//! hamster drawing helpers used by several screens.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::cairo::{self, Context};
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CenterBox, FlowBox, Label,
    Orientation, SelectionMode, Stack,
};

use crate::market::Market;
use crate::skins;
use crate::state::{GameState, Rarity, now_secs};

pub mod casino;
pub mod exchange;
pub mod main_screen;
pub mod shop;
pub mod skins_screen;

// ---------------------------------------------------------------------------
// Shared application state
// ---------------------------------------------------------------------------

pub struct App {
    pub state: Rc<RefCell<GameState>>,
    pub market: Rc<RefCell<Market>>,
    pub window: ApplicationWindow,
    pub stack: Stack,
    pub balance: Label,
    /// Refresh callbacks run on every tick (energy regen etc.).
    pub refresh: RefCell<Vec<Rc<dyn Fn()>>>,
    /// Ticker counter (10 ticks per second).
    pub ticks: Cell<u64>,
}

impl App {
    pub fn build(app: &Application, state: GameState, market: Market) -> Rc<App> {
        let state = Rc::new(RefCell::new(state));
        let market = Rc::new(RefCell::new(market));

        let window = ApplicationWindow::builder()
            .application(app)
            .title("Hamster Combat 4")
            .default_width(980)
            .default_height(760)
            .build();
        // Keep the layout usable even when the window manager gives the window
        // a small tile.
        window.set_size_request(460, 560);

        let balance = Label::new(None);
        balance.add_css_class("money");
        balance.add_css_class("big-num");

        let root = GtkBox::new(Orientation::Vertical, 0);

        // --- top bar ------------------------------------------------------
        let topbar = CenterBox::new();
        topbar.add_css_class("topbar");

        let title = Label::new(Some("🐹 HAMSTER COMBAT 4"));
        title.add_css_class("title");

        topbar.set_start_widget(Some(&title));
        topbar.set_center_widget(None::<&Label>);
        topbar.set_end_widget(Some(&balance));

        root.append(&topbar);

        // --- navigation ---------------------------------------------------
        let nav = FlowBox::new();
        nav.add_css_class("nav");
        nav.set_selection_mode(SelectionMode::None);
        nav.set_max_children_per_line(5);
        nav.set_min_children_per_line(1);
        nav.set_column_spacing(6);
        nav.set_row_spacing(6);
        nav.set_halign(Align::Center);
        nav.set_margin_top(8);
        nav.set_margin_bottom(8);

        let stack = Stack::new();
        stack.set_hexpand(true);
        stack.set_vexpand(true);

        let me = Rc::new(App {
            state,
            market,
            window,
            stack: stack.clone(),
            balance,
            refresh: RefCell::new(Vec::new()),
            ticks: Cell::new(0),
        });

        let mut pages: Vec<(&str, gtk4::Box)> = Vec::new();
        pages.push(("main", main_screen::build(&me)));
        pages.push(("shop", shop::build(&me)));
        pages.push(("skins", skins_screen::build(&me)));
        pages.push(("casino", casino::build(&me)));
        pages.push(("exchange", exchange::build(&me)));

        for (name, box_) in pages {
            me.stack.add_named(&box_, Some(name));
        }
        me.stack.set_visible_child_name("main");

        for (name, label) in [
            ("main", "🐹 Tap"),
            ("shop", "🛒 Shop"),
            ("skins", "🎭 Skins"),
            ("casino", "🎰 Casino"),
            ("exchange", "📈 Exchange"),
        ] {
            let btn = Button::with_label(label);
            btn.add_css_class("nav-btn");
            let name = name.to_string();
            let me2 = Rc::clone(&me);
            btn.connect_clicked(move |_| me2.stack.set_visible_child_name(&name));
            nav.insert(&btn, -1);
        }

        root.append(&nav);
        root.append(&stack);

        me.window.set_child(Some(&root));

        // --- periodic ticker: energy regen, autoclicker, market, saves -----
        let ticker_app = Rc::clone(&me);
        glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
            ticker_app.on_tick();
            glib::ControlFlow::Continue
        });

        // --- autosave on close --------------------------------------------
        let close_app = Rc::clone(&me);
        me.window.connect_close_request(move |_| {
            let _ = crate::state::save(&close_app.state.borrow());
            glib::Propagation::Proceed
        });

        me.window.present();
        me.run_refresh();
        me
    }

    fn on_tick(&self) {
        self.ticks.set(self.ticks.get() + 1);
        {
            let mut st = self.state.borrow_mut();
            let dt = now_secs() - st.last_seen;
            st.tick(dt);
        }
        {
            let mut m = self.market.borrow_mut();
            // One price update per second (the ticker runs at 10 Hz).
            if m.tick % 10 == 0 {
                m.step();
            }
        }
        self.run_refresh();

        // Autosave about every 10 seconds.
        if self.ticks.get() % 100 == 0 {
            let _ = crate::state::save(&self.state.borrow());
        }
    }

    /// Rebuild the shared top bar labels and call every screen refresh.
    pub fn run_refresh(&self) {
        let coins = self.state.borrow().coins;
        self.balance
            .set_label(&format!("{} HMSTR", crate::format::fmt_amount(coins)));

        for f in self.refresh.borrow().iter() {
            f();
        }
    }
}

// ---------------------------------------------------------------------------
// Global CSS
// ---------------------------------------------------------------------------

pub fn setup_css() {
    let css = r#"
    window, .background { background-color: #120e1c; }
    .topbar { padding: 10px 18px; background-color: #1b1530; }
    .title { font-weight: 900; font-size: 20px; color: #ffffff; }
    .money { color: #ffd54a; }
    .big-num { font-weight: 800; font-size: 22px; }
    .balance-xl { font-weight: 900; font-size: 34px; }
    .subtitle { color: #b8b0cf; font-size: 13px; }
    .card {
      background-color: rgba(255,255,255,0.06);
      border-radius: 14px;
      padding: 14px;
    }
    .card-title { font-weight: 800; font-size: 16px; color: #ffffff; }
    .nav-btn { font-weight: 700; border-radius: 10px; padding: 6px 10px; font-size: 13px; }
    .nav { padding: 4px; }
    .btn-buy { background-color: #7c3aed; color: #ffffff; font-weight: 700; border-radius: 10px; padding: 8px 16px; }
    .btn-buy:disabled { background-color: #3b3547; color: #8a8399; }
    .btn-green { background-color: #15803d; color: #ffffff; font-weight: 700; border-radius: 10px; }
    .btn-green:disabled { background-color: #2c2a38; color: #8a8399; }
    .btn-red { background-color: #b91c1c; color: #ffffff; font-weight: 700; border-radius: 10px; }
    .btn-red:disabled { background-color: #2c2a38; color: #8a8399; }
    .btn-gold { background-color: #b45309; color: #ffffff; font-weight: 700; border-radius: 10px; }
    .btn-slot { background-color: #1f1a33; border-radius: 10px; padding: 10px 12px; }
    .btn-slot:checked { background-color: #6d28d9; }
    .rar-common { color: #949aa6; }
    .rar-rare { color: #5a8cff; }
    .rar-epic { color: #a855f7; }
    .rar-legendary { color: #f97316; }
    .rar-mythic { color: #ec4899; }
    .rar-godly { color: #facc15; }
    .energy-bar progress { background-image: none; background-color: #7c3aed; }
    .energy-bar { min-height: 14px; }
    .energy-bar text { color: #ffffff; font-weight: 800; }
    .hamster-area { border-radius: 200px; }
    .result-win { color: #4ade80; font-weight: 800; font-size: 18px; }
    .result-lose { color: #f87171; font-weight: 800; font-size: 18px; }
    .flash { color: #ffffff; font-weight: 900; font-size: 20px; }
    .reel-label { font-weight: 900; font-size: 22px; }
    .bet-row { padding: 4px; }
    .bet-btn { border-radius: 8px; padding: 6px 10px; background-color: #2a2440; color: #e5e0f5; font-weight: 700; }
    .num-red { background-color: #991b1b; color: #ffffff; border-radius: 6px; font-weight: 700; }
    .num-black { background-color: #17141f; color: #ffffff; border-radius: 6px; font-weight: 700; }
    .num-green { background-color: #166534; color: #ffffff; border-radius: 6px; font-weight: 700; }
    .num-red:checked, .num-black:checked, .num-green:checked, .bet-btn:checked { background-color: #7c3aed; color: #ffffff; }
    .coin-chip { background-color: #1f1a33; border-radius: 8px; padding: 4px 10px; font-weight: 700; font-size: 12px; color: #e5e0f5; }
    .coin-chip:checked { background-color: #7c3aed; color: #ffffff; }
    .delta { font-weight: 700; font-size: 13px; }
    "#;

    let provider = gtk4::CssProvider::new();
    provider.load_from_data(css);
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

// ---------------------------------------------------------------------------
// Small widget helpers
// ---------------------------------------------------------------------------

/// A styled card container.
pub fn card() -> GtkBox {
    let b = GtkBox::new(Orientation::Vertical, 8);
    b.add_css_class("card");
    b
}

/// A section title label.
pub fn section_title(text: &str) -> Label {
    let l = Label::new(Some(text));
    l.add_css_class("card-title");
    l.set_xalign(0.0);
    l
}

// ---------------------------------------------------------------------------
// Hamster drawing
// ---------------------------------------------------------------------------

/// Draw the equipped (or given) skin: real PNG if available, otherwise a
/// procedurally drawn rarity-colored hamster placeholder.
pub fn draw_skin(cr: &Context, w: f64, h: f64, id: &str) {
    let path = skins::skin_image_path(id);
    if std::path::Path::new(&path).exists() {
        if let Ok(mut file) = std::fs::File::open(&path) {
            if let Ok(surface) = cairo::ImageSurface::create_from_png(&mut file) {
                let iw = surface.width() as f64;
                let ih = surface.height() as f64;
                if iw > 0.0 && ih > 0.0 {
                    let scale = (w / iw).min(h / ih);
                    let ox = (w - iw * scale) / 2.0;
                    let oy = (h - ih * scale) / 2.0;
                    cr.save();
                    cr.translate(ox, oy);
                    cr.scale(scale, scale);
                    cr.set_source_surface(&surface, 0.0, 0.0);
                    cr.paint();
                    cr.restore();
                    return;
                }
            }
        }
    }
    let def = skins::skin_by_id(id);
    draw_hamster_placeholder(cr, w, h, def.rarity);
}

/// A cute cartoon hamster drawn with cairo, colored by rarity.
pub fn draw_hamster_placeholder(cr: &Context, w: f64, h: f64, rarity: Rarity) {
    let (r, g, b) = rarity.color();

    let cx = w / 2.0;
    let body_r = (w.min(h) * 0.32).clamp(20.0, 160.0);
    let cy = h * 0.52;

    // drop shadow
    cr.save();
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
    cr.arc(
        cx,
        cy + body_r * 0.55,
        body_r * 0.62,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.restore();

    // body
    cr.save();
    cr.set_source_rgb(r * 0.85, g * 0.85, b * 0.85);
    cr.arc(cx, cy, body_r, 0.0, 2.0 * std::f64::consts::PI);
    cr.fill_preserve();
    cr.set_source_rgb(r, g, b);
    cr.set_line_width(body_r * 0.06);
    cr.stroke();
    cr.restore();

    // belly
    cr.save();
    cr.set_source_rgb(1.0, 0.92, 0.78);
    cr.arc(
        cx,
        cy + body_r * 0.22,
        body_r * 0.48,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.restore();

    // ears
    let ear_r = body_r * 0.22;
    cr.save();
    cr.set_source_rgb(r, g, b);
    cr.arc(
        cx - body_r * 0.55,
        cy - body_r * 0.72,
        ear_r,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.arc(
        cx + body_r * 0.55,
        cy - body_r * 0.72,
        ear_r,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.restore();
    cr.save();
    cr.set_source_rgb(0.95, 0.7, 0.8);
    cr.arc(
        cx - body_r * 0.55,
        cy - body_r * 0.72,
        ear_r * 0.55,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.arc(
        cx + body_r * 0.55,
        cy - body_r * 0.72,
        ear_r * 0.55,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.restore();

    // eyes
    let eye_r = body_r * 0.085;
    let eye_y = cy - body_r * 0.12;
    cr.save();
    cr.set_source_rgb(0.1, 0.08, 0.12);
    cr.arc(
        cx - body_r * 0.3,
        eye_y,
        eye_r,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.arc(
        cx + body_r * 0.3,
        eye_y,
        eye_r,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    // eye shine
    cr.set_source_rgb(1.0, 1.0, 1.0);
    cr.arc(
        cx - body_r * 0.3 + eye_r * 0.3,
        eye_y - eye_r * 0.3,
        eye_r * 0.3,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.arc(
        cx + body_r * 0.3 + eye_r * 0.3,
        eye_y - eye_r * 0.3,
        eye_r * 0.3,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.restore();

    // nose
    cr.save();
    cr.set_source_rgb(0.95, 0.4, 0.45);
    cr.arc(
        cx,
        cy + body_r * 0.05,
        body_r * 0.06,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.restore();

    // cheeks
    cr.save();
    cr.set_source_rgba(0.95, 0.6, 0.65, 0.5);
    cr.arc(
        cx - body_r * 0.5,
        cy + body_r * 0.12,
        body_r * 0.09,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.arc(
        cx + body_r * 0.5,
        cy + body_r * 0.12,
        body_r * 0.09,
        0.0,
        2.0 * std::f64::consts::PI,
    );
    cr.fill();
    cr.restore();

    // smile
    cr.save();
    cr.set_source_rgba(0.32, 0.18, 0.2, 0.9);
    cr.set_line_width(body_r * 0.035);
    cr.arc(
        cx,
        cy + body_r * 0.14,
        body_r * 0.15,
        0.15 * std::f64::consts::PI,
        0.85 * std::f64::consts::PI,
    );
    cr.stroke();
    cr.restore();
}
