# Architecture

## Decision

**Godot 4.7 draws the game. Rust runs the living world.** One project exports to Android, iOS, macOS and Windows.

| Option | For | Against |
| --- | --- | --- |
| **Godot + Rust sim** (chosen) | Native graphics, free with no royalties, sim can also run on a server | Rust bindings call their mobile support experimental |
| Web core in Capacitor | Reuses the prototype | Runs inside a WebView, which limits a 3D world with many creatures |
| Unity | Most mature mobile tooling | C#, licence terms, larger builds |

Decided 22 December 2026, replacing Capacitor and Tauri. If the bindings fail on a phone, keep `sim` as it is and replace only `bridge` with a small C++ GDExtension.

## Layout

```
game/
  rust/
    sim/        the living world: no engine, no clock, no I/O
    bridge/     hands the sim to Godot and fills draw buffers
  godot/
    main.tscn
    scripts/    main (camera, light, touch), hud, shapes (meshes), bench (stress test)
    shaders/    ground, life (creatures and plants), water, sky, bend (curved space)
    bin/        built libraries, not in git
  supabase/     migrations
  docs/
```

Next to arrive: `rust/sim/src/level.rs` for conditions, and `levels/` for level JSON.

## How drawing stays cheap

- Each species is one MultiMesh. Rust writes every transform into one buffer a frame, so 1,000 creatures cost about five draw calls plus shadows.
- Legs, wings and tails move in the vertex shader. There are no skeletons.
- The ground shader works out biomes from height, rainfall and temperature, so seasons cost nothing on the processor.
- The renderer is Godot's Compatibility mode (OpenGL ES 3), which suits the widest range of phones.
- The sim steps 30 times a second. Drawing blends between steps, so it is smooth at any frame rate.

## The multiverse

`sim::multiverse` holds it. A place is three whole numbers. Its hash fixes the name, laws, land and colours, so an endless multiverse needs no storage. `Laws::of` uses smooth noise, so neighbours are alike.

- Opening a universe builds it on another thread, then `wake` adds it.
- Up to six stay awake. The one you are in steps at full speed, the others take turns. The one left longest ago is dropped when a seventh opens.
- `shift` moves your body and up to eight nearby kin. `split` copies a universe, and both copies go on.
- Awake universes are lost when the app closes. Saving comes with local saves in milestone 2.

## Sound and touch

- `tools/make_audio.py` makes every sound from maths, so there is nothing to license. Loops are built in a circle and join without a click.
- `scripts/feel.gd` plays them. Loops follow the world: sun, rain, nearby water, how much is alive. Gravity shifts the pitch.
- Haptics share the same file, so each event has one sound and one buzz. The heartbeat follows `World::danger`.

## Measured

On the cloud build machine, one core, release build:

| World | Creatures | One sim step |
| --- | --- | --- |
| Normal size | about 260 | 0.09 ms |
| Four times the area | about 550 | 0.2 ms |
| Four times the area, crowded | 3,400 to 3,800 | 2.0 ms |

A step has 33 ms to spend. Phone numbers are still needed: that is what milestone 1 is for.

## Determinism

The sim uses only its own seeded generator and `libm`, so the same seed and inputs give the same world. A test checks this. Floating point should also agree between processors, but that is not tested yet. Test it before relying on server replays.

## Saves

- Local first: progress is written on the device at once, then queued for sync.
- A save has a `version`. Loading an old one runs migrations in order.
- Sync merges by keeping the best result for each level, so two devices never erase each other's stars.
- A half-played level is saved on the device only.

## Quality

Still to build: a quality setting that lowers render scale and turns shadows off on weak phones. Decide the steps from milestone 1 results.
