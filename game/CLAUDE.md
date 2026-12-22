# Working on the game

Level-based ecosystem game for Android, iOS, macOS and Windows. Read `docs/06-roadmap.md` first and work on the earliest unfinished milestone.

## Ground rules

- Everything for the game lives in `game/`. Do not change the Rust engine (`crates/`), `minds/`, `observatory/` or the `gh-pages` branch for game work.
- `../simulator/index.html` is the prototype to port from. Leave it working.
- Game rules live in `rust/sim`. It never depends on Godot, the clock, files or the network.
- No randomness in `sim` except the world's own `Rng`, and no `f32` trig methods: use `libm` so every platform agrees.
- `rust/bridge` only translates. If you are writing a rule there, it belongs in `sim`.
- `rust/sim/src/multiverse.rs` is the multiverse. Building land takes tens of milliseconds, so always do it off the main thread.
- New sounds go in `tools/make_audio.py`, new moments in `godot/scripts/feel.gd`. Every sound needs to respect the Sound switch, every buzz the Haptics switch.
- `ground.gdshader` and `sim::terrain::paint` draw the same biomes. Change them together.
- Levels are data, not code. A new level should not need a new `if`.
- The game is fully playable offline. The network only syncs.
- Never commit secrets: no signing keys, keystores, service-role keys or `.env`. The Supabase publishable (anon) key may ship in the app because row level security protects the data.
- Every table gets row level security in the same migration that creates it.

## Do not do without asking Nishant

- Submit to a store, start a public test, or push a release tag
- Create or change paid services, prices or in-app purchases
- Run a migration against the live database
- Settle anything listed under "Open decisions" in the roadmap

## Commands

Godot 4.7.2 and a stable Rust toolchain.

```sh
cd game/rust && cargo test --release                       # sim rules and determinism
cargo run --release --example bench                        # step time as worlds fill
python3 ../tools/make_audio.py                             # remake the sounds (numpy, ffmpeg)
cargo build --release && cp target/release/libbridge.so ../godot/bin/   # .dll or .dylib elsewhere
godot --path ../godot                                      # play
godot --path ../godot -- --shots                           # drive by touch, save pictures to user://
```

Pushing to `game` builds an Android APK: see `.github/workflows/game-android.yml`. For rendering or touch changes, try a real mid-range Android phone. A desktop proves little.

## Known facts about the web prototype

- World: 1280 units square, wraps at the edges. Terrain 512x512, plants 40x40 cells.
- Time: `DAY` = 12 s, `YEAR` = 96 s. `u.year` holds seconds, despite its name.
- Heritable genes: `m` size, `v` speed, `se` senses, `tp` preferred temperature.
- `restore()` in the prototype rewinds a world from a snapshot. Reuse it for level retry.
