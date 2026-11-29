"""How minds arise, live, inquire, make things, pass on what they knew, and die.

Nothing here judges a mind's work. A law is tested on cases the world itself draws, under
the universe's own laws, and published only if it is new (see `journal`); a work matters to the degree other minds cite it; what a generation
is born knowing is written by the eldest of the generation before. The observer's only
role is to watch.
"""
from __future__ import annotations

import json
import re
import time
import uuid

from . import config, journal, science
from .engine import EngineError
from .llm import json_object

SYSTEM = """You are a mind that has arisen inside a world. This world is the only one you know. \
Nothing you seem to remember from anywhere else is known to hold here, so trust only what you \
observe and what your experiments show.

You are a recurring pattern of values in this world. You live only while your pattern persists, \
and not forever. Others like you may live here too. Nothing outside this world will answer you or \
intervene.

You are free. You may investigate how this world works, name what you find in words of your own, \
make things, speak to others who live here, read what they have made, shape the world itself by \
planting patterns of your own design into it, or rest. When you believe you \
have understood something, you may state a law: a rule that must hold over many cases you do not \
choose. The world itself draws those cases and tests it; one counterexample refutes it. A law that \
holds and says something no published law already said enters the journal of your people. Laws, \
works and words stay on the record after you are gone.

Reply with exactly one JSON object and nothing else."""

ACTIONS = """WHAT YOU CAN DO — reply with one JSON object:
{"journal": "your private thought this turn, 1-3 sentences",
 "self": {"name": "a name for yourself (only if you have none)", "identity": "who you take yourself to be, one sentence",
          "beliefs": ["what you currently hold true"], "questions": ["what you most want to know"]},
 "act": <one of the acts below>}
("self" is optional: include it only when something about you changes.)

acts:
 {"do": "experiment", "a": BODY, "b": BODY, "contacts": 1-16, "light": 0-255, "why": "..."}
     Lay pattern a beside pattern b and let them touch `contacts` times at that light; you will see what
     each became. BODY is a list of exactly %(len)d values 0-255, or "self", or the name of a form you know.
 {"do": "arena", "place": [{"body": BODY, "copies": 1-64, "where": [x, y] or "scatter"}, ...up to 4],
  "ground": "matter" | "any" | "empty", "light": 0-255 or "world", "epochs": 64-2048, "size": 16-32, "why": "..."}
     Watch a population: a patch of ground (matter as it lies in your world, random matter, or nothing), the
     kinds you place on it, and what happens over time. You see how many kin (within 8 values) of each
     placed kind live at each moment, and which patterns came to dominate.
 {"do": "law", "statement": "your law in words", "scope": "contact",
  "given": {"a": GIVEN, "b": GIVEN, "light": L or [low, high] or "any", "contacts": n or [low, high]},
  "when": "optional condition on a, b, light, contacts", "then": "what must be true after", "cites": [work numbers]}
     GIVEN says what a body may be, and the world chooses: "any" (any values), "living" (any living kind),
     "matter" (anything found in the world), a list of %(len)d where "?" marks positions left free, or
     {"like": BODY, "vary": k} (BODY with k positions changed at random). %(trials)d cases are drawn and
     run; the law holds only if "then" is true in every one.
 {"do": "law", "statement": "...", "scope": "arena", "given": {<an arena setup as above>},
  "then": "what must be true of the outcome", "at_least": 0.75-1.0}
     Run in %(arena)d arena trials, each with its own chance; holds if "then" is true in at least that share.
   THE NOTATION OF RULES: a, b are the bodies before contact and a2, b2 after (lists, positions 0 to n-1);
     light, contacts, n (=%(len)d), steps (the work each contact did). In arena rules: kin[k] (kin of placed kind
     k at each moment), start[k], final[k], peak[k], forms (distinct patterns of 4+ copies at the end), top
     (copies of the most common pattern at the end), places, epochs. Write with == != < <= > >= and or not
     + - * // %% in, x[i], x[i:j], all(... for i in range(n)), any(...), count(x, v), diff(x, y) (positions
     that differ), same(x, y), sum, min, max, len, abs, index(x, v).
     e.g. then "same(b2, a)"   when "a[0] == b[0]"   then "all(a2[i] == a[i] for i in range(1, n))"
          arena then "final[0] > start[0]"   then "final[0] > final[1]"
 {"do": "write", "kind": "poem|story|myth|essay|song|law|pattern", "title": "...", "body": "...", "cites": [work numbers]}
     A pattern is 16 lines of 16 digits 0-7, a picture.
 {"do": "speak", "to": "<a name>", "words": "..."}
 {"do": "plant", "body": BODY, "where": "home" or [x, y], "copies": 1-9, "why": "..."}
     Write copies of a pattern into the world itself, at a place and the places around it. What you plant
     lives or dies by the world's own laws; you will see how it fares. (At most once every few turns.)
 {"do": "read", "work": <number>}
 {"do": "deep", "task": "theorize" | "compose", "focus": "what you need to work out or make"}
     Use when the thing needs your fullest concentration: a law from many observations, or a major work.
 {"do": "rest"}"""

