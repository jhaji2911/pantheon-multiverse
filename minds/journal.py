"""The journal: where a people's knowledge is published, replicated and, sometimes, overturned.

A mind states a law (see `science`). The world tests it on cases nobody chose; if it holds
and says something new, it is published. Later, with no one asking, the journal replicates
each published law on fresh cases. A counterexample overturns it, on the record, for
everyone. Reach is the same law tried under every other living universe's physics: which
of the multiverse's worlds share this truth. Observers get each new law and each
overturning on Telegram (via Hermes' bot), a few at a time.
"""
from __future__ import annotations

import html
import json
import os
import pathlib
import re
import time
import urllib.parse
import urllib.request

from . import science
from .engine import EngineError
from .science import RuleError

REPLICATE_EVERY = float(os.environ.get("PANTHEON_REPLICATE_EVERY", 1800))   # seconds between replications of one law
ALERTS = os.environ.get("PANTHEON_ALERTS", "1") != "0"
ALERT_GAP = float(os.environ.get("PANTHEON_ALERT_GAP", 600))
_last = {"replicate": 0.0, "alert": 0.0}


def _body_of(world, m, p):
    return lambda x: world._body(x, m, p)


def submit(world, m, p, turn_no, act):
    """A mind's law: judge it, decide whether it is new, put it on the record. Returns the
    outcome the mind will see."""
    store, engine, uid = world.store, world.engine, m["universe"]
    n = p["world"]["values_per_form"]
    statement = str(act.get("statement") or "").strip()
    if not statement:
        raise ValueError("a law needs a statement in your own words")
    scope = "arena" if str(act.get("scope") or "").lower() in ("arena", "population") else "contact"
    body_of = _body_of(world, m, p)
    seed = (uid * 1_000_003 + m["id"] * 7919 + turn_no * 31) & 0xFFFFFFFF
    cites = [int(c) for c in (act.get("cites") or []) if str(c).isdigit()][:8]
    try:
        if scope == "contact":
            given = science.resolve_given(act.get("given") or {}, n, body_of)
            if not science.is_general(given):
                raise RuleError("a law must hold over cases you do not choose: leave a body, the light or the "
                                "contacts free (\"any\", \"living\", \"matter\", \"?\" positions, a range)")
            cond = str(act.get("when") or "").strip() or None
            law = {"given": given, "when": cond, "then": act.get("then")}
            science.Rule(law["then"], science.CONTACT_VARS)
            verdict, cases, counter = science.judge_contact(engine, uid, law, n, seed)
            evidence = {"cases": [_slim(c) for c in cases[:4]], "counterexample": _slim(counter) if counter else None,
                        "matched": len(cases)}
            trials, passed = len(cases), (len(cases) if verdict == "held" else None)
            novel, implied, example = True, [], None
            if verdict == "held":
                known = [_law_of(r) for r in store.all(
                    "SELECT * FROM laws WHERE universe=? AND scope='contact' AND status='published'", (uid,))]
                novel, implied, example = science.novelty(law, cases, known, n, seed)
                if example:
                    evidence["forbids"] = _slim(example)
        else:
            given = science.resolve_arena(act.get("given") or {}, n, body_of)
            cond = None
            law = {"given": given, "then": act.get("then"), "at_least": act.get("at_least")}
            science.Rule(law["then"], science.ARENA_VARS)
            verdict, res, passed_list = science.judge_arena(engine, uid, law, n, seed)
            trials, passed = len(passed_list), sum(passed_list)
            evidence = {"checkpoints": res["checkpoints"], "size": res["size"],
                        "trials": [{"kin": t["kin"], "forms": t["forms"], "held": ok,
                                    "top": [x["copies"] for x in t["top"]]} for t, ok in zip(res["trials"], passed_list)]}
            novel, implied = True, []
            if verdict == "held":
                sig = science.arena_signature(given)
                for r in store.all("SELECT * FROM laws WHERE universe=? AND scope='arena' AND status='published'", (uid,)):
                    if science.arena_signature(json.loads(r["given"])) == sig and science.normal(r["rule"]) == science.normal(law["then"]):
                        novel, implied = False, [r["id"]]
                        break
    except RuleError as e:
        raise ValueError(str(e)) from None
    status = {"held": "published" if novel else "known"}.get(verdict, verdict)
    home = p["self"]["home"]
    lid = store.x("INSERT INTO laws(mind, universe, turn, scope, statement, given, cond, rule, at_least, verdict, status, trials, "
                  "passed, evidence, novelty, implied_by, cites, seed, ts, x, y) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                  (m["id"], uid, turn_no, scope, statement[:1200], json.dumps(given), cond, str(law["then"])[:600],
                   law.get("at_least"), verdict, status, trials, passed, json.dumps(evidence),
                   json.dumps({"novel": novel}), json.dumps(implied), json.dumps(cites), seed, time.time(), home["x"], home["y"]))
    if status == "published":
        store.x("UPDATE universes SET held_since_canon = held_since_canon + 1 WHERE id=?", (uid,))
    return {"outcome": outcome_text(lid, scope, verdict, status, trials, passed, evidence, implied, n)}


