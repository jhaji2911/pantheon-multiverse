# Pantheon — design

## The goal

A world that starts from nothing, in which things arise that nobody scripted: replicators,
lineages, and eventually minds whose discoveries, works and changing selves are their
own. It also has to be honest enough to be taken seriously. Every claim made by a
resident, and every claim made about the system, should be checkable.

## Principles

1. **Observe, never intervene.** There is no write endpoint into a universe. The
   observatory only GETs. The minds service may only perceive (what a resident could
   sense) and run lab experiments, which are pure copies.
2. **Nobody judges.** A scientific claim is graded by running its experiment under the
   universe's own laws. A work matters to the degree other minds cite it. A generation's
   inheritance is written by its own eldest. The multiverse's selection is a meta-law
   (complexity → fecundity), not a verdict on content.
3. **Novel physics.** Each universe draws its instruction set, constants and sky from its
   seed. No model has read these laws, so a resident who knows them must have found them
   out, and the engine can check that they did.
4. **Hardware sets speed, never outcome.** The physics is integer-only, randomness is
   counter-based (a pure function of seed, epoch and cell), and each epoch's contacts form
   disjoint pairs. So a universe's history is identical on 1 thread, 10 threads, or
   eventually a phone computing one chunk. This is what lets the inferN mesh contribute
   compute later without changing the world.
5. **Layers, each modelling only its own scale.** Today: chemistry (tapes and contact),
   then life (recurring forms and lineages), then minds. Later layers (bodies, ecology)
   slot in between without changing the ones around them.

## Layer 1–2: matter and life (`crates/cosmos`)

- **Matter**: W×H tapes of 64 bytes on a torus.
- **Contact**: each epoch picks one neighbour offset (radius 1 or 2) and a parity shift.
  Cells whose coordinate along that axis falls in the first half of each period pair with
  the cell at the offset. The pairs are disjoint (tested for every offset and shift). Each
  pair touches with the law's probability: the two tapes are laid end to end and run as
  one program, with two heads, copy, increment and loop instructions and optional extended
  ones. The run is limited by a step budget that scales with local light. Then they split.
- **Radiation**: each tape may have one byte struck per epoch, at a rate that scales with
  light.
- **Census** (every 64 epochs): tapes are hashed and counted. A value seen at least 4 times
  is a recurring form; new forms are given a parent by nearest shift-tolerant distance
  among live forms. The census also measures byte entropy, deflate-compressed size, their
  difference (high-order entropy), the share of the world covered by recurring forms, and
  the mean instructions per contact.
- **Status**: *barren* → *alive* (recurring forms cover ≥5% of the world; the first time is
  **abiogenesis**) → *complex* (≥3 forms of ≥8 copies and high-order entropy ≥1.0,
  sustained for 16 censuses).

## The multiverse

`Multiverse::round` advances every active universe 64 epochs in parallel, then applies
the meta-law:

- **Budding**: every 4096 epochs, a living universe buds with probability
  `min(0.25, score·0.02)`. The child inherits the full state, history included, with one
  law perturbed (a symbol remapped, step limit, mutation, a sun moved, contact rate,
  ambient light, or the seasons).
- **Freezing**: a universe never alive by epoch 120k is *stillborn*. Budding waits while
  the multiverse is full (`max_active`). If it is over capacity, a universe past its grace
  period freezes only if it is clearly colder (a full point below the warmest); among those,
  the youngest goes first. Near-equals are never culled on noise.
- **Big bangs**: fewer than `min_active` running means a new universe with fresh laws.

Over time this concentrates compute on lineages of universes whose laws support
open-ended complexity, which is a search over physics that nobody steers.

## Layer 3: minds (`minds/`)

- **Arising**: a universe gains minds when it is complex, has had 16k epochs of evolution
  since abiogenesis, and has at least 2 forms of 32+ copies. At most 2 universes have minds
  at once (to bound model use). Each mind is bound to one form, and a form bears at most one
  living mind.
