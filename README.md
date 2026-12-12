# Hamster Combat 4

A desktop prototype of an idle / clicker game built with **Rust + GTK4**.

Tap the hamster, spend energy, buy upgrades, collect rare skins, gamble in the
casino and trade crypto on the exchange. The whole interface is in English.

## Features

- **Tap the hamster** to earn `HMSTR` coins.
- **Energy system** (like the real HAMSTER COMBAT): every tap costs 1 energy.
  When energy reaches 0 you cannot tap until it regenerates.
- **Upgrade shop**
  - Click Power — more coins per tap.
  - Max Energy — larger energy pool.
  - Energy Regen — faster energy recovery.
  - Auto Clicker — passive coins per second, including offline income (capped
    at 8 hours).
- **Skins** — 12 skins across rarity tiers. Rarer hamsters multiply coins per
  tap (up to ×25). Buy and equip them from the Skins tab.
- **Casino**
  - Animated roulette wheel with Red/Black/Odd/Even/Low/High and straight
    number bets.
  - Animated slot reels with a payout table.
- **Exchange** — buy/sell Bitcoin, Ethereum, Toncoin, Dogecoin and Solana with
  HMSTR. Prices update every second; the selected coin gets a live chart with
  high/low markers, and every coin has its own sparkline. Sell at the right
  time to profit.
- **Encrypted saves** — AES-256-GCM, stored in
  `$XDG_DATA_HOME/hamster-combat-4/save.bin` (usually
  `~/.local/share/hamster-combat-4/save.bin`). The key is derived from a fixed
  pepper plus `/etc/machine-id`, so a save is bound to this machine.

## Run

```bash
cargo run
```

Requires GTK4 development libraries and a working display server.

## Adding skin artwork

Skins are defined in `src/skins.rs`. The game looks for artwork at:

```
assets/skins/<skin-id>.png
```

If the file is missing, a procedurally drawn placeholder hamster is shown, so
you can add images one by one at any time. Recommended: square PNG (512×512)
with a transparent background.

Expected files:

```
classic.png   sleepy.png   ninja.png    pirate.png
robot.png     wizard.png   cyber.png    golden.png
dragon.png    galaxy.png   diamond.png  god.png
```

See `assets/skins/README.md` for the rarity / multiplier table.
