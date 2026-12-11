//! Core game state: currency, energy, upgrades, skins, casino and crypto
//! portfolio, plus encrypted save/load.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Constants / tuning
// ---------------------------------------------------------------------------

pub const BASE_MAX_ENERGY: f64 = 500.0;
pub const ENERGY_PER_LEVEL: f64 = 250.0;
pub const BASE_REGEN: f64 = 1.0; // energy per second
pub const REGEN_PER_LEVEL: f64 = 1.0;
pub const AUTO_PER_LEVEL: f64 = 1.0; // coins per second
pub const ENERGY_PER_CLICK: f64 = 1.0;
pub const CLICK_BASE: f64 = 1.0;
/// Autoclicker keeps working for up to this long while the game is closed.
pub const OFFLINE_CAP_SECS: f64 = 8.0 * 3600.0;

// ---------------------------------------------------------------------------
// Rarity
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legendary,
    Mythic,
    Godly,
}

impl Rarity {
    pub fn label(&self) -> &'static str {
        match self {
            Rarity::Common => "Common",
            Rarity::Rare => "Rare",
            Rarity::Epic => "Epic",
            Rarity::Legendary => "Legendary",
            Rarity::Mythic => "Mythic",
            Rarity::Godly => "Godly",
        }
    }
    #[allow(dead_code)]
    pub fn rank(&self) -> u32 {
        *self as u32
    }
    /// (r, g, b) 0..1
    pub fn color(&self) -> (f64, f64, f64) {
        match self {
            Rarity::Common => (0.58, 0.61, 0.66),
            Rarity::Rare => (0.32, 0.54, 0.96),
            Rarity::Epic => (0.62, 0.38, 0.96),
            Rarity::Legendary => (0.96, 0.58, 0.16),
            Rarity::Mythic => (0.92, 0.24, 0.48),
            Rarity::Godly => (0.98, 0.84, 0.26),
        }
    }
    /// CSS class name used for the shop/casino cards.
    pub fn css(&self) -> &'static str {
        match self {
            Rarity::Common => "rar-common",
            Rarity::Rare => "rar-rare",
            Rarity::Epic => "rar-epic",
            Rarity::Legendary => "rar-legendary",
            Rarity::Mythic => "rar-mythic",
            Rarity::Godly => "rar-godly",
        }
    }
}

// ---------------------------------------------------------------------------
// Crypto holdings
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Holding {
    pub amount: f64,
    /// Average purchase price, used to compute profit.
    pub avg_price: f64,
}

// ---------------------------------------------------------------------------
// Game state
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone)]
pub struct GameState {
    pub coins: f64,
    pub total_earned: f64,
    pub total_clicks: u64,
    /// Current energy pool.
    pub energy: f64,
    /// Unix timestamp (seconds) of the last tick / save.
    pub last_seen: f64,
    // Upgrades
    pub click_level: u32,
    pub energy_level: u32,
    pub regen_level: u32,
    pub auto_level: u32,
    // Skins
    pub owned_skins: Vec<String>,
    pub equipped: String,
    // Casino
    pub casino_net: f64,
    pub casino_rolls: u64,
    pub slots_spins: u64,
    // Crypto exchange
    pub portfolio: HashMap<String, Holding>,
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

impl GameState {
    pub fn new() -> Self {
        GameState {
            coins: 0.0,
            total_earned: 0.0,
            total_clicks: 0,
            energy: BASE_MAX_ENERGY,
            last_seen: now_secs(),
            click_level: 0,
            energy_level: 0,
            regen_level: 0,
            auto_level: 0,
            owned_skins: vec!["classic".to_string()],
            equipped: "classic".to_string(),
            casino_net: 0.0,
            casino_rolls: 0,
            slots_spins: 0,
            portfolio: HashMap::new(),
        }
    }

    // ----- derived stats ------------------------------------------------

    pub fn max_energy(&self) -> f64 {
        BASE_MAX_ENERGY + ENERGY_PER_LEVEL * self.energy_level as f64
    }
    pub fn regen_per_sec(&self) -> f64 {
        BASE_REGEN + REGEN_PER_LEVEL * self.regen_level as f64
    }
    pub fn auto_per_sec(&self) -> f64 {
        AUTO_PER_LEVEL * self.auto_level as f64
    }
    pub fn click_base(&self) -> f64 {
        CLICK_BASE + self.click_level as f64
    }
    /// Skin multiplier for the currently equipped skin.
    pub fn skin_mult(&self) -> f64 {
        crate::skins::skin_by_id(&self.equipped).mult
    }
    /// Coins earned per tap (click power * equipped skin multiplier).
    pub fn per_tap(&self) -> f64 {
        self.click_base() * self.skin_mult()
    }
    pub fn owns_skin(&self, id: &str) -> bool {
        self.owned_skins.iter().any(|s| s == id)
    }

