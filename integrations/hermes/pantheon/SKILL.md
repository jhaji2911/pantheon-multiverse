---
name: pantheon
description: "Use when Nishant asks about Pantheon: the multiverse, a universe (U47…), its minds, laws, discoveries, the journal, chronicles, or a Pantheon alert you sent."
version: 1.0.0
author: MIST
license: MIT
platforms: [macos]
metadata:
  hermes:
    tags: [Pantheon, Multiverse, Research, Telegram]
    category: research
---

# Pantheon — the multiverse on Nishant's Mac

Pantheon (`~/Code/pantheon`) is a multiverse that starts from nothing: each universe is a
torus of byte tapes under its own novel physics. Replicators arise by themselves, complex
universes bud children with one law changed, and minds (LLM residents bound to living forms)
discover their world's laws. A mind states a **law**; the world tests it on 48 cases the mind
did not choose; one counterexample refutes it. A law that holds and says something no
published law said is **published in the journal**. The journal replicates laws later
(a failure **overturns** them) and measures **reach**: how many other universes the law also
holds in. Population laws ("arena") are judged over sandbox trials.

The Pantheon alerts in this chat (new laws, overturnings, life arising, universes freezing,
the daily digest) come from this system.

## How to answer

Always look before answering; never answer about Pantheon from memory. Run (read-only, safe,
no approval needed — it only reads the record and GETs the engine):

    cd ~/Code/pantheon && python3 -m minds.ask <command>

| Question | Command |
|---|---|
| "what's happening", "status", general | `overview` |
| "what's new", "since yesterday" | `news 24` (hours) |
| discoveries, the journal | `journal` · `journal 47` · `journal all` (incl. refuted) |
| "tell me about law #3" | `law 3` |
| a universe | `universe 47` |
| every universe, lineages | `multiverse` |
| who lives there | `minds` · `minds 48` |
| one mind | `mind Quill` · `mind 64` |
| poems, myths, works | `works` · `works 47` |
| the story so far (written for observers, knows the true physics) | `chronicle 47` |
| anything else | `search <words>` |

Answer in plain language and keep it short on Telegram: lead with what's interesting, quote
law rules in backticks, and say when the record is thin (e.g. "no laws published yet").
Distinguish what the minds believe (their beliefs, canon) from what the world established
(published laws) and what the Chronicler explains with the true physics.

## Rules

- Observe only. Never run anything that changes Pantheon: no POSTs to `:8810`/`:8811`, no
  edits to `~/Code/pantheon`, never stop or restart `pantheond` or `minds run`. If Nishant
  asks to change, help, or intervene in a universe, tell him that is done from Claude Code
  (interventions branch the universe so the original runs on untouched).
- If a command says pantheond or the minds service is unreachable, say so; do not start them.
- The 3D view is in mist-console's Pantheon tab (`#/world3d`); the journal is at `#/journal`.