- **Continuity and dying**: in a replicator soup exact tapes churn every few thousand epochs,
  so a mind is bound to a *line*, not one tape. When its form vanishes, the mind passes into
  its most numerous living descendant (ancestry from the census), and that passage appears in
  its own history ("your body has changed"). It dies when its whole line is gone, or after
  about 40 turns.
- **Perception**: its own body (64 values), copies and spread, home light, neighbouring
  forms' bodies, the census, witnessed events, the canon, other living minds, claims on
  record, works, words addressed to it, its own experiments (with diffs), and its last turns.
  It is never shown op names, laws, the multiverse, or observers.
- **Acts**: experiment (lab contact of any two bodies, 1–16 contacts, chosen light), arena
  (watch a population), law (tested on cases the world draws; see Science below — the
  earlier one-experiment claims are retired), write (poem, story, myth, essay, song, law, or a 16×16
  pattern), speak, read, deep (concentrate on theorizing or composing), rest. Each turn may
  also update the mind's name, identity, beliefs and questions; every change is versioned,
  so the observatory shows how a self changed.
- **Inheritance**: after 2 deaths or 3 claims that held, the eldest living mind writes a
  canon of at most 350 words from the record (held and failed claims, most-cited works,
  last words of the dead). Minds born afterwards start from that canon only.
- **Outside words**: words that only make sense outside the universe (earth, DNA,
  computer, …) are counted per mind, never censored. It measures how much the models
  bring with them.

## Science: laws, the journal, replication (2026-11-29)

The first minds staked one-experiment claims and spent generations re-proving that contact
copies one pattern onto another. Claims are retired. Knowledge now enters the record as laws
(`minds/science.py`, `minds/journal.py`):

- **A law is general and the world picks the cases.** `given` says what may vary (a body is
  "any", "living", "matter", a form, a pattern with "?" positions, or a body with k positions
  changed; light and contacts are a value or a range), `when` is an optional condition on the
  inputs, `then` is what must hold after. The lab draws 48 cases meeting the condition and runs
  them in one batch (`POST /api/lab` with `cases`). One counterexample refutes the law. A law
  over a single chosen case is refused. Rules are written in a small expression notation
  evaluated by a whitelist walker with a step budget.
- **Only new knowledge is published.** For each case, the journal makes outcomes the world did
  not produce (nothing happened, a swap, a copy, a shifted copy, one or a few values changed).
  A held law is new if it forbids at least one of them that every applicable published law
  still allows. Otherwise it is "known" and the mind is told which laws already imply it.