    // ----- energy ----------------------------------------------------------

    /// Advance time by `dt` seconds: regenerate energy and earn autoclicker
    /// income. Keeps `last_seen` fresh.
    pub fn tick(&mut self, dt: f64) {
        let dt = dt.max(0.0).min(2.0);
        self.energy = (self.energy + self.regen_per_sec() * dt).min(self.max_energy());
        let auto = self.auto_per_sec() * dt;
        if auto > 0.0 {
            self.add_coins(auto);
        }
        self.last_seen = now_secs();
    }

    /// Called once on load: earn passive autoclicker income for the time the
    /// game was closed (capped) and fully refill energy.
    pub fn apply_offline(&mut self, now: f64) {
        let dt = (now - self.last_seen).max(0.0).min(OFFLINE_CAP_SECS);
        let auto = self.auto_per_sec() * dt;
        if auto > 0.0 {
            self.add_coins(auto);
        }
        self.energy = self.max_energy();
        self.last_seen = now;
    }

    // ----- spending / earning ----------------------------------------------

    pub fn add_coins(&mut self, amount: f64) {
        self.coins += amount;
        self.total_earned += amount.max(0.0);
    }

    pub fn can_afford(&self, cost: f64) -> bool {
        self.coins >= cost
    }

    pub fn try_pay(&mut self, cost: f64) -> bool {
        if self.coins + 1e-9 < cost {
            return false;
        }
        self.coins -= cost;
        true
    }

    /// Attempt a tap. Returns the amount earned (0 if not enough energy).
    pub fn do_tap(&mut self) -> f64 {
        if self.energy < ENERGY_PER_CLICK {
            return 0.0;
        }
        self.energy -= ENERGY_PER_CLICK;
        let gain = self.per_tap();
        self.add_coins(gain);
        self.total_clicks += 1;
        gain
    }

    // ----- upgrades ----------------------------------------------------------

    pub fn buy_click(&mut self) -> bool {
        let cost = click_cost(self.click_level);
        if !self.try_pay(cost) {
            return false;
        }
        self.click_level += 1;
        true
    }
    pub fn buy_energy(&mut self) -> bool {
        let cost = energy_cost(self.energy_level);
        if !self.try_pay(cost) {
            return false;
        }
        self.energy_level += 1;
        self.energy = self.max_energy();
        true
    }
    pub fn buy_regen(&mut self) -> bool {
        let cost = regen_cost(self.regen_level);
        if !self.try_pay(cost) {
            return false;
        }
        self.regen_level += 1;
        true
    }
    pub fn buy_auto(&mut self) -> bool {
        let cost = auto_cost(self.auto_level);
        if !self.try_pay(cost) {
            return false;
        }
        self.auto_level += 1;
        true
    }

    // ----- skins -------------------------------------------------------------

    pub fn buy_skin(&mut self, id: &str) -> bool {
        let def = crate::skins::skin_by_id(id);
        if self.owns_skin(id) {
            return false;
        }
        if !self.try_pay(def.price) {
            return false;
        }
        self.owned_skins.push(id.to_string());
        self.equipped = id.to_string();
        true
    }
}

// ---------------------------------------------------------------------------
// Upgrade cost curves
// ---------------------------------------------------------------------------

pub fn click_cost(level: u32) -> f64 {
    (10.0 * 1.18f64.powf(level as f64)).ceil()
}
pub fn energy_cost(level: u32) -> f64 {
    (20.0 * 1.17f64.powf(level as f64)).ceil()
}
pub fn regen_cost(level: u32) -> f64 {
    (50.0 * 1.19f64.powf(level as f64)).ceil()
}
pub fn auto_cost(level: u32) -> f64 {
    (100.0 * 1.18f64.powf(level as f64)).ceil()
}

// ---------------------------------------------------------------------------
// Encrypted save / load
// ---------------------------------------------------------------------------

/// Stable machine identifier used to bind the save encryption key.
fn machine_id() -> String {
    for path in ["/etc/machine-id", "/var/lib/dbus/machine-id"] {
        if let Ok(id) = std::fs::read_to_string(path) {
            let id = id.trim();
            if !id.is_empty() {
                return id.to_string();
            }
        }
    }
    std::env::var("HOSTNAME").unwrap_or_else(|_| "default-host".into())
}

/// AES-256-GCM key derived from a fixed application pepper plus a stable
/// machine id, so saves are encrypted and bound to this machine.
fn derive_key() -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"hamster-combat-4::save-key::v1::");
    h.update(machine_id().as_bytes());
    h.finalize().into()
}

const MAGIC: &[u8; 4] = b"HC4S";
const VERSION: u8 = 1;

