"""Every tunable in one place. Environment variables override the defaults."""
import os
import pathlib


def _env(name, default, cast=str):
    raw = os.environ.get(name)
    if raw is None or raw == "":
        return default
    if cast is list:
        return [x.strip() for x in raw.split(",") if x.strip()]
    return cast(raw)


ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
DB_PATH = pathlib.Path(_env("PANTHEON_MINDS_DB", str(DATA / "minds.db")))
ENGINE = _env("PANTHEON_ENGINE", "http://127.0.0.1:8810").rstrip("/")
PORT = _env("PANTHEON_MINDS_PORT", 8811, int)

# --- models (OpenCode Go). Free models carry ordinary life; Go-plan models take the work
# that needs depth. Pay-as-you-go balance is never used: every reply must report Go billing
# with zero cost, and Go-plan allowance drawn is capped per day.
OPENCODE_BASE = _env("PANTHEON_OPENCODE_BASE", "https://opencode.ai/zen/go/v1").rstrip("/")
# (iceman-contributor-free and the *-contributor models train on request data; they stay out
# unless named here explicitly.)
FREE_MODELS = _env("PANTHEON_FREE_MODELS", ["beam-free", "hy4-flash-free", "hungerg-free"], list)
# Measured 2026-11-29 on the real theorize prompt (~7k chars). Without a reasoning bound every
# Go-plan model tried (glm-5.3, minimax-m3, mimo-v2.6-pro: 16k tokens; qwen3.8-max: >300s) reasoned
# until it ran out and answered nothing. glm-5.3 with reasoning_effort=low: 62s, ~7k tokens, a valid
# claim, 0.010 allowance. (deepseek-v4-pro and kimi-k3 cost 0.07-0.39 per call and are left out.)
DEEP_MODELS = _env("PANTHEON_DEEP_MODELS", ["glm-5.3", "minimax-m3"], list)
DEEP_REASONING_EFFORT = _env("PANTHEON_DEEP_EFFORT", "low")
DEEP_DAILY_CALLS = _env("PANTHEON_DEEP_DAILY_CALLS", 60, int)
DEEP_DAILY_ALLOWANCE = _env("PANTHEON_DEEP_DAILY_ALLOWANCE", 0.75, float)  # plan allowance units ($), all deep work

# --- when minds arise (no one grants them: the universe's own state decides)
MAX_MINDED_UNIVERSES = _env("PANTHEON_MAX_MINDED", 2, int)
UPLIFT_MIN_FORMS = _env("PANTHEON_UPLIFT_MIN_FORMS", 2, int)    # forms with >= MIND_FORM_MIN copies
MIND_FORM_MIN = _env("PANTHEON_MIND_FORM_MIN", 32, int)         # copies a form needs to bear a mind
MINDS_PER_UNIVERSE = _env("PANTHEON_MINDS_PER_UNIVERSE", 4, int)   # to begin with
MINDS_MAX = _env("PANTHEON_MINDS_MAX", 12, int)                    # +1 per 2 held claims, +1 per 3 works
PLANT_EVERY_TURNS = _env("PANTHEON_PLANT_EVERY", 3, int)          # a mind may plant at most once per N turns
# A whole population can turn over in ~4k epochs, about one mind-turn at full speed. Minded
# universes run this many times slower (history is identical; only wall-clock speed changes).
# At 8 a U47 mind lived ~3.7k epochs = 5 turns (measured 2026-11-29), too few to do science;
# at 40 a lineage's span holds ~25 turns.
MINDED_PACE = _env("PANTHEON_MINDED_PACE", 40, int)
UPLIFT_AFTER_LIFE = _env("PANTHEON_UPLIFT_AFTER_LIFE", 16_384, int)  # epochs of evolution since abiogenesis

# --- how they live
LIFESPAN_TURNS = _env("PANTHEON_LIFESPAN", 40, int)
TURN_GAP_SECONDS = _env("PANTHEON_TURN_GAP", 30.0, float)       # least time between one mind's turns
CONCURRENCY = _env("PANTHEON_CONCURRENCY", 5, int)              # minds thinking at once
CANON_AFTER_DEATHS = _env("PANTHEON_CANON_AFTER_DEATHS", 2, int)
CANON_AFTER_HELD = _env("PANTHEON_CANON_AFTER_HELD", 3, int)
CANON_MIN_TURNS = _env("PANTHEON_CANON_MIN_TURNS", 20, int)     # lived turns in the universe between canons
# The Chronicler (observers only): first chronicle after a few turns, then at most every
# CHRONICLE_EVERY_SECONDS once CHRONICLE_AFTER_TURNS more turns have been lived. Free models.
CHRONICLE_FIRST_TURNS = _env("PANTHEON_CHRONICLE_FIRST", 4, int)
CHRONICLE_AFTER_TURNS = _env("PANTHEON_CHRONICLE_AFTER", 6, int)
CHRONICLE_EVERY_SECONDS = _env("PANTHEON_CHRONICLE_EVERY", 1200, int)
# free models failed the long chronicle prompt (2026-11-29); glm-5.3 wrote it well (~0.01 each)
CHRONICLE_DAILY_CALLS = _env("PANTHEON_CHRONICLE_DAILY_CALLS", 24, int)
LIVE_MAX_TOKENS = 8000      # reasoning counts against this; free models cost nothing more
DEEP_MAX_TOKENS = 14000
DEEP_ATTEMPTS = 2           # deep models tried per thought before falling back to free

# Words that only make sense from outside this world. Counted, never censored: the count
# is how observers measure what the models bring in with them.
OUTSIDE_WORDS = [
    "earth", "human", "humanity", "dna", "rna", "protein", "gene", "genome", "brainfuck",
    "turing", "computer", "python", "internet", "atom", "molecule", "bacteria", "newton",
    "einstein", "darwin", "byte", "cpu", "software", "algorithm", "pantheon",
]
