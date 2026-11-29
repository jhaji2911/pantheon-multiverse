"""The Chronicler: explains to observers, in plain language, what a universe's minds did and
what their discoveries mean.

It is an observer's instrument, never a resident's: it sees the universe's true laws so it
can say whether a claim or law captured them, and nothing it writes is ever shown to a mind. It
grades nothing that matters inside the world. A claim held or failed because the universe
ran the experiment; the Chronicler only translates that for people.
"""
from __future__ import annotations

import json
import time

from . import config
from .life import diff, listing
from .llm import json_object

SYSTEM = """You are the Chronicler of a simulated universe, writing for human observers who are \
curious and intelligent but not specialists. You know this universe's true physics; the minds living \
in it do not, and are trying to discover it by experiment. Explain concretely, with names and numbers, \
what has happened and what the minds have actually found. Never invent events. Do not use the words \
"tape", "byte", "opcode" or "program counter" for the observers; say "pattern", "value", "instruction". \
Reply with exactly one JSON object."""

TASK = """THE TRUE PHYSICS OF UNIVERSE %(uid)d (hidden from its minds)
Matter: every pattern is %(len)d values (0-255). When two patterns touch they are laid end to end, \
first then second, and run once as a single sequence of instructions, left to right, with a read \
position and a write position that both start at %(heads)s. Values that are instructions do something; \
every other value does nothing. The value %(null)d counts as "empty" for loops. One contact runs at most \
%(steps)d instructions in full light (less in shade). Instructions:
%(symbols)s

HISTORY OF THE UNIVERSE: %(milestones)s

THE MINDS:
%(minds)s

THEIR LAWS (each stated over cases the universe drew itself; "published" = held and was new; "known" = \
held but already implied; "refuted" = a counterexample was found; "overturned" = failed a later replication):
%(laws)s

THEIR EARLIER SINGLE CLAIMS (one experiment each):
%(claims)s

RECENT EXPERIMENTS:
%(experiments)s

WHAT THEY MADE:
%(works)s

WHAT EACH GENERATION PASSED ON: %(canon)s

Write a JSON object:
{"story": "the story so far, 120-300 words, plain language: who lives here, what they set out to learn, \
what they tried, what they found, what they got wrong, and what they made",
 "claims": [{"id": <claim id>, "meaning": "what this claim says, in one plain sentence",
             "accuracy": "correct" | "partly" | "wrong",
             "why": "one or two sentences comparing it with the true physics above: which instructions \
or rules it actually reflects, or why it held only by coincidence"}],
 "laws": [{"id": <law id>, "meaning": "what this law says, in one plain sentence",
           "accuracy": "correct" | "partly" | "wrong",
           "why": "one or two sentences against the true physics: which instructions make it true (or what the \
counterexample shows), and whether it is a deep regularity or a shallow one"}]}
Include every claim and every law listed above."""


def _symbols(laws):
    return "\n".join("  %s (values %s): %s" % (s["op"], ", ".join(map(str, s["bytes"])), s["meaning"])
                     for s in laws["symbols"])


def due(store, uid, now=None):
    now = now or time.time()
    last = store.one("SELECT ts FROM chronicles WHERE universe=? ORDER BY id DESC LIMIT 1", (uid,))
    since = last["ts"] if last else 0
    turns = store.one("SELECT COUNT(*) AS n FROM turns WHERE universe=? AND ts > ? AND action != 'passage'",
                      (uid, since))["n"]
    if not last:
        return turns >= config.CHRONICLE_FIRST_TURNS
    return turns >= config.CHRONICLE_AFTER_TURNS and now - since >= config.CHRONICLE_EVERY_SECONDS