def outcome_text(lid, scope, verdict, status, trials, passed, ev, implied, n):
    if verdict == "untestable":
        return ("law #%d UNTESTABLE: only %d cases met your condition among those drawn; give the bodies a shape "
                "that meets it more often" % (lid, ev.get("matched", 0)))
    if scope == "arena":
        tail = "it held in %d of %d arena trials" % (passed, trials)
    else:
        tail = "it held in all %d cases" % trials
    if verdict == "refuted":
        if scope == "arena":
            return "law #%d REFUTED: %s (it needed at least %d%%)" % (lid, tail, round(100 * science.ARENA_MIN_SHARE))
        c = ev["counterexample"]
        return ("law #%d REFUTED by a case nobody chose: a=%s b=%s, %d contact(s) at light %d → a became %s; b became %s"
                % (lid, _short(c["a"]), _short(c["b"]), c["contacts"], c["light"], _short(c["a2"]), _short(c["b2"])))
    if status == "known":
        return ("law #%d HELD (%s) but is NOT NEW: everything it forbids is already forbidden by published law %s. "
                "It is on the record, not in the journal." % (lid, tail, ", ".join("#%d" % i for i in implied)))
    return "law #%d HELD (%s) and is NEW: it is published in the journal of your people" % (lid, tail)


def _slim(c):
    return {k: c[k] for k in ("a", "b", "a2", "b2", "light", "contacts", "src") if k in c}


def _short(vals):
    return "[" + ",".join(str(v) for v in vals[:64]) + "]"


def _law_of(r):
    return {"id": r["id"], "given": json.loads(r["given"]), "when": r["cond"], "then": r["rule"], "at_least": r["at_least"]}


# ---------------------------------------------------------------------- replication and reach
def replicate(store, engine, now=None):
    """Re-test the published law that has waited longest, on fresh cases, and measure its
    reach across the multiverse. At most one law per minute; returns what happened."""
    now = now or time.time()
    if now - _last["replicate"] < 60:
        return None
    _last["replicate"] = now
    r = store.one("SELECT * FROM laws WHERE status='published' AND (replicated_ts IS NULL OR replicated_ts < ?) "
                  "ORDER BY COALESCE(replicated_ts, 0), id LIMIT 1", (now - REPLICATE_EVERY,))
    if not r:
        return None
    law = _law_of(r)
    try:
        n = len(engine.sample(r["universe"], 1, 0)["matter"][0])
        seed = (r["seed"] or 0) + 104729 * (r["replications"] + 1)
        if r["scope"] == "contact":
            verdict, cases, counter = science.judge_contact(engine, r["universe"], law, n, seed)
        else:
            verdict, _, passed = science.judge_arena(engine, r["universe"], law, n, seed)
            counter = {"held_in": sum(passed), "of": len(passed)}
    except (EngineError, RuleError) as e:
        store.x("UPDATE laws SET replicated_ts=? WHERE id=?", (now, r["id"]))
        return "law #%d could not be replicated: %s" % (r["id"], e)
    if verdict == "refuted":
        ev = json.loads(r["evidence"] or "{}")
        ev["overturned_by"] = _slim(counter) if r["scope"] == "contact" else counter
        store.x("UPDATE laws SET status='overturned', evidence=?, replicated_ts=?, alerted=0 WHERE id=?",
                (json.dumps(ev), now, r["id"]))
        return "law #%d (U%d) OVERTURNED on replication" % (r["id"], r["universe"])
    reach = json.loads(r["reach"]) if r["reach"] else None
    if r["scope"] == "contact":
        reach = measure_reach(engine, r["universe"], law, n, seed)
    store.x("UPDATE laws SET replications=replications+1, replicated_ts=?, reach=? WHERE id=?",
            (now, json.dumps(reach) if reach is not None else None, r["id"]))
    return "law #%d (U%d) replicated%s" % (r["id"], r["universe"], "" if reach is None else
                                          "; holds in %d of %d other universes" % (len(reach["held"]), reach["tried"]))


