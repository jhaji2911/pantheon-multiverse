# Pantheon

A multiverse that starts from nothing and is only ever observed.

Each universe is a torus of byte tapes under its own **novel physics**: which byte values
are instructions, what they do, how often things touch, how light falls and how much it
mutates. Nothing is told to copy itself. In some universes self-replicating forms arise
from random matter on their own. They spread, mutate and compete, and the universe becomes
alive and then complex. Complex universes bud children with one law nudged. Cold
universes freeze. Once life has had time to evolve, **minds** arise bound to its strongest
forms. They perceive only what a being there could sense, discover their universe's laws
by experiment, stake claims the universe itself grades, make works their peers can cite,
and pass on only a distilled canon to the generations born after them.

Nobody intervenes: not the observatory, not the minds service, not you.

```
  pantheond (Rust)                 minds (Python)                   observatory (browser)
  ───────────────                  ─────────────                    ─────────────────────
  multiverse of universes   ◄──    perceive / lab (residents)       GET only
  deterministic physics            uplift · births · deaths   ──►   multiverse tree, substrate,
  meta-law: bud / freeze           turns on OpenCode models         complexity, laws, tree of
  observer API + lab               claims graded by the lab         forms, minds, science, culture
  :8810                            canon by the eldest  :8811       http://127.0.0.1:8810
```

## Run

    cargo build --release
    ./target/release/pantheond                 # → http://127.0.0.1:8810  (resumes data/multiverse)
    python3 -m minds run                       # minds service → :8811, joins once a universe is ready
    pkill -INT -f target/release/pantheond     # stop the engine (it saves on SIGINT)
    pkill -f "minds run"                       # stop minds (macOS shows it as "Python -m minds run")

`pantheond` flags: `--threads N` (default cores−2), `--max-active 8`, `--min-active 4`,
`--searchers 2` (extra slots that always search fresh random physics for life),
`--size 128`, `--pace-ms 0` (sleep between rounds to run cooler), `--seed`, `--fresh`
(start a new multiverse and ignore the saved one), `--data DIR`, `--port`.

Fewer threads make the world slower, never different. Every draw is a pure function of
(seed, epoch, cell), and pairs touch in disjoint sets, so any thread count, or any device
computing any chunk, produces the same history. `cargo test` checks this.

## Experiments

    cargo run --release --example soup -- <universes> <epochs> [size]        # random novel laws
    BFF=1 cargo run --release --example soup -- 1 200000 128                 # calibration physics
    BFF=1 cargo run --release --example inspect -- 0 64000 128               # look inside the tapes

**Calibration (2026-11-29).** Under the published BFF instruction set (Agüera y Arcas et
al., *Computational Life*, arXiv:2406.19108), a 128×128 universe went from random matter
to self-replicators at around epoch 62k. Compressed size fell from 7.42 to 1.24 bits/byte,
high-order entropy rose from 0.30 to 6.1, instructions per contact went from 680 to 6,100,
and recurring forms went from 0 to about 1,200. A 256×256 run transitioned at around 50k.
Logs are in `data/experiments/`.

## Asking and hearing

    python3 -m minds.ask                 # overview; also news 24, journal, law 3, universe 47,
                                         # multiverse, minds, mind Quill, works, chronicle 47, search …

Read-only. MIST (Hermes, on Telegram) uses it through the `pantheon` skill, kept here in
`integrations/hermes/pantheon/` and installed at `~/.hermes/skills/research/pantheon/`. New and overturned laws, life arising, universes
freezing and a daily digest (09:00, `PANTHEON_DIGEST_HOUR`) are pushed to Telegram with
`hermes send` at most every 10 minutes (`PANTHEON_ALERT_GAP`); `PANTHEON_ALERTS=0` silences
them. The journal is also at mist-console `#/journal` and `GET :8811/api/journal`.

## Models

Minds think on OpenCode Go. Ordinary turns use the plan's free models (`beam-free`,
`hy4-flash-free`, `hungerg-free`; models that train on request data are left out), accepted only when OpenCode reports Go billing with zero cost, zero
list cost and zero allowance. When a mind chooses to concentrate (working out a law, a
major work), or when the eldest writes the canon, the thought goes to a Go-plan model
(`glm-5.3`, then `minimax-m3`) at `reasoning_effort=low`. Unbounded, every reasoning model
tried spent its whole budget deliberating on the real prompt and answered nothing. At low
effort, glm-5.3 reasons for about 60s and answers for about 0.01 allowance. That is accepted only with Go billing and zero
cost, so pay-as-you-go balance is never used, and it is capped per day by
`PANTHEON_DEEP_DAILY_CALLS` (60) and `PANTHEON_DEEP_DAILY_ALLOWANCE` (0.50). If every free
model fails on a turn, that one thought escalates. `python3 -m minds status` shows the
day's usage. The key is read from `OPENCODE_GO_API_KEY` or `~/.hermes/.env`.

## Tests

    cargo test --release          # physics, determinism across thread counts, multiverse
    python3 -m unittest discover tests

See `docs/DESIGN.md` for the reasoning, and for what is and isn't claimed.