fn data_dir() -> std::path::PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            std::path::PathBuf::from(home).join(".local/share")
        });
    base.join("hamster-combat-4")
}

pub fn save_path() -> std::path::PathBuf {
    data_dir().join("save.bin")
}

pub fn save(state: &GameState) -> Result<(), String> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};
    use rand::Rng;

    let plain = serde_json::to_vec(state).map_err(|e| e.to_string())?;
    let key = derive_key();
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ct = cipher
        .encrypt(nonce, plain.as_ref())
        .map_err(|e| format!("encrypt failed: {e}"))?;

    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let mut out = Vec::with_capacity(4 + 1 + 12 + ct.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);

    let tmp = save_path().with_extension("tmp");
    std::fs::write(&tmp, &out).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, save_path()).map_err(|e| e.to_string())?;
    Ok(())
}

/// Returns `Ok(Some(state))` if a save exists, `Ok(None)` for a fresh start.
/// An unreadable/corrupt save is reported as an error.
pub fn load() -> Result<Option<GameState>, String> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};

    let path = save_path();
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    if bytes.len() < 4 + 1 + 12 {
        return Err("save file too short".into());
    }
    if &bytes[..4] != MAGIC {
        return Err("bad save file magic".into());
    }
    let version = bytes[4];
    if version != VERSION {
        return Err(format!("unsupported save version {version}"));
    }
    let nonce = Nonce::from_slice(&bytes[5..17]);
    let key = derive_key();
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let plain = cipher
        .decrypt(nonce, bytes[17..].as_ref())
        .map_err(|_| "failed to decrypt save (wrong machine or corrupt file)".to_string())?;
    let st: GameState = serde_json::from_slice(&plain).map_err(|e| e.to_string())?;
    Ok(Some(st))
}

pub fn now_secs() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_load_roundtrip_is_encrypted() {
        let dir = std::env::temp_dir().join(format!("hc4-save-test-{}", std::process::id()));
        // SAFETY: single test in this module; scoped env override.
        unsafe {
            std::env::set_var("XDG_DATA_HOME", &dir);
        }

        let mut st = GameState::new();
        st.coins = 12345.5;
        st.click_level = 7;
        st.owned_skins.push("ninja".into());
        st.equipped = "ninja".into();
        st.portfolio.insert(
            "btc".into(),
            Holding {
                amount: 0.5,
                avg_price: 40_000.0,
            },
        );

        save(&st).expect("save should succeed");
        let path = save_path();
        let raw = std::fs::read(&path).expect("save file exists");
        // Plaintext must not leak into the encrypted file.
        assert!(!raw.windows(b"12345.5".len()).any(|w| w == b"12345.5"));

        let loaded = load()
            .expect("load should succeed")
            .expect("save should exist");
        assert!((loaded.coins - 12345.5).abs() < 1e-6);
        assert_eq!(loaded.click_level, 7);
        assert_eq!(loaded.equipped, "ninja");
        assert!((loaded.portfolio["btc"].amount - 0.5).abs() < 1e-9);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tap_spends_energy_and_applies_skin_multiplier() {
        let mut st = GameState::new();
        st.owned_skins.push("ninja".into());
        st.equipped = "ninja".into(); // ×1.5

        let before = st.energy;
        let gain = st.do_tap();
        assert!((gain - 1.5).abs() < 1e-9, "gain was {gain}");
        assert!((before - st.energy - ENERGY_PER_CLICK).abs() < 1e-9);
        assert_eq!(st.total_clicks, 1);
    }

    #[test]
    fn tapping_stops_when_energy_is_empty_and_resumes_after_regen() {
        let mut st = GameState::new();
        st.energy = 0.0;

        assert_eq!(st.do_tap(), 0.0);
        assert_eq!(st.total_clicks, 0);

        st.tick(1.0); // base regen: 1 energy / second
        assert!(st.energy >= ENERGY_PER_CLICK);
        assert!(st.do_tap() > 0.0);
    }

    #[test]
    fn offline_income_is_capped_at_eight_hours() {
        let mut st = GameState::new();
        st.auto_level = 1; // 1 coin / second
        st.last_seen = 0.0;

        st.apply_offline(OFFLINE_CAP_SECS + 10_000.0);
        assert!(
            (st.coins - OFFLINE_CAP_SECS).abs() < 1e-6,
            "coins = {}",
            st.coins
        );
    }

    #[test]
    fn upgrades_cost_coins_and_raise_stats() {
        let mut st = GameState::new();
        st.coins = 10.0;

        assert!(st.buy_click());
        assert_eq!(st.click_level, 1);
        assert_eq!(st.coins, 0.0);
        assert!((st.per_tap() - 2.0).abs() < 1e-9);
        assert!(!st.buy_click(), "second upgrade should be unaffordable");
    }
}
