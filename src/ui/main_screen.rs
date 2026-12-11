//! Main screen: tap the hamster, watch energy and passive income.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, DrawingArea, Fixed, GestureClick, Label, Orientation, Overlay,
    PolicyType, ProgressBar, ScrolledWindow,
};

use super::{App, card};
use crate::format::fmt_amount;

pub fn build(app: &Rc<App>) -> GtkBox {
    let outer = GtkBox::new(Orientation::Vertical, 0);
    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_halign(Align::Center);
    root.set_valign(Align::Start);
    root.set_vexpand(true);

    // Large balance readout.
    let coins_big = Label::new(None);
    coins_big.add_css_class("money");
    coins_big.add_css_class("balance-xl");
    coins_big.set_halign(Align::Center);
    let stats = Label::new(None);
    stats.add_css_class("subtitle");
    stats.set_halign(Align::Center);

    // --- hamster + floating "+N" labels -----------------------------------
    let overlay = Overlay::new();
    overlay.set_halign(Align::Center);
    overlay.set_size_request(340, 340);

    let pulse = Rc::new(Cell::new(0.0_f64));
    let area = DrawingArea::new();
    area.set_size_request(340, 340);
    area.set_hexpand(true);
    area.set_vexpand(true);

    let draw_app = Rc::clone(app);
    let pulse_draw = Rc::clone(&pulse);
    area.set_draw_func(move |_, cr, w, h| {
        let (id, scale) = {
            let st = draw_app.state.borrow();
            (st.equipped.clone(), 1.0 + 0.07 * pulse_draw.get())
        };
        let wf = w as f64;
        let hf = h as f64;
        cr.save();
        cr.translate(wf / 2.0, hf / 2.0);
        cr.scale(scale, scale);
        cr.translate(-wf / 2.0, -hf / 2.0);
        super::draw_skin(cr, wf, hf, &id);
        cr.restore();
    });

    let fixed = Fixed::new();
    fixed.set_hexpand(true);
    fixed.set_vexpand(true);
    fixed.set_can_target(false);

    overlay.set_child(Some(&area));
    overlay.add_overlay(&fixed);

    // Tap gesture.
    let gesture = GestureClick::new();
    let click_app = Rc::clone(app);
    let click_fixed = fixed.clone();
    let click_area = area.clone();
    let click_pulse = Rc::clone(&pulse);
    gesture.connect_pressed(move |_, _n, x, y| {
        let gain = { click_app.state.borrow_mut().do_tap() };
        if gain > 0.0 {
            spawn_float(&click_fixed, x, y, fmt_amount(gain));
            click_pulse.set(1.0);
            animate_pulse(&click_area, Rc::clone(&click_pulse));
            click_app.run_refresh();
        } else {
            click_app.run_refresh();
        }
    });
    area.add_controller(gesture);

    // --- energy ------------------------------------------------------------
    let energy_card = card();
    energy_card.set_size_request(380, -1);

    let energy_bar = ProgressBar::new();
    energy_bar.add_css_class("energy-bar");
    energy_bar.set_show_text(true);

    let warning = Label::new(None);
    warning.add_css_class("result-lose");
    warning.set_visible(false);

    let skin_label = Label::new(None);
    skin_label.add_css_class("subtitle");
    skin_label.set_halign(Align::Center);

    let hint = Label::new(Some(
        "Tap the hamster to earn HMSTR. Each tap costs 1 energy — it regenerates over time.",
    ));
    hint.add_css_class("subtitle");
    hint.set_wrap(true);
    hint.set_justify(gtk4::Justification::Center);

    energy_card.append(&energy_bar);
    energy_card.append(&warning);
    energy_card.append(&hint);

    root.append(&coins_big);
    root.append(&stats);
    root.append(&overlay);
    root.append(&skin_label);
    root.append(&energy_card);

    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&root));
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    outer.append(&scroll);

    // --- refresh -----------------------------------------------------------
    let refresh_app = Rc::clone(app);
    app.refresh.borrow_mut().push(Rc::new(move || {
        let st = refresh_app.state.borrow();
        coins_big.set_label(&format!("{} HMSTR", fmt_amount(st.coins)));
        stats.set_label(&format!(
            "Per tap: {}   •   Auto: {}/s",
            fmt_amount(st.per_tap()),
            fmt_amount(st.auto_per_sec())
        ));

        let def = crate::skins::skin_by_id(&st.equipped);
        skin_label.set_markup(&format!(
            "{}   •   <span foreground='#4ade80'>×{:.2} per tap</span>",
            def.name, def.mult
        ));

        let maxe = st.max_energy();
        let frac = if maxe > 0.0 {
            (st.energy / maxe).clamp(0.0, 1.0)
        } else {
            0.0
        };
        energy_bar.set_fraction(frac);
        energy_bar.set_text(Some(&format!("⚡ {:.0} / {:.0} energy", st.energy, maxe)));

        if st.energy < 1.0 {
            let secs = ((1.0 - st.energy) / st.regen_per_sec().max(0.001)).ceil() as i64;
            warning.set_label(&format!("Out of energy — recharging ({secs}s)"));
            warning.set_visible(true);
        } else {
            warning.set_visible(false);
        }
    }));

    outer
}

/// Spawn a floating "+N" label that rises and fades out.
fn spawn_float(fixed: &Fixed, x: f64, y: f64, text: String) {
    let label = Label::new(None);
    label.set_markup(&format!(
        "<span foreground='#4ade80' weight='bold' size='x-large'>+{}</span>",
        text
    ));
    label.set_can_target(false);
    fixed.put(&label, x - 24.0, y - 24.0);

    let fixed = fixed.clone();
    let frame = Rc::new(Cell::new(0u32));
    glib::timeout_add_local(Duration::from_millis(30), move || {
        let f = frame.get() + 1;
        frame.set(f);
        let progress = (f as f64 / 22.0).min(1.0);
        fixed.move_(&label, x - 24.0, y - 24.0 - 90.0 * progress);
        label.set_opacity((1.0 - progress).max(0.0));
        if f >= 22 {
            fixed.remove(&label);
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

/// Quick squash-and-stretch pulse on the hamster.
fn animate_pulse(area: &DrawingArea, pulse: Rc<Cell<f64>>) {
    let area = area.clone();
    let frame = Rc::new(Cell::new(0u32));
    glib::timeout_add_local(Duration::from_millis(16), move || {
        let f = frame.get() + 1;
        frame.set(f);
        let t = (f as f64 / 12.0).min(1.0);
        pulse.set((1.0 - t).max(0.0));
        area.queue_draw();
        if f >= 12 {
            pulse.set(0.0);
            area.queue_draw();
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}