def measure_reach(engine, home, law, n, seed):
    """The same law under every other living universe's physics (pure lab runs)."""
    held, refuted, untestable = [], [], []
    for u in engine.multiverse()["universes"]:
        if u["id"] == home or not u.get("ever_alive"):
            continue
        try:
            verdict, _, _ = science.judge_contact(engine, u["id"], law, n, seed)
        except (EngineError, RuleError):
            continue
        {"held": held, "refuted": refuted}.get(verdict, untestable).append(u["id"])
    return {"held": held, "refuted": refuted, "untestable": untestable, "tried": len(held) + len(refuted)}


# ---------------------------------------------------------------------- telling observers
def _hermes_env():
    env = {}
    try:
        for line in (pathlib.Path.home() / ".hermes" / ".env").read_text(errors="replace").splitlines():
            m = re.match(r"^\s*(TELEGRAM_BOT_TOKEN|TELEGRAM_HOME_CHANNEL)\s*=\s*(.*?)\s*$", line)
            if m:
                env[m.group(1)] = m.group(2).strip().strip("'\"")
    except OSError:
        pass
    return env


def alert_text(store, rows):
    names = {m["id"]: m["name"] or "an unnamed mind" for m in store.all("SELECT id, name FROM minds")}
    parts = []
    for r in rows:
        e = html.escape
        if r["status"] == "overturned":
            parts.append("<b>Overturned</b> · U%d law #%d by %s\n%s\nA fresh replication found a counterexample." % (
                r["universe"], r["id"], e(names.get(r["mind"], "?")), e(r["statement"][:400])))
        else:
            how = ("held in %d of %d population trials" % (r["passed"], r["trials"]) if r["scope"] == "arena"
                   else "held in all %d cases nobody chose" % r["trials"])
            parts.append("<b>New law</b> · U%d #%d by %s\n%s\n<code>%s</code>\n%s, and says something no published law did." % (
                r["universe"], r["id"], e(names.get(r["mind"], "?")), e(r["statement"][:400]), e(r["rule"][:200]), how))
    return "🜂 Pantheon journal\n\n" + "\n\n".join(parts)


DIGEST_HOUR = int(os.environ.get("PANTHEON_DIGEST_HOUR", 9))       # local hour of the daily digest


def bulletin(store, key, kind, universe, text, sent=0):
    """Something observers should hear about, once (keyed)."""
    store.x("INSERT OR IGNORE INTO bulletins(key, ts, kind, universe, text, sent) VALUES (?,?,?,?,?,?)",
            (key, time.time(), kind, universe, text, sent))


def observe(store, engine, now=None):
    """Turn the multiverse's own turning points into bulletins: life arising (above all from
    fresh physics), universes freezing, and once a day a digest of the record."""
    now = now or time.time()
    try:
        mv = engine.multiverse()
    except EngineError:
        return None
    first_time = not store.one("SELECT id FROM bulletins WHERE kind IN ('life','fate') LIMIT 1")
    for u in mv["universes"]:
        born = [f for f in u.get("firsts") or [] if f["kind"] == "abiogenesis"]
        # a child inherits its parent's history; only life that began in this universe is news
        if born and born[0]["epoch"] >= (u.get("branch_epoch") or 0):
            fresh = "from fresh random physics" if u.get("parent") is None else "branched from U%d" % u["parent"]
            bulletin(store, "life-%d" % u["id"], "life", u["id"],
                     "Life arose in U%d (%s) at epoch %d: for the first time a form holds a lasting population."
                     % (u["id"], fresh, born[0]["epoch"]), sent=int(first_time))
        if u.get("fate"):
            bulletin(store, "fate-%d" % u["id"], "fate", u["id"], "U%d froze: %s." % (u["id"], u["fate"]),
                     sent=int(first_time))
    day = time.strftime("%Y-%m-%d", time.localtime(now))
    if time.localtime(now).tm_hour >= DIGEST_HOUR and not store.one("SELECT id FROM bulletins WHERE key=?", ("digest-" + day,)):
        from . import ask
        bulletin(store, "digest-" + day, "digest", None, "Daily digest\n" + ask.news(["24"])[:3300])
    return None