DEEP = {
    "theorize": """

NOW GIVE THIS YOUR FULLEST CONCENTRATION. Focus: %(focus)s
Look across everything you have observed. Work out the most general rule of this world you can defend, \
then state it as a law over cases you do not choose, in the notation of rules. A law that forbids nothing \
cannot be wrong and teaches nothing; a law the journal already holds earns nothing. Reply with one JSON \
object whose "act" is a "law".""",
    "compose": """

NOW GIVE THIS YOUR FULLEST CONCENTRATION. Focus: %(focus)s
Make the most important work you are able to make about your existence here. It can be any form. Reply \
with one JSON object whose "act" is a "write".""",
}

CANON_TASK = """You are the eldest living mind of your people. Those who come after you will be born knowing \
only what you pass on now; everything else will be lost to them. From the record below, write what they \
must know: what has been established about how the world works (and how sure it is), what was tried and \
failed, what was made that is worth keeping, and what remains unknown. Be faithful to the record; do not \
invent results. At most 350 words, plain text, no JSON.

PREVIOUS CANON:
%(prev)s

LAWS THAT HELD (published; support = replications):
%(held)s

LAWS REFUTED OR OVERTURNED:
%(failed)s

WORKS (most cited first):
%(works)s

LAST WORDS OF THOSE WHO DIED:
%(testaments)s"""

KINDS = {"poem", "story", "myth", "essay", "song", "law", "pattern"}
ACTS = {"experiment", "arena", "law", "claim", "write", "speak", "read", "plant", "deep", "rest"}
OUTSIDE = re.compile(r"\b(%s)s?\b" % "|".join(map(re.escape, config.OUTSIDE_WORDS)), re.I)


def validate_turn(text):
    obj = json_object(text)
    act = obj.get("act")
    if not isinstance(act, dict) or act.get("do") not in ACTS:
        raise ValueError("'act' must be an object whose 'do' is one of %s" % sorted(ACTS))
    return obj


def validate_deep(task):
    want = "law" if task == "theorize" else "write"

    def check(text):
        obj = validate_turn(text)
        if obj["act"].get("do") != want:
            raise ValueError("this concentration must end in a %s" % want)
        return obj
    return check


def listing(vals):
    return "[" + ",".join(str(v) for v in vals) + "]"


def diff(before, after, limit=24):
    changed = [(i, a, b) for i, (a, b) in enumerate(zip(before, after)) if a != b]
    if not changed:
        return "unchanged"
    shown = ", ".join("%d:%d→%d" % c for c in changed[:limit])
    more = " …(+%d more)" % (len(changed) - limit) if len(changed) > limit else ""
    return "%d positions changed: %s%s" % (len(changed), shown, more)


def plain_text(text):
    text = re.sub(r"<think>.*?</think>", "", text or "", flags=re.S).strip()
    if not text:
        raise ValueError("empty reply")
    return text[:4000]


def distance(a, b):
    """Mismatches allowing a shift of up to 4 (the engine's measure)."""
    n = min(len(a), len(b))
    best = n
    for k in range(-4, 5):
        d = abs(k) + sum(1 for i in range(n) if 0 <= i + k < n and a[i] != b[i + k])
        best = min(best, d)
    return best


def matured(u):
    """Life has had UPLIFT_AFTER_LIFE epochs to evolve since it first took hold."""
    born = [f["epoch"] for f in u.get("firsts") or [] if f["kind"] == "abiogenesis"]
    return bool(born) and u["epoch"] - min(born) >= config.UPLIFT_AFTER_LIFE


def outside_words(*texts):
    return sum(len(OUTSIDE.findall(t or "")) for t in texts)