def material(store, engine, uid):
    u = engine.universe(uid)
    laws = u["laws"]
    names = {m["id"]: m["name"] or "an unnamed mind" for m in store.all("SELECT id, name FROM minds WHERE universe=?", (uid,))}
    minds = []
    for m in store.all("SELECT * FROM minds WHERE universe=? ORDER BY id", (uid,)):
        passages = store.one("SELECT COUNT(*) AS n FROM turns WHERE mind=? AND action='passage'", (m["id"],))["n"]
        minds.append("  %s: generation %d, %d turns, %s%s; sees itself as: %s" % (
            names[m["id"]], m["generation"], m["turns"],
            "alive" if m["died_ts"] is None else "died (%s)" % m["cause"],
            ", its body changed %d times" % passages if passages else "", m["identity"] or "(no self-description yet)"))
    claims = store.all("SELECT * FROM claims WHERE universe=? ORDER BY id DESC LIMIT 8", (uid,))
    stated = store.all("SELECT * FROM laws WHERE universe=? ORDER BY id DESC LIMIT 20", (uid,))
    law_lines = []
    for r in reversed(stated):
        g = json.loads(r["given"])
        where = ("arena: %s ground, light %s, %d epochs" % (g["ground"], g["light"], g["epochs"]) if r["scope"] == "arena"
                 else "a %s, b %s, light %s-%s, contacts %s-%s%s" % (g["a"]["kind"], g["b"]["kind"], g["light"][0], g["light"][1],
                                                                  g["contacts"][0], g["contacts"][1], "; when " + r["cond"] if r["cond"] else ""))
        ev = json.loads(r["evidence"] or "{}")
        counter = ev.get("counterexample") or ev.get("overturned_by")
        cx = (" | counterexample: a=%s b=%s light %s → a after %s; b after %s" % (
            listing(counter["a"]), listing(counter["b"]), counter["light"], diff(counter["a"], counter["a2"], 8),
            diff(counter["b"], counter["b2"], 8)) if isinstance(counter, dict) and "a2" in counter else "")
        law_lines.append("  #%d by %s, %s (%s %s): %s | rule: %s | over %s%s" % (
            r["id"], names.get(r["mind"], "?"), r["status"].upper(), r["trials"], "trials" if r["scope"] == "arena" else "cases",
            r["statement"][:300], r["rule"][:200], where, cx))
    claim_lines = ["  #%d by %s, %s: %s | test: a=%s b=%s, %s contact(s), light %s | predicted %s | world showed %s" % (
        c["id"], names.get(c["mind"], "?"), c["verdict"].upper(), c["statement"][:400],
        listing(json.loads(c["test"]).get("a", [])), listing(json.loads(c["test"]).get("b", [])),
        json.loads(c["test"]).get("contacts", 1), json.loads(c["test"]).get("light", 255),
        c["predict"], c["actual"]) for c in reversed(claims)]
    exps = store.all("SELECT * FROM experiments WHERE universe=? ORDER BY id DESC LIMIT 10", (uid,))
    exp_lines = []
    for e in reversed(exps):
        r = json.loads(e["result"])
        exp_lines.append("  %s: %d contact(s) at light %d → first %s; second %s (why: %s)" % (
            names.get(e["mind"], "?"), e["contacts"], e["light"], diff(r["a_before"], r["a_after"], 8),
            diff(r["b_before"], r["b_after"], 8), (e["why"] or "")[:160]))
    works = store.all("SELECT * FROM works WHERE universe=? ORDER BY id DESC LIMIT 10", (uid,))
    canon = store.one("SELECT * FROM canons WHERE universe=? ORDER BY version DESC LIMIT 1", (uid,))
    milestones = "; ".join("epoch %d: %s" % (e["epoch"], e["text"]) for e in u.get("milestones", [])[-12:])
    return {
        "uid": uid, "len": laws["tape_len"], "heads": "the first two values' positions" if laws["heads_from_tape"] else "position 0",
        "null": laws["null"], "steps": laws["step_limit"], "symbols": _symbols(laws),
        "milestones": milestones or "(none recorded)", "minds": "\n".join(minds) or "(none)",
        "claims": "\n".join(claim_lines) or "(none yet)", "laws": "\n".join(law_lines) or "(none yet)", "experiments": "\n".join(exp_lines) or "(none yet)",
        "works": "\n".join('  %s "%s" by %s: %s' % (w["kind"], w["title"], names.get(w["mind"], "?"),
                                                   w["body"][:200].replace("\n", " / ")) for w in works) or "(none yet)",
        "canon": canon["text"][:1200] if canon else "(none yet)",
    }, ([c["id"] for c in claims], [r["id"] for r in stated])


def validate(claim_ids, law_ids=()):
    def check(text):
        obj = json_object(text)
        story = str(obj.get("story") or "").strip()
        if len(story) < 60:
            raise ValueError("the story is missing or too short")
        notes = {}
        for c in obj.get("claims") or []:
            try:
                cid = int(c.get("id"))
            except (TypeError, ValueError):
                continue
            if cid in claim_ids and c.get("accuracy") in ("correct", "partly", "wrong"):
                notes[cid] = c
        law_notes = {}
        for c in obj.get("laws") or []:
            try:
                lid = int(c.get("id"))
            except (TypeError, ValueError):
                continue
            if lid in law_ids and c.get("accuracy") in ("correct", "partly", "wrong"):
                law_notes[lid] = c
        return {"story": story[:4000], "notes": notes, "law_notes": law_notes}
    return check


def write(store, engine, router, uid):
    """Write one chronicle of universe `uid`. Returns the stored row id or None."""
    data, (claim_ids, law_ids) = material(store, engine, uid)
    turns = store.one("SELECT COUNT(*) AS n FROM turns WHERE universe=? AND action != 'passage'", (uid,))["n"]
    r = router.think("chronicle", SYSTEM, TASK % data, validate=validate(set(claim_ids), set(law_ids)), deep=True)
    if "error" in r:
        return None
    now = time.time()
    for cid, c in r["value"]["notes"].items():
        store.x("INSERT OR REPLACE INTO claim_notes(claim, meaning, accuracy, why, ts) VALUES (?,?,?,?,?)",
                (cid, str(c.get("meaning") or "")[:600], c["accuracy"], str(c.get("why") or "")[:900], now))
    for lid, c in r["value"]["law_notes"].items():
        store.x("INSERT OR REPLACE INTO law_notes(law, meaning, accuracy, why, ts) VALUES (?,?,?,?,?)",
                (lid, str(c.get("meaning") or "")[:600], c["accuracy"], str(c.get("why") or "")[:900], now))
    return store.x("INSERT INTO chronicles(universe, ts, story, model, turns) VALUES (?,?,?,?,?)",
                   (uid, now, r["value"]["story"], r["model"], turns))