def herald(store, now=None, send=None):
    """Send unsent publications, overturnings and bulletins to Telegram through Hermes, at
    most one message per ALERT_GAP. `send(text)` is injectable for tests."""
    now = now or time.time()
    if not ALERTS and send is None:
        return None
    if now - _last["alert"] < ALERT_GAP:
        return None
    rows = store.all("SELECT * FROM laws WHERE alerted=0 AND status IN ('published','overturned') ORDER BY id LIMIT 6")
    news = store.all("SELECT * FROM bulletins WHERE sent=0 ORDER BY id LIMIT 6")
    if not rows and not news:
        return None
    _last["alert"] = now
    parts = [alert_text(store, rows)] if rows else ["🜂 Pantheon"]
    parts += [html.escape(b["text"]) for b in news]
    text = "\n\n".join(parts) + "\n\n(ask me about any of it: universe, law, mind)"
    try:
        (send or _telegram)(text)
    except Exception as e:                                           # noqa: BLE001
        return "alert failed: %s" % e
    for r in rows:
        store.x("UPDATE laws SET alerted=1 WHERE id=?", (r["id"],))
    for b in news:
        store.x("UPDATE bulletins SET sent=1 WHERE id=?", (b["id"],))
    return "alerted %d laws, %d bulletins" % (len(rows), len(news))


def _telegram(text):
    """Through Hermes (`hermes send`, the same bot and home channel MIST speaks on), else
    straight to the bot API with Hermes' token."""
    import shutil
    import subprocess
    exe = shutil.which("hermes") or str(pathlib.Path.home() / ".local" / "bin" / "hermes")
    if os.path.exists(exe):
        r = subprocess.run([exe, "send", "--to", "telegram", "--quiet", "--file", "-"], input=_plain(text),
                           capture_output=True, text=True, timeout=60)
        if r.returncode == 0:
            return
    _bot(text)


def _plain(text):
    """`hermes send` formats for each platform itself, so it gets Markdown-ish text."""
    text = re.sub(r"</?b>", "*", text)
    text = re.sub(r"</?code>", "`", text)
    return html.unescape(text)


def _bot(text):
    env = _hermes_env()
    token, chat = env.get("TELEGRAM_BOT_TOKEN"), env.get("TELEGRAM_HOME_CHANNEL")
    if not token or not chat:
        raise RuntimeError("no Hermes Telegram token/channel in ~/.hermes/.env")
    data = urllib.parse.urlencode({"chat_id": chat, "text": text[:4000], "parse_mode": "HTML",
                                   "disable_web_page_preview": "true"}).encode()
    with urllib.request.urlopen(urllib.request.Request("https://api.telegram.org/bot%s/sendMessage" % token, data=data),
                                timeout=20) as resp:
        if json.loads(resp.read()).get("ok") is not True:
            raise RuntimeError("telegram refused the message")


# ---------------------------------------------------------------------- reading the journal
def paper(r, names, notes=None):
    notes = notes or {}
    return {
        "id": r["id"], "universe": r["universe"], "mind": r["mind"], "author": names.get(r["mind"], "?"),
        "turn": r["turn"], "scope": r["scope"], "statement": r["statement"], "given": json.loads(r["given"] or "{}"),
        "when": r["cond"], "then": r["rule"], "at_least": r["at_least"], "verdict": r["verdict"], "status": r["status"],
        "trials": r["trials"], "passed": r["passed"], "evidence": json.loads(r["evidence"] or "{}"),
        "implied_by": json.loads(r["implied_by"] or "[]"), "cites": json.loads(r["cites"] or "[]"),
        "replications": r["replications"], "replicated_ts": r["replicated_ts"],
        "reach": json.loads(r["reach"]) if r["reach"] else None, "ts": r["ts"], "x": r["x"], "y": r["y"],
        "note": notes.get(r["id"]),
    }


def papers(store, uid=None, every=False, limit=200):
    names = {m["id"]: m["name"] or "unnamed (form %s)" % m["form_name"]
             for m in store.all("SELECT id, name, form_name FROM minds")}
    where, args = [], []
    if uid is not None:
        where.append("universe=?")
        args.append(uid)
    if not every:
        where.append("status IN ('published','overturned')")
    sql = "SELECT * FROM laws%s ORDER BY id DESC LIMIT %d" % (" WHERE " + " AND ".join(where) if where else "", limit)
    notes = {n["law"]: {k: n[k] for k in ("meaning", "accuracy", "why")} for n in store.all("SELECT * FROM law_notes")}
    return [paper(r, names, notes) for r in store.all(sql, args)]