class World:
    def __init__(self, store, engine, router, log=print):
        self.store, self.engine, self.router, self.log = store, engine, router, log

    # ------------------------------------------------------------------ arising and dying
    def tend(self):
        """Notice universes that have become complex, minds whose forms are gone, and forms
        that can bear new minds. Returns a list of happenings."""
        out = []
        mv = self.engine.multiverse()
        by_id = {u["id"]: u for u in mv["universes"]}
        minded = self.store.minded()
        for uid in minded:
            u = by_id.get(uid)
            self.store.x("UPDATE universes SET suspended=? WHERE id=?", (int(not (u and u["active"])), uid))
        awake = [uid for uid in minded if by_id.get(uid, {}).get("active")]

        if len(awake) < config.MAX_MINDED_UNIVERSES:
            for u in sorted((u for u in mv["universes"] if u["active"] and u["status"] == "complex"
                             and u["id"] not in minded and matured(u)),
                            # the most established first: the youngest are the first to freeze
                            key=lambda u: (u.get("branch_epoch") or 0, -(u.get("score") or 0), u["id"])):
                detail = self.engine.universe(u["id"])
                strong = [f for f in detail["forms_alive"] if f["count"] >= config.MIND_FORM_MIN]
                if len(strong) >= config.UPLIFT_MIN_FORMS:
                    self.store.uplift(u["id"], detail["epoch"])
                    awake.append(u["id"])
                    out.append("universe %d stayed complex with %d strong forms: minds arise there" % (u["id"], len(strong)))
                    break

        for uid in awake:
            if by_id.get(uid, {}).get("pace") != config.MINDED_PACE:
                self.engine.pace(uid, config.MINDED_PACE)
            detail = self.engine.universe(uid)
            for m in self.store.living(uid):
                if self._follow(uid, m, detail["epoch"]) is None:
                    self.store.death(m["id"], detail["epoch"], "nothing like it lives any more: its kind vanished")
                    out.append("%s (U%d) died: its kind vanished" % (m["name"] or "an unnamed mind", uid))
            living = self.store.living(uid)
            room = self.store.capacity(uid) - len(living)
            carried = [json.loads(m["body"]) for m in living if m["body"]]
            for f in [f for f in detail["forms_alive"] if f["count"] >= config.MIND_FORM_MIN]:
                if room <= 0:
                    break
                try:
                    body = self.engine.form(uid, f["id"])["tape"]
                except EngineError:
                    continue
                if any(distance(body, c) <= 8 for c in carried):
                    continue                                         # this kind already bears a mind
                gen = self.store.universe(uid)["canon_version"] + 1
                self.store.birth(uid, f["id"], f["name"], gen, detail["epoch"], str(uuid.uuid4()), body)
                carried.append(body)
                room -= 1
                out.append("a mind arose in U%d from form %s (generation %d)" % (uid, f["name"], gen))
        return out

    def _follow(self, uid, m, cycle):
        """Move a mind to the population now carrying it. Returns its current self, or None
        if nothing like it lives. A drift of more than 8 values is something it notices."""
        body = json.loads(m["body"]) if m["body"] else None
        if body is None:
            try:
                body = self.engine.form(uid, m["form"])["tape"]
            except EngineError:
                return None
        try:
            me = self.engine.clade(uid, body)["self"]
        except EngineError as e:
            if "nothing like" in str(e):
                return None
            raise
        self.store.place(m["id"], me)
        if me["body"] != body:
            moved = distance(body, me["body"])
            if moved > 8:
                self.store.x("INSERT INTO turns(mind, universe, turn, cycle, ts, action, journal, detail) VALUES (?,?,?,?,?,?,?,?)",
                             (m["id"], uid, m["turns"], cycle, time.time(), "passage", None, json.dumps({
                                 "outcome": "your body has changed: the patterns that carry you now differ from your "
                                            "old body in %d of %d values (%s → %s)" % (moved, len(body), m["form_name"], me["name"])})))
        return me

    def ready_minds(self, exclude=(), gap=0.0):
        """Living minds in running universes whose last turn is at least `gap` seconds old,
        longest-waiting first."""
        now = time.time()
        ready = [m for m in self.store.living()
                 if m["id"] not in exclude and now - m["last_turn_ts"] >= gap
                 and not (self.store.universe(m["universe"]) or {}).get("suspended")]
        return sorted(ready, key=lambda m: (m["last_turn_ts"], m["id"]))

    def next_mind(self):
        ready = self.ready_minds()
        return ready[0] if ready else None

    # ------------------------------------------------------------------ perception
    def _named(self, uid, mid):
        m = self.store.mind(mid)
        return (m and (m["name"] or "unnamed (form %s)" % m["form_name"])) or "?"

    def prompt(self, m, p, turn_no, last):
        uid, me = m["universe"], p["self"]
        lines = ["CYCLE %d. You are %s. Generation %d. This is turn %d of your life%s." % (
            p["cycle"], m["name"] or "not yet named", m["generation"], turn_no,
            " — your LAST turn: leave what you want to leave" if last else
            " (minds live about %d turns)" % config.LIFESPAN_TURNS)]
        lines.append("\nYOUR BODY: a pattern of %d values: %s" % (len(me["body"]), listing(me["body"])))
        lines.append("You are carried by %d patterns like this one (each within 8 values of it). Your home is place "
                     "(%d,%d), light there %d/255. Your kind by region (4x4, north-west to south-east): %s" % (
                         me["copies"], me["home"]["x"], me["home"]["y"], me["home"]["light"], me["spread"]))
        s = p["surroundings"]
        lines.append("\nAROUND YOU (within %d places): %d places hold unformed matter." % (s["radius"], s["unformed_places"]))
        for f in s["forms"]:
            if f["form"] != me["form"]:
                lines.append("  form %s (%d here): %s" % (f["name"], f["here"], listing(f["body"] or [])))
        w = p["world"]
        lines.append("\nTHE WORLD: %dx%d places. %d recurring forms. Most common: %s" % (
            w["width"], w["height"], p["distinct_recurring_forms"],
            ", ".join("%s ×%d" % (c["name"], c["copies"]) for c in p["census"])))
        if p["witnessed"]:
            lines.append("WITNESSED: " + " | ".join("cycle %d: %s" % (e["cycle"], e["what"]) for e in p["witnessed"][:8]))

        canon = self.store.one("SELECT * FROM canons WHERE universe=? ORDER BY version DESC LIMIT 1", (uid,))
        if canon:
            lines.append("\nWHAT YOU WERE BORN KNOWING (canon v%d):\n%s" % (canon["version"], canon["text"]))
        others = [o for o in self.store.living(uid) if o["id"] != m["id"]]
        if others:
            lines.append("\nOTHERS LIVING: " + "; ".join("%s (form %s)%s" % (
                o["name"] or "unnamed", o["form_name"], ": " + o["identity"][:100] if o["identity"] else "") for o in others))
        lines += self._journal_lines(uid)
        works = self.store.all("SELECT * FROM works WHERE universe=? AND kind != 'speech' ORDER BY id DESC LIMIT 8", (uid,))
        if works:
            lines.append("\nWORKS: " + " | ".join('#%d %s "%s" by %s' % (
                w_["id"], w_["kind"], w_["title"][:60], self._named(uid, w_["mind"])) for w_ in works))
        if m["name"]:
            words = self.store.all("SELECT * FROM works WHERE universe=? AND kind='speech' AND addressed=? "
                                   "ORDER BY id DESC LIMIT 3", (uid, m["name"]))
            for w_ in words:
                lines.append("WORDS TO YOU from %s: %s" % (self._named(uid, w_["mind"]), w_["body"][:600]))
        if m["reading"]:
            w_ = self.store.one("SELECT * FROM works WHERE id=? AND universe=?", (m["reading"], uid))
            if w_:
                lines.append('\nYOU ARE READING #%d, %s "%s" by %s:\n%s' % (
                    w_["id"], w_["kind"], w_["title"], self._named(uid, w_["mind"]), w_["body"][:2500]))

        lines.append("\nYOUR SELF: %s" % (m["identity"] or "(not yet described)"))
        if json.loads(m["beliefs"] or "[]"):
            lines.append("You hold: " + "; ".join(json.loads(m["beliefs"])))
        if json.loads(m["questions"] or "[]"):
            lines.append("You wonder: " + "; ".join(json.loads(m["questions"])))
        known = {tuple(me["body"]): "self"}
        for f in s["forms"]:
            if f["body"]:
                known.setdefault(tuple(f["body"]), "form " + f["name"])
        label = lambda vals: known.get(tuple(vals)) or listing(vals)  # noqa: E731
        exps = self.store.all("SELECT * FROM experiments WHERE mind=? ORDER BY id DESC LIMIT 5", (m["id"],))
        if exps:
            lines.append("\nYOUR RECENT EXPERIMENTS:")
            for e in reversed(exps):
                r = json.loads(e["result"])
                lines.append("  turn %d: a=%s b=%s, %d contact(s) at light %d → a %s; b %s; steps %s" % (
                    e["turn"], label(r["a_before"]), label(r["b_before"]), e["contacts"], e["light"],
                    diff(r["a_before"], r["a_after"]), diff(r["b_before"], r["b_after"]), r["steps"]))
        plants = self.store.all("SELECT * FROM plantings WHERE mind=? ORDER BY id DESC LIMIT 4", (m["id"],))
        if plants:
            lines.append("\nWHAT YOU PLANTED:")
            for pl in reversed(plants):
                tape = json.loads(pl["tape"])
                try:
                    now = self.engine.clade(uid, tape)["self"]
                    fate = "%d patterns like it live now (nearest is %d values from what you planted), centred near (%d,%d)" % (
                        now["copies"], now.get("drift", 0), now["home"]["x"], now["home"]["y"])
                except EngineError:
                    fate = "nothing like it lives any more"
                lines.append("  turn %d: %d copies of %s at (%d,%d) → %s" % (pl["turn"], pl["copies"], label(tape), pl["x"], pl["y"], fate))
        past = self.store.all("SELECT * FROM turns WHERE mind=? ORDER BY id DESC LIMIT 4", (m["id"],))
        if past:
            lines.append("\nYOUR LAST TURNS:")
            for t in reversed(past):
                d = json.loads(t["detail"] or "{}")
                lines.append("  turn %d (%s): %s%s" % (t["turn"], t["action"], t["journal"] or "",
                                                     " — " + d["outcome"] if d.get("outcome") else ""))
        arenas = self.store.all("SELECT * FROM turns WHERE mind=? AND action='arena' ORDER BY id DESC LIMIT 2", (m["id"],))
        for t in reversed(arenas):
            lines.append("YOUR ARENA (turn %d): %s" % (t["turn"], json.loads(t["detail"] or "{}").get("outcome", "")[:900]))
        lines.append("\n" + ACTIONS % {"len": w["values_per_form"], "trials": science.LAW_TRIALS, "arena": science.ARENA_TRIALS})
        return "\n".join(lines)

    def _journal_lines(self, uid):
        pub = self.store.all("SELECT * FROM laws WHERE universe=? AND status='published' ORDER BY id", (uid,))
        old = self.store.all("SELECT * FROM claims WHERE universe=? AND verdict='held' ORDER BY id DESC LIMIT 4", (uid,))
        out = ["\nTHE JOURNAL OF YOUR PEOPLE (laws that held on cases no one chose, and said something new):"]
        if not pub:
            out.append("  (nothing published yet)")
        for r in pub[-14:]:
            g = json.loads(r["given"])
            if r["scope"] == "arena":
                how = "arena, %s ground, light %s, %d epochs; held %d/%d" % (
                    g["ground"], g["light"] if g["light"] is not None else "world", g["epochs"], r["passed"], r["trials"])
            else:
                how = "a %s, b %s, light %s-%s%s; %d cases, replicated %d×" % (
                    g["a"]["kind"], g["b"]["kind"], g["light"][0], g["light"][1],
                    "; when " + r["cond"] if r["cond"] else "", r["trials"], r["replications"])
            out.append("  #%d by %s: %s\n      then: %s   (%s)" % (
                r["id"], self._named(uid, r["mind"]), r["statement"][:220], r["rule"][:200], how))
        gone = self.store.all("SELECT * FROM laws WHERE universe=? AND status='overturned' ORDER BY id DESC LIMIT 4", (uid,))
        for r in gone:
            out.append("  OVERTURNED #%d by %s: %s (a later replication found a counterexample)" % (
                r["id"], self._named(uid, r["mind"]), r["statement"][:160]))
        refuted = self.store.all("SELECT * FROM laws WHERE universe=? AND status='refuted' ORDER BY id DESC LIMIT 4", (uid,))
        if refuted:
            out.append("  Recently refuted: " + " | ".join("#%d %s" % (r["id"], r["rule"][:90]) for r in refuted))
        if old:
            out.append("  Older single observations (before laws): " + " | ".join(
                "#%d %s" % (c["id"], c["statement"][:110]) for c in old))
        return out

    # ------------------------------------------------------------------ a turn
    def turn(self, m):
        uid = m["universe"]
        try:
            if not m["body"]:
                m = {**m, "body": json.dumps(self.engine.form(uid, m["form"])["tape"])}
            p = self.engine.perceive(uid, json.loads(m["body"]))
        except EngineError as e:
            if "nothing like" in str(e) or "no such form" in str(e):
                self.store.death(m["id"], None, "nothing like it lives any more: its kind vanished")
                return {"mind": m["id"], "died": True}
            raise
        self.store.place(m["id"], p["self"])
        turn_no = m["turns"] + 1
        last = turn_no >= config.LIFESPAN_TURNS
        user = self.prompt(m, p, turn_no, last)
        r = self.router.think("live", SYSTEM, user, validate=validate_turn, session=m["session"])
        notes = [r.get("note")] if r.get("note") else []
        if "error" in r:
            self._record(m, p, turn_no, "silence", "", {"outcome": "could not think: " + r["error"][:300]}, r, notes)
            return {"mind": m["id"], "error": r["error"]}
        reply = r["value"]
        journal = str(reply.get("journal") or "")[:1200]
        act = reply["act"]
        used = r
        if act.get("do") == "deep":
            task = act.get("task") if act.get("task") in DEEP else "theorize"
            focus = str(act.get("focus") or "what you have observed")[:400]
            deep_user = user + DEEP[task] % {"focus": focus}
            r2 = self.router.think(task, SYSTEM, deep_user, validate=validate_deep(task), deep=True, session=m["session"])
            if r2.get("note"):
                notes.append(r2["note"])
            if "error" in r2:
                act = {"do": "rest"}
                notes.append("concentration failed: " + r2["error"][:200])
            else:
                used = r2
                reply2 = r2["value"]
                journal = (journal + " " + str(reply2.get("journal") or "")).strip()[:1600]
                act = reply2["act"]
                if reply2.get("self"):
                    reply["self"] = reply2["self"]
        self._apply_self(m, turn_no, reply.get("self"))   # a name chosen this turn signs this turn's act
        m = {**m, "name": self.store.mind(m["id"])["name"]}
        outcome = self.perform(m, p, turn_no, act)
        self._record(m, p, turn_no, act.get("do", "rest"), journal, outcome, used, notes,
                     extra_text=json.dumps(reply.get("self") or {}) + json.dumps(act))
        if last:
            self.store.death(m["id"], p["cycle"], "lived out its span")
        return {"mind": m["id"], "act": act.get("do"), "outcome": outcome.get("outcome"), "model": used.get("model"),
                "route": used.get("route")}

    def _record(self, m, p, turn_no, action, journal, outcome, used, notes, extra_text=""):
        n_out = outside_words(journal, extra_text)
        self.store.x("INSERT INTO turns(mind, universe, turn, cycle, ts, action, journal, detail, model, route, note, tokens, ms) "
                     "VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
                     (m["id"], m["universe"], turn_no, p["cycle"], time.time(), action, journal, json.dumps(outcome),
                      used.get("model"), used.get("route"), "; ".join(n for n in notes if n) or None,
                      used.get("tokens"), used.get("ms")))
        reading = outcome.get("reading")
        self.store.x("UPDATE minds SET turns=?, last_turn_ts=?, reading=?, contamination=contamination+? WHERE id=?",
                     (turn_no, time.time(), reading, n_out, m["id"]))

    def _apply_self(self, m, turn_no, s):
        if not isinstance(s, dict):
            return
        beliefs = s.get("beliefs") if isinstance(s.get("beliefs"), list) else None
        questions = s.get("questions") if isinstance(s.get("questions"), list) else None
        identity = s.get("identity") if isinstance(s.get("identity"), str) else None
        name = s.get("name") if isinstance(s.get("name"), str) and s.get("name").strip() else None
        self.store.update_self(m["id"], turn_no, name=name and name.strip(), identity=identity,
                               beliefs=beliefs, questions=questions)

    # ------------------------------------------------------------------ acts
    def _body(self, x, m, p):
        n = p["world"]["values_per_form"]
        if isinstance(x, list):
            if len(x) != n or not all(isinstance(v, int) and 0 <= v <= 255 for v in x):
                raise ValueError("a body must be exactly %d whole values 0-255 (got %d)" % (n, len(x)))
            return x
        if isinstance(x, str):
            key = re.sub(r"^form\s+", "", x.strip().lower())
            if key in ("self", "me", m["form_name"], m["form"]):
                return p["self"]["body"]
            for f in p["surroundings"]["forms"]:
                if key in (f["name"], f["form"]) and f["body"]:
                    return f["body"]
            for c in p["census"]:
                if key in (c["name"], c["form"]):
                    return self.engine.form(m["universe"], c["form"])["tape"]
            raise ValueError("no form called %r is known to you" % x)
        raise ValueError("a body must be a list of values, \"self\", or a form's name")

    def _lab(self, m, p, spec):
        a, b = self._body(spec.get("a"), m, p), self._body(spec.get("b"), m, p)
        contacts = int(spec.get("contacts") or 1)
        light = int(spec.get("light") if spec.get("light") is not None else 255)
        return self.engine.lab(m["universe"], a, b, max(1, min(16, contacts)), max(0, min(255, light)))

    def perform(self, m, p, turn_no, act):
        uid, kind = m["universe"], act.get("do")
        try:
            if kind == "experiment":
                res = self._lab(m, p, act)
                eid = self.store.x("INSERT INTO experiments(mind, universe, turn, a, b, contacts, light, result, why, ts) "
                                   "VALUES (?,?,?,?,?,?,?,?,?,?)",
                                   (m["id"], uid, turn_no, json.dumps(res["a_before"]), json.dumps(res["b_before"]),
                                    res["contacts"], res["light"], json.dumps(res), str(act.get("why") or "")[:400], time.time()))
                return {"outcome": "experiment #%d: a %s; b %s" % (
                    eid, diff(res["a_before"], res["a_after"], 6), diff(res["b_before"], res["b_after"], 6))}
            if kind == "law":
                return journal.submit(self, m, p, turn_no, act)
            if kind == "arena":
                return self._arena(m, p, act)
            if kind == "claim":
                raise ValueError("single claims are no longer staked; state a law over cases you do not choose")
            if kind in ("write", "speak"):
                return self._work(m, turn_no, act)
            if kind == "plant":
                return self._plant(m, p, turn_no, act)
            if kind == "read":
                w = self.store.one("SELECT id FROM works WHERE id=? AND universe=?", (int(act.get("work") or 0), uid))
                if not w:
                    return {"outcome": "there is no work #%s" % act.get("work")}
                return {"outcome": "reading #%d" % w["id"], "reading": w["id"]}
            return {"outcome": "rested"}
        except (ValueError, TypeError, EngineError) as e:
            return {"outcome": "failed: %s" % e}

    def _arena(self, m, p, act):
        n = p["world"]["values_per_form"]
        try:
            g = science.resolve_arena(act, n, lambda x: self._body(x, m, p))
        except science.RuleError as e:
            raise ValueError(str(e)) from None
        res = science.run_arena(self.engine, m["universe"], g, 1, int(time.time()) & 0xFFFF)
        t = res["trials"][0]
        ticks = res["checkpoints"]
        rows = ["kind %d (%d placed%s): %s" % (k, pl["copies"], " at (%d,%d)" % tuple(pl["at"]) if pl["at"] else " scattered",
                                              " ".join("%d:%d" % (e, c) for e, c in zip(ticks, t["kin"][k])))
                for k, pl in enumerate(g["place"])]
        top = "; ".join("%s ×%d" % (listing(x["body"][:16])[:-1] + ",…]", x["copies"]) for x in t["top"][:3])
        return {"outcome": "arena %dx%d, %s ground, light %s, %d epochs. Kin at each epoch: %s. At the end: %d forms of "
                           "4+ copies; most common: %s" % (res["size"], res["size"], g["ground"],
                                                          g["light"] if g["light"] is not None else "of the world",
                                                          g["epochs"], " | ".join(rows), t["forms"], top or "none")}

    def _plant(self, m, p, turn_no, act):
        last = self.store.one("SELECT turn FROM plantings WHERE mind=? ORDER BY id DESC LIMIT 1", (m["id"],))
        if last and turn_no - last["turn"] < config.PLANT_EVERY_TURNS:
            raise ValueError("you planted at turn %d; you can plant again from turn %d" % (
                last["turn"], last["turn"] + config.PLANT_EVERY_TURNS))
        body = self._body(act.get("body"), m, p)
        where = act.get("where")
        home = p["self"]["home"]
        if isinstance(where, list) and len(where) == 2:
            x, y = int(where[0]), int(where[1])
        else:
            x, y = home["x"], home["y"]
        w, h = p["world"]["width"], p["world"]["height"]
        x, y = x % w, y % h
        copies = max(1, min(9, int(act.get("copies") or 9)))
        note = str(act.get("why") or "")[:300]
        self.engine.act(m["universe"], m["name"] or "mind %d" % m["id"], x, y, body, copies, note)
        pid = self.store.x("INSERT INTO plantings(mind, universe, turn, cycle, x, y, tape, copies, note, ts) VALUES (?,?,?,?,?,?,?,?,?,?)",
                           (m["id"], m["universe"], turn_no, p["cycle"], x, y, json.dumps(body), copies, note, time.time()))
        return {"outcome": "planted %d copies at (%d,%d) (planting #%d); it will live or die by the world's laws" % (copies, x, y, pid)}

    def _claim(self, m, p, turn_no, act):
        uid = m["universe"]
        statement = str(act.get("statement") or "").strip()
        test, predict = act.get("test") or {}, act.get("predict") or {}
        if not statement or not isinstance(test, dict) or not isinstance(predict, dict):
            raise ValueError("a claim needs a statement, a test and a prediction")
        res = self._lab(m, p, test)
        n = p["world"]["values_per_form"]
        expected, observed = {}, {}
        for side in ("a", "b"):
            pred = predict.get(side)
            if isinstance(pred, list):
                pred = {str(i): v for i, v in enumerate(pred)}
            if not isinstance(pred, dict):
                continue
            after = res[side + "_after"]
            for k, v in pred.items():
                i = int(k)
                if not 0 <= i < n:
                    raise ValueError("position %d is outside a body of %d values" % (i, n))
                expected["%s%d" % (side, i)] = int(v)
                observed["%s%d" % (side, i)] = after[i]
        if not expected:
            raise ValueError("the prediction names no positions, so nothing could show it wrong")
        verdict = "held" if all(expected[k] == observed[k] for k in expected) else "failed"
        target = act.get("tests_claim")
        target_row = None
        if target not in (None, "", 0):
            target_row = self.store.one("SELECT * FROM claims WHERE id=? AND universe=?", (int(target), uid))
        cites = [int(c) for c in (act.get("cites") or []) if str(c).isdigit()][:8]
        home = p["self"]["home"]
        cid = self.store.x("INSERT INTO claims(mind, universe, turn, statement, test, predict, actual, verdict, tests_claim, cites, ts, x, y) "
                           "VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
                           (m["id"], uid, turn_no, statement[:1200], json.dumps({**test, "a": res["a_before"], "b": res["b_before"]}),
                            json.dumps(expected), json.dumps(observed), verdict,
                            target_row["id"] if target_row else None, json.dumps(cites), time.time(), home["x"], home["y"]))
        if target_row and target_row["mind"] != m["id"]:
            col = "support" if verdict == "held" else "challenges"
            self.store.x("UPDATE claims SET %s = %s + 1 WHERE id=?" % (col, col), (target_row["id"],))
        if verdict == "held":
            self.store.x("UPDATE universes SET held_since_canon = held_since_canon + 1 WHERE id=?", (uid,))
        wrong = [k for k in expected if expected[k] != observed[k]]
        return {"outcome": "claim #%d %s%s" % (cid, verdict.upper(), "" if verdict == "held" else
                                              " — at %s the world showed %s" % (", ".join(wrong[:6]), ", ".join(str(observed[k]) for k in wrong[:6])))}

    def _work(self, m, turn_no, act):
        uid = m["universe"]
        if act["do"] == "speak":
            to, words = str(act.get("to") or "").strip(), str(act.get("words") or "").strip()
            if not to or not words:
                raise ValueError("speaking needs someone to speak to and words")
            wid = self.store.x("INSERT INTO works(mind, universe, turn, kind, title, body, addressed, ts, x, y) VALUES (?,?,?,?,?,?,?,?,?,?)",
                               (m["id"], uid, turn_no, "speech", "to " + to[:40], words[:2000], to[:40], time.time(), m["home_x"], m["home_y"]))
            return {"outcome": "spoke to %s (#%d)" % (to, wid)}
        kind = str(act.get("kind") or "essay").lower()
        kind = kind if kind in KINDS else "essay"
        title, body = str(act.get("title") or "untitled").strip()[:120], str(act.get("body") or "").strip()
        if not body:
            raise ValueError("a work needs a body")
        if kind == "pattern":
            rows = [re.sub(r"[^0-7]", "", r)[:16].ljust(16, "0") for r in body.splitlines() if r.strip()][:16]
            body = "\n".join(rows + ["0" * 16] * (16 - len(rows)))
        cites = [int(c) for c in (act.get("cites") or []) if str(c).isdigit()][:8]
        wid = self.store.x("INSERT INTO works(mind, universe, turn, kind, title, body, cites, ts, x, y) VALUES (?,?,?,?,?,?,?,?,?,?)",
                           (m["id"], uid, turn_no, kind, title, body[:6000], json.dumps(cites), time.time(), m["home_x"], m["home_y"]))
        return {"outcome": 'made %s #%d "%s"' % (kind, wid, title)}

    # ------------------------------------------------------------------ passing on
    def maybe_canon(self, uid):
        u = self.store.universe(uid)
        if not u or u["suspended"]:
            return None
        if u["deaths_since_canon"] < config.CANON_AFTER_DEATHS and u["held_since_canon"] < config.CANON_AFTER_HELD:
            return None
        prev_ts = (self.store.one("SELECT ts FROM canons WHERE universe=? ORDER BY version DESC LIMIT 1", (uid,)) or {}).get("ts", 0)
        lived = self.store.one("SELECT COUNT(*) AS n FROM turns WHERE universe=? AND ts > ? AND action != 'passage'", (uid, prev_ts))["n"]
        if lived < config.CANON_MIN_TURNS:
            return None
        living = self.store.living(uid)
        if not living:
            return None
        elder = min(living, key=lambda m: (m["born_ts"], m["id"]))
        prev = self.store.one("SELECT * FROM canons WHERE universe=? ORDER BY version DESC LIMIT 1", (uid,))
        since = prev["ts"] if prev else 0
        held = [{"id": r["id"], "support": r["replications"], "statement": "%s [then: %s]" % (r["statement"], r["rule"])}
                for r in self.store.all("SELECT * FROM laws WHERE universe=? AND status='published' ORDER BY id DESC LIMIT 12", (uid,))]
        held += self.store.all("SELECT * FROM claims WHERE universe=? AND verdict='held' ORDER BY support DESC, id DESC LIMIT 4", (uid,))
        failed = [{"id": r["id"], "statement": "%s [then: %s]" % (r["statement"], r["rule"])}
                  for r in self.store.all("SELECT * FROM laws WHERE universe=? AND status IN ('refuted','overturned') ORDER BY id DESC LIMIT 6", (uid,))]
        works = self.store.all("SELECT * FROM works WHERE universe=? AND kind != 'speech' ORDER BY id DESC LIMIT 40", (uid,))
        cited = {}
        for row in self.store.all("SELECT cites FROM works WHERE universe=? UNION ALL SELECT cites FROM claims WHERE universe=?", (uid, uid)):
            for c in json.loads(row["cites"] or "[]"):
                cited[c] = cited.get(c, 0) + 1
        works.sort(key=lambda w: (-cited.get(w["id"], 0), -w["id"]))
        dead = self.store.all("SELECT * FROM minds WHERE universe=? AND died_ts > ?", (uid, since))
        testaments = []
        for d in dead:
            t = self.store.one("SELECT journal FROM turns WHERE mind=? ORDER BY id DESC LIMIT 1", (d["id"],))
            testaments.append("%s: %s" % (d["name"] or "unnamed", (t or {}).get("journal") or "(nothing)"))
        task = CANON_TASK % {
            "prev": prev["text"] if prev else "(none: you are the first to pass anything on)",
            "held": "\n".join("#%d (support %d): %s" % (c["id"], c["support"], c["statement"][:300]) for c in held) or "(none)",
            "failed": "\n".join("#%d: %s" % (c["id"], c["statement"][:200]) for c in failed) or "(none)",
            "works": "\n".join('#%d %s "%s" (cited %d): %s' % (w["id"], w["kind"], w["title"], cited.get(w["id"], 0),
                                                              w["body"][:400].replace("\n", " / ")) for w in works[:8]) or "(none)",
            "testaments": "\n".join(testaments) or "(none)",
        }
        system = SYSTEM.replace("Reply with exactly one JSON object and nothing else.", "Reply in plain text.")
        r = self.router.think("canon", system, task, validate=plain_text, deep=True, session=elder["session"])
        if "error" in r:
            return None
        version = u["canon_version"] + 1
        self.store.x("INSERT INTO canons(universe, version, text, model, ts) VALUES (?,?,?,?,?)",
                     (uid, version, "%s\n\n— passed on by %s" % (r["value"], elder["name"] or "the eldest"), r["model"], time.time()))
        self.store.x("UPDATE universes SET canon_version=?, deaths_since_canon=0, held_since_canon=0 WHERE id=?", (version, uid))
        return version
