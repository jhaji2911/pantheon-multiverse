# Levels

Five chapters of six levels. Each chapter teaches one part of how the world works. Numbers are starting points for `cargo run --example balance` (to be written), not final values.

## Chapter 1: Alive (bodies and food)

| # | Level | World | Win when |
| --- | --- | --- | --- |
| 1 | First breath | Home, spring | You eat 5 times as a Glider |
| 2 | Shadow | Home, one Fang nearby | You survive 1 day as a Glider |
| 3 | The hunt | Home | You catch 3 meals as a Fang |
| 4 | Without eyes | Home at night | You reach the far forest as an Echo |
| 5 | One of many | Home | The Mote swarm reaches 60 |
| 6 | Balance | Home | All five species live through one full year |

## Chapter 2: Climate (heat, light, seasons)

| # | Level | World | Win when |
| --- | --- | --- | --- |
| 7 | Long winter | Extreme seasons | 20 Gliders alive when spring comes |
| 8 | Fever | Heat rising all level | 3 species alive after 1 year |
| 9 | Dim star | Low starlight | 25 Blooms alive |
| 10 | Snow line | Cold world | A herd crosses the mountains |
| 11 | Drought | Dry world | Plant cover above 40% |
| 12 | Thaw | Frozen world | Bring back life without losing a species |

## Chapter 3: Change (genes and evolution)

| # | Level | World | Win when |
| --- | --- | --- | --- |
| 13 | Faster | Many Fangs | Average Glider speed up 15% |
| 14 | Cold blood | World cooling slowly | Average preferred climate down 6°C, no extinction |
| 15 | Small mercies | Little food | Average size down 15% |
| 16 | Wild code | High mutation | Reach generation 12 with 4 species alive |
| 17 | Bottleneck | 6 Echoes left | Echoes reach 40 |
| 18 | Arms race | Fangs and Gliders | Both species speed up 10% |

## Chapter 4: Collapse (disease, extinction, recovery)

| # | Level | World | Win when |
| --- | --- | --- | --- |
| 19 | Outbreak | Crowded, sick herd | No sick creatures, over half the herd alive |
| 20 | Immune | Plague returning | Most of the herd is immune |
| 21 | Too many teeth | 30 Fangs | Fangs between 5 and 12 for a full year |
| 22 | Impact | Meteor on arrival | Total population back above 120 |
| 23 | Last of them | 1 living Mote | 30 Motes |
| 24 | Dead world | Nothing alive | 3 species living for one year |

## Chapter 5: Multiverse (law bending, rifts, timelines)

| # | Level | World | Win when |
| --- | --- | --- | --- |
| 25 | Folded | High space bend | Reach the marked valley |
| 26 | Heavy | Crushing gravity | A large species survives one year |
| 27 | Doorway | Two linked worlds | Move 15 creatures to safety by rift |
| 28 | Two futures | Split timeline | Win in both timelines |
| 29 | Event horizon | Black hole growing | Evacuate all five species |
| 30 | Home again | Home, every law broken | All five species alive for two years |

## Data format

```json
{
  "id": "c2-l1",
  "chapter": 2,
  "order": 7,
  "title": "Long winter",
  "brief": "Winter is coming early. Keep the herd alive until spring.",
  "seed": [0, 0, 0],
  "rngSeed": 70231,
  "startSeason": "autumn",
  "laws": { "tilt": 1.8, "heat": 0.92 },
  "population": { "glider": 30, "fang": 6, "echo": 8, "mote": 30, "bloom": 20 },
  "will": 100,
  "allowed": { "laws": ["heat", "light"], "powers": ["grow"], "inhabit": ["glider", "bloom"] },
  "win": { "all": [
    { "type": "season", "is": "spring" },
    { "type": "population", "species": "glider", "min": 20 }
  ] },
  "lose": { "any": [{ "type": "population", "species": "glider", "max": 4 }] },
  "stars": {
    "two": { "type": "willLeft", "min": 40 },
    "three": { "type": "deaths", "cause": "cold", "max": 0 }
  }
}
```

`rngSeed` makes a level play out the same way every time for the same actions, so a loss is always the player's to fix.

Condition types to build: `population`, `totalPopulation`, `plantCover`, `geneAverage`, `generation`, `season`, `elapsed`, `eaten`, `reached`, `sick`, `immuneShare`, `rescued`, `willLeft`, `deaths`. `deaths` needs the sim to record a cause of death, which the Rust sim already does.

## Level checks

A level ships only when:

- a scripted player can win it, and doing nothing cannot
- it takes 3 to 6 minutes
- three people who have never seen it understand the goal without help
