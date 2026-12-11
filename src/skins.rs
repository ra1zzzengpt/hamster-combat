//! Skin definitions.
//!
//! Skins are data-only: the artwork lives in `assets/skins/<id>.png`.
//! If a PNG file is missing the game falls back to a procedurally drawn
//! placeholder (rarity-colored hamster) so you can drop in real images later.
//! Rarer skins give a higher multiplier on coins-per-tap.

use crate::state::Rarity;

#[derive(Clone, Copy, Debug)]
pub struct SkinDef {
    pub id: &'static str,
    pub name: &'static str,
    pub rarity: Rarity,
    pub price: f64,
    pub mult: f64,
    pub desc: &'static str,
}

pub const SKINS: &[SkinDef] = &[
    SkinDef {
        id: "classic",
        name: "Classic Hamster",
        rarity: Rarity::Common,
        price: 0.0,
        mult: 1.0,
        desc: "The humble starter hamster.",
    },
    SkinDef {
        id: "sleepy",
        name: "Sleepy Hamster",
        rarity: Rarity::Common,
        price: 500.0,
        mult: 1.1,
        desc: "Cute, but dreams of big profits.",
    },
    SkinDef {
        id: "ninja",
        name: "Ninja Hamster",
        rarity: Rarity::Rare,
        price: 2_500.0,
        mult: 1.5,
        desc: "Strikes fast. Taps faster.",
    },
    SkinDef {
        id: "pirate",
        name: "Pirate Hamster",
        rarity: Rarity::Rare,
        price: 7_000.0,
        mult: 1.7,
        desc: "Sails for golden treasure.",
    },
    SkinDef {
        id: "robot",
        name: "Robo Hamster",
        rarity: Rarity::Epic,
        price: 18_000.0,
        mult: 2.5,
        desc: "100% mechanical efficiency.",
    },
    SkinDef {
        id: "wizard",
        name: "Wizard Hamster",
        rarity: Rarity::Epic,
        price: 35_000.0,
        mult: 3.0,
        desc: "Casts spells of prosperity.",
    },
    SkinDef {
        id: "cyber",
        name: "Cyber Hamster",
        rarity: Rarity::Epic,
        price: 60_000.0,
        mult: 3.5,
        desc: "Plugged into the crypto mainframe.",
    },
    SkinDef {
        id: "golden",
        name: "Golden Hamster",
        rarity: Rarity::Legendary,
        price: 180_000.0,
        mult: 5.0,
        desc: "Forged from pure profit.",
    },
    SkinDef {
        id: "dragon",
        name: "Dragon Hamster",
        rarity: Rarity::Legendary,
        price: 350_000.0,
        mult: 6.5,
        desc: "Breathes fire into your income.",
    },
    SkinDef {
        id: "galaxy",
        name: "Galaxy Hamster",
        rarity: Rarity::Mythic,
        price: 1_200_000.0,
        mult: 10.0,
        desc: "Born in a nebula of riches.",
    },
    SkinDef {
        id: "diamond",
        name: "Diamond Hamster",
        rarity: Rarity::Mythic,
        price: 3_000_000.0,
        mult: 12.0,
        desc: "Unbreakable. Unstoppable.",
    },
    SkinDef {
        id: "god",
        name: "God Hamster",
        rarity: Rarity::Godly,
        price: 12_000_000.0,
        mult: 25.0,
        desc: "All currency is his domain.",
    },
];

/// Look up a skin by id.
pub fn skin_by_id(id: &str) -> &'static SkinDef {
    SKINS.iter().find(|s| s.id == id).unwrap_or(&SKINS[0])
}

/// Absolute path to the artwork for a skin id (may not exist yet).
pub fn skin_image_path(id: &str) -> String {
    format!("{}/assets/skins/{}.png", env!("CARGO_MANIFEST_DIR"), id)
}

/// Whether the skin has real artwork available.
#[allow(dead_code)]
pub fn skin_has_image(id: &str) -> bool {
    std::path::Path::new(&skin_image_path(id)).exists()
}
