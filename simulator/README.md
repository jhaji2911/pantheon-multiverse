# Multiverse simulator

A playable 3D multiverse in one HTML file. Separate from the Pantheon engine: here you do intervene.

- An endless field of planets, each a universe with its own gravity, heat, light, mutation rate, seasons and shape of space
- Five species with inherited genes that evolve under selection, plus day and night, weather, seasons and disease
- Become any creature, see through its senses, or shift it into a neighbouring universe
- Meteors, black holes, plagues and rifts, with rewind and split timelines

## Run

    python3 -m http.server 8000 --directory simulator

Then open http://localhost:8000. There is no build step.

Three.js 0.147.0 loads from jsDelivr and the typeface from Google Fonts. Without WebGL or Three.js, the page falls back to a 2D view.

## Controls

- Drag to move; pinch or scroll to zoom
- Two fingers, or Shift-drag, to turn and tilt
- Tap a creature to become it, then hold where you want to go; arrow keys work too
