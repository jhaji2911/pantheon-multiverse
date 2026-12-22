# Working on the game

Level-based ecosystem game for Android, iOS, macOS and Windows. Read `docs/06-roadmap.md` first and work on the earliest unfinished milestone.

## Ground rules

- Everything for the game lives in `game/`. Do not change the Rust engine (`crates/`), `minds/`, `observatory/` or the `gh-pages` branch for game work.
- `../simulator/index.html` is the prototype to port from. Leave it working.
- The simulation (`src/sim`) never imports Three.js, the DOM, Supabase or a native plugin. It must run in Node.
- No `Math.random()`, `Date.now()` or frame time in `src/sim`. Use the seeded generator and the fixed 1/30 s step.
- Levels are data in `src/levels`, not code. A new level should not need a new `if`.
- The game is fully playable offline. The network only syncs.
- Never commit secrets: no signing keys, keystores, service-role keys or `.env`. The Supabase publishable (anon) key may ship in the app because row level security protects the data.
- Every table gets row level security in the same migration that creates it.

## Do not do without asking Nishant

- Submit to a store, start a public test, or push a release tag
- Create or change paid services, prices or in-app purchases
- Run a migration against the live database
- Settle anything listed under "Open decisions" in the roadmap

## Check before saying it works

- `npm test` runs the sim, including the determinism test
- `npm run balance` plays every level headlessly and reports whether it can be won
- For rendering or touch changes, try a real mid-range Android phone. A desktop browser proves little.

These commands arrive with milestone 1.

## Known facts about the prototype

- World: 1280 units square, wraps at the edges. Terrain 512x512, plants 40x40 cells.
- Time: `DAY` = 12 s, `YEAR` = 96 s. `u.year` holds seconds, despite its name.
- Creatures are capped near 330 per world. Neighbour search is O(n^2), so fix that before raising the cap.
- Heritable genes: `m` size, `v` speed, `se` senses, `tp` preferred temperature.
- `restore()` in the prototype rewinds a world from a snapshot. Reuse it for level retry.