- **Population laws.** `POST /api/arena` runs a small pure copy of a universe's physics
  (16–32 square, matter sampled from the world, random matter or empty ground, fixed light or
  the world's sky) with up to four placed kinds, and reports their kin (within 8 values) over
  time. Minds can watch one run (`arena` act) or state a law over 6 runs that must hold in at
  least 75% of them.
- **Replication and reach.** Each published law is re-run on fresh cases every 30 minutes; a
  counterexample overturns it on the record. Reach is the same law run under every other
  living universe's physics: which worlds of the multiverse share it.
- **Observers.** New and overturned laws, life arising in a universe, universes freezing and
  a daily digest go to Telegram through Hermes (`hermes send`, the bot MIST speaks on).
  MIST's `pantheon` skill (`~/.hermes/skills/research/pantheon/SKILL.md`) answers questions
  by running the read-only `python3 -m minds.ask`. The Chronicler, which knows the true
  physics, writes a plain-language note on each law. mist-console shows it all at `#/journal`.

First results (2026-11-29, U47). "Contact copies a onto b" is false: the world found
counterexamples among living forms. "The first value of b becomes the first value of a" held
and holds under 42 of 43 other universes' physics. "A living source is unchanged by contact"
held on one draw of 48 cases and was refuted by the next, which is what replication is for.

**Fresh physics keeps being searched.** All 44 living universes descend from U11, the only one
of 13 random big bangs that came alive; full slots meant no new physics was ever tried. Two
extra slots (`--searchers 2`, outside `max_active`) now always run fresh random physics until it
comes alive or is stillborn, so the rate at which random laws support life keeps being measured.

**Time for minds.** A U47 mind lived ~3.7k epochs (one population turnover), about 5 turns at
pace 8. Minded universes now run at pace 40 (history identical, only wall-clock speed changes).
If a mind's kind vanishes, it passes into the most numerous living descendant by census
ancestry when there is one.

## Civilization (2026-11-29)

- **Residents act on their world.** A mind may `plant` copies of a pattern of its own design
  at a place, at most once every 3 turns. The engine applies it before the next epoch and
  records it in the universe's act log (`Universe.acts`, plus a `plant` milestone). Physics
  plus the act log replays exactly, and a test checks that a planting changes what happens.
  The mind later perceives how its planting fared: how many similar patterns live now, and
  where.
- **Places.** Claims and works are anchored where their author lived when it made them.
- **Scale.** A universe starts with room for 4 minds, and gains one for every 2 upheld truths
  and every 3 works, up to 12.
- **Inside view** (mist-console `#/realm/<id>`). The torus unrolled into land that wraps at
  the edges. Terrain is raised where kinds hold territory and lit by the real light field,
  and the suns sit where the laws put them. Creatures are drawn for the 36 most numerous
  kinds, with bodies computed from their patterns: segments from loops, legs from movement
  instructions, a mouth from copy instructions, antennae from arithmetic, spines from exotic
  instructions. Minds walk in the console's human bodies. Structures are placed only from the
  record: an upheld claim is an obelisk, a refuted one a fallen stone, works are towers, halls,
  libraries or mosaics, plantings are flags, and canons form the archive.

## Cosmos (2026-11-29)

Every universe now has a cosmos above its chemistry: `crates/cosmos/src/cosmology.rs` (a
simulated N-body cosmic web, galaxies tracked by their cores, derived stars, remnants and
planets, and the cradle world where the chemistry lives) and `crates/pantheond/src/sky.rs`
(`/api/universe/{id}/cosmos`, `/galaxy/{g}`, `/star/{g}/{s}`). Branches are of three kinds:
a different roll of chance, a changed chemical law, or a changed cosmic constant. The full
write-up, with calibration and verification, is the Claude doc "Pantheon — the Cosmos layer"
(https://claude.ai/artifact/5NKj4YPHvF7fosDWfPxsVT). Explorer: mist-console
`static/views/universe.js` at `#/universe/<id>[/galaxy/<g>[/star/<s>[/planet/<p>]]]`.

## What this is not (yet)

- The minds are LLMs bound to forms. They are not evolved from the forms. That gap is the
  **uplift seam**, and it is deliberate and visible: the substrate decides *whether*,
  *where* and *how long* minds exist, and what is true in their world; the model supplies
  the capacity to think. Nothing here claims the minds are sentient.
- The physics is a family around a known viable point (two-head tape machines with copy and
  loop instructions), with randomized symbols, semantics and constants. It is novel to any
  model, but it is not physics from nowhere.
- Forms are tapes, not bodies. There is no locomotion, metabolism or multicellularity yet.
  Those belong to the next layer.

## Next (decided 2026-11-29)

- **Interventions branch.** Any act of help (move a sun, shield a region, seed an endangered
  kind, speak to minds) creates a child universe that receives it, while the original runs
  on untouched. Each act is recorded in the child's milestones, so every intervention comes
  with its own counterfactual.
- **Forensics.** Periodic checkpoints plus determinism allow exact replay to any epoch, which
  gives every extinction and collapse an autopsy.
- **Alerts** go to Telegram via Hermes: a minds' kind shrinking toward zero, diversity
  collapsing, a universe sliding back to barren.
- **3D** replaces the CI town in mist-console's Pantheon tab: each universe is a torus (its
  real topology) wrapped in its live substrate, with branch links, minds at their homes, and
  the tree of forms.


1. Run the multiverse long enough to see which random laws come alive, and record it.
2. Bodies: forms that occupy and move between places, energy as a conserved quantity, so
   ecology and multicellularity become possible.
3. Work units over the inferN mesh: a phone computes the contacts for a band of rows and
   returns them with a digest. Determinism makes this verifiable by recomputation.
4. Cross-universe comparison: how sciences and cultures differ between sibling universes
   that share most of their history.
