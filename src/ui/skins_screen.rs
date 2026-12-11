//! Skin collection: browse, buy and equip hamster skins.
//!
//! Artwork is loaded from `assets/skins/<id>.png`. When the file is missing a
//! placeholder hamster is drawn, so skins can be added incrementally.

use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DrawingArea, FlowBox, Label, Orientation, PolicyType,
    ScrolledWindow, SelectionMode,
};

use super::{App, card};
use crate::format::fmt_amount;
use crate::skins::{SKINS, SkinDef, skin_by_id};

pub fn build(app: &Rc<App>) -> GtkBox {
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(18);
    root.set_margin_bottom(18);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let head = Label::new(Some("🎭 Hamster Skins"));
    head.add_css_class("title");
    head.set_halign(Align::Start);

    let sub = Label::new(Some(
        "Rarer hamsters earn more coins per tap. Drop PNGs into assets/skins/<id>.png to add artwork.",
    ));
    sub.add_css_class("subtitle");
    sub.set_halign(Align::Start);
    sub.set_wrap(true);

    let flow = FlowBox::new();
    flow.set_max_children_per_line(4);
    flow.set_min_children_per_line(1);
    flow.set_selection_mode(SelectionMode::None);
    flow.set_row_spacing(12);
    flow.set_column_spacing(12);
    flow.set_homogeneous(true);
    flow.set_valign(Align::Start);

    for def in SKINS {
        flow.insert(&skin_card(app, def), -1);
    }

    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&flow));
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);

    root.append(&head);
    root.append(&sub);
    root.append(&scroll);
    root
}

fn skin_card(app: &Rc<App>, def: &'static SkinDef) -> GtkBox {
    let c = card();
    c.set_size_request(200, -1);

    let area = DrawingArea::new();
    area.set_size_request(150, 140);
    area.set_halign(Align::Center);
    let id_for_draw = def.id.to_string();
    area.set_draw_func(move |_, cr, w, h| {
        super::draw_skin(cr, w as f64, h as f64, &id_for_draw);
    });

    let name = Label::new(Some(def.name));
    name.add_css_class("card-title");
    name.set_halign(Align::Center);

    let rarity = Label::new(Some(def.rarity.label()));
    rarity.add_css_class(def.rarity.css());
    rarity.set_halign(Align::Center);

    let mult = Label::new(None);
    mult.set_halign(Align::Center);
    mult.set_markup(&format!(
        "<span foreground='#4ade80' weight='bold'>×{:.2} per tap</span>",
        def.mult
    ));

    let desc = Label::new(Some(def.desc));
    desc.add_css_class("subtitle");
    desc.set_wrap(true);
    desc.set_justify(gtk4::Justification::Center);
    desc.set_halign(Align::Center);

    let status = Label::new(None);
    status.add_css_class("subtitle");
    status.set_halign(Align::Center);

    let action = Button::with_label("Buy");
    action.add_css_class("btn-buy");
    action.set_halign(Align::Center);

    c.append(&area);
    c.append(&name);
    c.append(&rarity);
    c.append(&mult);
    c.append(&desc);
    c.append(&status);
    c.append(&action);

    // Action: buy or equip.
    let act_app = Rc::clone(app);
    let id = def.id.to_string();
    action.connect_clicked(move |_| {
        let mut st = act_app.state.borrow_mut();
        if st.owns_skin(&id) {
            st.equipped = id.clone();
        } else {
            st.buy_skin(&id);
        }
        drop(st);
        act_app.run_refresh();
    });

    // Refresh state.
    let refresh_app = Rc::clone(app);
    let refresh_id = def.id.to_string();
    let price = def.price;
    app.refresh.borrow_mut().push(Rc::new(move || {
        let st = refresh_app.state.borrow();
        let owned = st.owns_skin(&refresh_id);
        let equipped = st.equipped == refresh_id;
        if equipped {
            status.set_label("Currently equipped");
            action.set_label("Equipped");
            action.set_sensitive(false);
        } else if owned {
            status.set_label("Owned");
            action.set_label("Equip");
            action.set_sensitive(true);
        } else if price <= 0.0 {
            status.set_label("Free");
            action.set_label("Claim");
            action.set_sensitive(true);
        } else {
            status.set_label(&format!("Price: {} HMSTR", fmt_amount(price)));
            action.set_label("Buy");
            action.set_sensitive(st.can_afford(price));
        }
    }));

    // Silence unused import warning in some builds.
    let _ = skin_by_id;
    c
}
