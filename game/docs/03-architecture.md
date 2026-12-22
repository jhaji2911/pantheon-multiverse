# Architecture

## Decision

One TypeScript and Three.js game, wrapped by **Capacitor** for Android and iOS and by **Tauri 2** for macOS and Windows.

| Option | For | Against |
| --- | --- | --- |
| **Web core + Capacitor + Tauri** (chosen) | Reuses the working prototype, one codebase, web demo stays free | WebView graphics are slower than native |
| Godot 4 | Native speed, exports to all four | Full rewrite of the sim, renderer and interface |
| Unity | Most mature mobile tooling | Full rewrite, licence terms to follow |
| Tauri 2 for all four | One wrapper, Rust | Fewer ready-made mobile plugins for purchases and sign-in |

**The risk is speed on cheap Android phones.** Milestone 1 tests it before anything else is built. If the target below is missed after tuning, switch to Godot 4 while the cost is still small. The sim, level data and backend design all carry over.

Target: 30 fps steady on a mid-range Android phone with 250 creatures, and no thermal slowdown in 15 minutes.

## Layout

```
game/
  src/
    sim/        pure simulation, runs in Node, seeded
    levels/     level JSON, loader, win and lose checks
    render/     Three.js scene, creatures, terrain, quality tiers
    ui/         menus, HUD, level select, results
    input/      touch, mouse, keyboard
    platform/   storage, haptics, sign-in, purchases (one interface, per-platform code)
    sync/       Supabase client and offline queue
  android/      Capacitor project
  ios/          Capacitor project
  src-tauri/    desktop shell
  supabase/     migrations
  docs/
```

## Porting the prototype

1. Move the block between `/*SIM*/` and `/*END*/` into `src/sim`, typed.
2. Replace every `Math.random()` there with a seeded generator held on the world. This gives fair levels and replays.
3. Replace the O(n^2) neighbour search with a spatial grid.
4. Run the sim in a Web Worker so slow frames do not slow the world.
5. Split `make3D()` into terrain, flora, creatures, sky and effects.
6. Bundle Three.js and the font. Nothing loads from a CDN, so the game works offline.

The prototype uses Three.js 0.147 and its older colour handling. Port on 0.147 first, then upgrade as its own change, because lighting and colours will shift.

## Saves

- Local first: progress is written on the device at once, then queued for sync.
- A save has a `version`. Loading an old one runs migrations in order.
- Sync merges by keeping the best result for each level, so two devices never erase each other's stars.
- A half-played level is saved on the device only.

## Quality tiers

| Tier | Pixel ratio | Shadows | Grass |
| --- | --- | --- | --- |
| High | up to 2 | yes | yes |
| Medium | 1.25 | yes | yes |
| Low | 1 | no | no |

The prototype already steps down when frames are slow. Add a manual setting and remember it.
