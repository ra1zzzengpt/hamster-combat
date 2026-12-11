//! Crypto market simulation for the exchange screen.

use rand::Rng;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct CryptoDef {
    pub id: &'static str,
    pub name: &'static str,
    pub symbol: &'static str,
    /// Starting price in HMSTR coins.
    pub base_price: f64,
    /// Per-step volatility (fraction of price).
    pub volatility: f64,
    /// Display color (r, g, b).
    pub color: (f64, f64, f64),
}

pub const CRYPTOS: &[CryptoDef] = &[
    CryptoDef {
        id: "btc",
        name: "Bitcoin",
        symbol: "BTC",
        base_price: 48_000.0,
        volatility: 0.028,
        color: (0.96, 0.69, 0.14),
    },
    CryptoDef {
        id: "eth",
        name: "Ethereum",
        symbol: "ETH",
        base_price: 3_100.0,
        volatility: 0.034,
        color: (0.45, 0.55, 0.93),
    },
    CryptoDef {
        id: "ton",
        name: "Toncoin",
        symbol: "TON",
        base_price: 6.4,
        volatility: 0.042,
        color: (0.20, 0.75, 0.85),
    },
    CryptoDef {
        id: "doge",
        name: "Dogecoin",
        symbol: "DOGE",
        base_price: 0.35,
        volatility: 0.055,
        color: (0.85, 0.72, 0.22),
    },
    CryptoDef {
        id: "sol",
        name: "Solana",
        symbol: "SOL",
        base_price: 180.0,
        volatility: 0.048,
        color: (0.25, 0.62, 0.96),
    },
];

pub struct Market {
    pub prices: HashMap<String, f64>,
    pub last: HashMap<String, f64>,
    pub base: HashMap<String, f64>,
    pub volatility: HashMap<String, f64>,
    pub tick: u64,
}

impl Market {
    pub fn new() -> Self {
        let mut prices = HashMap::new();
        let mut base = HashMap::new();
        let mut volatility = HashMap::new();
        let mut last = HashMap::new();
        let mut rng = rand::thread_rng();
        for c in CRYPTOS {
            let p = c.base_price * (1.0 + rng.gen_range(-0.06..0.06));
            prices.insert(c.id.to_string(), p);
            last.insert(c.id.to_string(), p);
            base.insert(c.id.to_string(), c.base_price);
            volatility.insert(c.id.to_string(), c.volatility);
        }
        Market {
            prices,
            last,
            base,
            volatility,
            tick: 0,
        }
    }

    /// One random-walk step. Every step there is a small mean reversion
    /// toward the base price plus random drift and occasional jumps.
    pub fn step(&mut self) {
        let mut rng = rand::thread_rng();
        self.tick += 1;
        for c in CRYPTOS {
            let id = c.id.to_string();
            let old = *self.prices.get(&id).unwrap_or(&c.base_price);
            let vol = self.volatility[&id];
            let base = self.base[&id];
            let drift = rng.gen_range(-1.0..1.0) * vol;
            let revert = (base - old) * 0.008; // pull back toward base
            let jump = if rng.gen_range(0.0..1.0) < 0.02 {
                rng.gen_range(-2.0..2.0) * vol * 3.0
            } else {
                0.0
            };
            let new = (old * (1.0 + drift) + revert + old * jump).max(0.00001);
            self.last.insert(id.clone(), old);
            self.prices.insert(id, new);
        }
    }

    pub fn price(&self, id: &str) -> f64 {
        *self.prices.get(id).unwrap_or(&0.0)
    }

    /// Change since the previous tick, in percent.
    pub fn delta_pct(&self, id: &str) -> f64 {
        let new = self.price(id);
        let old = *self.last.get(id).unwrap_or(&new);
        if old <= 0.0 {
            0.0
        } else {
            (new - old) / old * 100.0
        }
    }
}

impl Default for Market {
    fn default() -> Self {
        Self::new()
    }
}
