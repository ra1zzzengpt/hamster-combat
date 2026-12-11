//! Upgrade shop: click power, max energy, energy regen, autoclicker.

use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Label, Orientation, PolicyType, ScrolledWindow};

use super::{App, card};
use crate::format::fmt_amount;
use crate::state::{self, GameState};

#[derive(Clone, Copy)]
enum Kind {
    Click,
    Energy,
    Regen,
    Auto,
}

impl Kind {
    fn icon(self) -> &'static str {
        match self {
            Kind::Click => "👆",
            Kind::Energy => "⚡",
            Kind::Regen => "🔋",
            Kind::Auto => "🤖",
        }
    }
    fn title(self) -> &'static str {
        match self {
            Kind::Click => "Click Power",
            Kind::Energy => "Max Energy",
            Kind::Regen => "Energy Regen",
            Kind::Auto => "Auto Clicker",
        }
    }
    fn desc(self) -> &'static str {
        match self {
            Kind::Click => "Earn more coins for every tap.",
            Kind::Energy => "Increase your energy pool so you can tap longer.",
            Kind::Regen => "Restore energy faster so you never stop clicking.",
            Kind::Auto => "Earns coins every second, even while you are away.",
        }
    }
    fn level(self, st: &GameState) -> u32 {
        match self {
            Kind::Click => st.click_level,
            Kind::Energy => st.energy_level,
            Kind::Regen => st.regen_level,
            Kind::Auto => st.auto_level,
        }
    }
    fn cost(self, st: &GameState) -> f64 {
        match self {
            Kind::Click => state::click_cost(st.click_level),
            Kind::Energy => state::energy_cost(st.energy_level),
            Kind::Regen => state::regen_cost(st.regen_level),
            Kind::Auto => state::auto_cost(st.auto_level),
        }
    }
    fn current(self, st: &GameState) -> String {
        match self {
            Kind::Click => format!("Per tap: {}", fmt_amount(st.per_tap())),
            Kind::Energy => format!("Max energy: {:.0}", st.max_energy()),
            Kind::Regen => format!("Regen: {:.1}/s", st.regen_per_sec()),
            Kind::Auto => format!("Income: {}/s", fmt_amount(st.auto_per_sec())),
        }
    }
    fn next(self, st: &GameState) -> String {
        match self {
            Kind::Click => format!(
                "Next: {} per tap (+1 base)",
                fmt_amount((st.click_base() + 1.0) * st.skin_mult())
            ),
            Kind::Energy => format!("Next: +{} max energy", state::ENERGY_PER_LEVEL as i64),
            Kind::Regen => format!("Next: +{}/s regen", state::REGEN_PER_LEVEL as i64),
            Kind::Auto => format!("Next: +{}/s income", state::AUTO_PER_LEVEL as i64),
        }
    }
    fn buy(self, st: &mut GameState) -> bool {
        match self {
            Kind::Click => st.buy_click(),
            Kind::Energy => st.buy_energy(),
            Kind::Regen => st.buy_regen(),
            Kind::Auto => st.buy_auto(),
        }
    }
}

pub fn build(app: &Rc<App>) -> GtkBox {
    let outer = GtkBox::new(Orientation::Vertical, 0);

    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);
    content.set_halign(Align::Center);

    let head = Label::new(Some("🛒 Upgrade Shop"));
    head.add_css_class("title");
    head.set_halign(Align::Start);
    let sub = Label::new(Some("Spend HMSTR to boost your hamster empire."));
    sub.add_css_class("subtitle");
    sub.set_halign(Align::Start);

    let list = GtkBox::new(Orientation::Vertical, 12);
    list.set_size_request(400, -1);

    for kind in [Kind::Click, Kind::Energy, Kind::Regen, Kind::Auto] {
        list.append(&upgrade_card(app, kind));
    }

    content.append(&head);
    content.append(&sub);
    content.append(&list);

    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&content));
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    outer.append(&scroll);
    outer
}

fn upgrade_card(app: &Rc<App>, kind: Kind) -> GtkBox {
    let c = card();

    let top = GtkBox::new(Orientation::Horizontal, 8);
    let title = Label::new(Some(&format!("{}  {}", kind.icon(), kind.title())));
    title.add_css_class("card-title");
    title.set_halign(Align::Start);
    title.set_hexpand(true);
    let level = Label::new(None);
    level.add_css_class("subtitle");
    top.append(&title);
    top.append(&level);

    let desc = Label::new(Some(kind.desc()));
    desc.add_css_class("subtitle");
    desc.set_xalign(0.0);
    desc.set_wrap(true);

    let effect = Label::new(None);
    effect.set_xalign(0.0);

    let next = Label::new(None);
    next.add_css_class("subtitle");
    next.set_xalign(0.0);

    let buy = Button::with_label("Upgrade");
    buy.add_css_class("btn-buy");
    buy.set_halign(Align::End);

    c.append(&top);
    c.append(&desc);
    c.append(&effect);
    c.append(&next);
    c.append(&buy);

    // Buy handler.
    let buy_app = Rc::clone(app);
    buy.connect_clicked(move |_| {
        let mut st = buy_app.state.borrow_mut();
        kind.buy(&mut st);
        drop(st);
        buy_app.run_refresh();
    });

    // Refresh handler.
    let refresh_app = Rc::clone(app);
    app.refresh.borrow_mut().push(Rc::new(move || {
        let st = refresh_app.state.borrow();
        let lvl = kind.level(&st);
        let cost = kind.cost(&st);
        level.set_label(&format!("Level {lvl}"));
        effect.set_label(&kind.current(&st));
        next.set_label(&kind.next(&st));
        buy.set_label(&format!("Upgrade — {} HMSTR", fmt_amount(cost)));
        buy.set_sensitive(st.can_afford(cost));
    }));

    c
}
