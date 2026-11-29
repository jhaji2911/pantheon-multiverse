"""python3 -m minds.ask <question> — Pantheon in plain text, for Hermes (MIST on Telegram) or a shell.

Read-only. It opens the minds record read-only and only GETs the engine, so asking can never
change a universe.

  overview                  the multiverse, the minded universes, the journal (default)
  news [HOURS]              what happened in the last HOURS (default 24): laws, overturnings,
                            canons, births and deaths
  journal [UNIVERSE] [all]  published laws (newest first); "all" includes refuted and known
  law ID                    one law in full: rule, evidence, novelty, replications, reach
  universe ID               a universe: physics, life, minds, latest chronicle, canon
  multiverse                every universe: status, lineage, how it differs from its parent
  minds [UNIVERSE]          the living minds
  mind NAME|ID              one mind: who it takes itself to be, beliefs, recent thoughts, work
  works [UNIVERSE]          what minds have made
  chronicle UNIVERSE        the Chronicler's latest account (written for observers)
  search TEXT               laws, works, journals and chronicles that mention TEXT
"""
from __future__ import annotations

import json
import sqlite3
import sys
import time
import urllib.request

from . import config


def db():
    c = sqlite3.connect("file:%s?mode=ro" % config.DB_PATH, uri=True, timeout=10)
    c.row_factory = sqlite3.Row
    return c


def rows(sql, args=()):
    with db() as c:
        return [dict(r) for r in c.execute(sql, args).fetchall()]


def one(sql, args=()):
    r = rows(sql, args)
    return r[0] if r else None


def engine(path):
    try:
        with urllib.request.urlopen(config.ENGINE + "/api/" + path, timeout=15) as resp:
            return json.loads(resp.read())
    except Exception as e:                                           # noqa: BLE001
        return {"error": "pantheond unreachable (%s)" % e}


def names():
    return {m["id"]: m["name"] or "unnamed (form %s)" % m["form_name"] for m in rows("SELECT id, name, form_name FROM minds")}


def ago(ts):
    if not ts:
        return "?"
    s = time.time() - ts
    for unit, n in (("d", 86400), ("h", 3600), ("m", 60)):
        if s >= n:
            return "%d%s ago" % (s // n, unit)
    return "just now"


def law_line(r, who):
    how = ("held in %s/%s arena trials" % (r["passed"], r["trials"]) if r["scope"] == "arena"
           else "%s cases" % r["trials"])
    reach = json.loads(r["reach"]) if r["reach"] else None
    extra = "; holds in %d/%d other universes" % (len(reach["held"]), reach["tried"]) if reach else ""
    return "#%d [%s] U%d, %s, %s: %s\n    rule: %s  (%s, replicated %d×%s)" % (
        r["id"], r["status"], r["universe"], who.get(r["mind"], "?"), ago(r["ts"]), r["statement"][:300],
        r["rule"][:200], how, r["replications"] or 0, extra)


# ---------------------------------------------------------------------- questions
def overview(_args):
    mv = engine("multiverse")
    out = []
    if "error" in mv:
        out.append(mv["error"])
    else:
        us = mv["universes"]
        by = {}
        for u in us:
            by[u["status"]] = by.get(u["status"], 0) + 1
        primordial = [u for u in us if u["parent"] is None]
        out.append("MULTIVERSE: %d universes (%s), %d running, %.0f epochs/s on %d threads. %d began from fresh random "
                   "physics; %d of those ever came alive." % (
                       len(us), ", ".join("%d %s" % (n, k) for k, n in sorted(by.items())),
                       sum(1 for u in us if u["active"]), mv["epochs_per_sec"], mv["threads"], len(primordial),
                       sum(1 for u in primordial if u["ever_alive"])))
    who = names()
    for u in rows("SELECT * FROM universes ORDER BY id"):
        living = rows("SELECT * FROM minds WHERE universe=? AND died_ts IS NULL", (u["id"],))
        dead = one("SELECT COUNT(*) AS n FROM minds WHERE universe=? AND died_ts IS NOT NULL", (u["id"],))["n"]
        pub = one("SELECT COUNT(*) AS n FROM laws WHERE universe=? AND status='published'", (u["id"],))["n"]
        out.append("U%d: %d minds living (%s), %d dead, generation %s, canon v%d, %d published laws%s" % (
            u["id"], len(living), ", ".join(m["name"] or "unnamed" for m in living) or "none", dead,
            (one("SELECT MAX(generation) AS g FROM minds WHERE universe=?", (u["id"],)) or {}).get("g"),
            u["canon_version"], pub, " (suspended)" if u["suspended"] else ""))
    counts = {r["status"]: r["n"] for r in rows("SELECT status, COUNT(*) AS n FROM laws GROUP BY status")}
    out.append("JOURNAL: %s" % (", ".join("%d %s" % (n, k) for k, n in sorted(counts.items())) or "no laws stated yet"))
    for r in rows("SELECT * FROM laws WHERE status IN ('published','overturned') ORDER BY id DESC LIMIT 5"):
        out.append("  " + law_line(r, who))
    return "\n".join(out)


def news(args):
    hours = float(args[0]) if args else 24.0
    since = time.time() - hours * 3600
    who = names()
    out = ["SINCE %s (last %g h):" % (time.strftime("%d %b %H:%M", time.localtime(since)), hours)]
    for r in rows("SELECT * FROM laws WHERE ts > ? AND status IN ('published','overturned') ORDER BY id", (since,)):
        out.append("NEW LAW " + law_line(r, who))
    for r in rows("SELECT * FROM laws WHERE status='overturned' AND replicated_ts > ? ORDER BY id", (since,)):
        out.append("OVERTURNED #%d (U%d): %s" % (r["id"], r["universe"], r["statement"][:200]))
    tried = rows("SELECT status, COUNT(*) AS n FROM laws WHERE ts > ? GROUP BY status", (since,))
    if tried:
        out.append("Laws stated: " + ", ".join("%d %s" % (t["n"], t["status"]) for t in tried))
    for c in rows("SELECT * FROM canons c WHERE ts > ? AND version = (SELECT MAX(version) FROM canons WHERE universe=c.universe) "
                  "ORDER BY universe", (since,)):
        n = one("SELECT COUNT(*) AS n FROM canons WHERE universe=? AND ts > ?", (c["universe"], since))["n"]
        out.append("CANON U%d now v%d (%d passed on in this window): %s" % (
            c["universe"], c["version"], n, c["text"][:500].replace("\n", " ")))
    born = rows("SELECT * FROM minds WHERE born_ts > ?", (since,))
    died = rows("SELECT * FROM minds WHERE died_ts > ?", (since,))
    if born or died:
        out.append("%d minds arose, %d died. Deaths: %s" % (len(born), len(died), "; ".join(
            "%s (U%d): %s" % (m["name"] or "unnamed", m["universe"], m["cause"]) for m in died[:8]) or "none"))
    for w in rows("SELECT * FROM works WHERE ts > ? AND kind != 'speech' ORDER BY id DESC LIMIT 5", (since,)):
        out.append('WORK #%d %s "%s" by %s (U%d)' % (w["id"], w["kind"], w["title"], who.get(w["mind"], "?"), w["universe"]))
    acts = rows("SELECT action, COUNT(*) AS n FROM turns WHERE ts > ? GROUP BY action ORDER BY n DESC", (since,))
    if acts:
        out.append("Turns lived: " + ", ".join("%s %d" % (a["action"], a["n"]) for a in acts))
    return "\n".join(out) if len(out) > 1 else out[0] + " nothing on the record."


def journal(args):
    uid = next((int(a) for a in args if a.isdigit()), None)
    every = "all" in args
    where = ["1=1"] + (["universe=%d" % uid] if uid is not None else []) + ([] if every else ["status IN ('published','overturned')"])
    rs = rows("SELECT * FROM laws WHERE %s ORDER BY id DESC LIMIT 30" % " AND ".join(where))
    who = names()
    return "\n".join(law_line(r, who) for r in rs) or "No laws on the record yet."


def law(args):
    r = one("SELECT * FROM laws WHERE id=?", (int(args[0]),)) if args and args[0].isdigit() else None
    if not r:
        return "No such law."
    who = names()
    g, ev = json.loads(r["given"]), json.loads(r["evidence"] or "{}")
    out = [law_line(r, who), "Statement: " + r["statement"]]
    if r["scope"] == "contact":
        out.append("Given: a %s, b %s, light %s-%s, contacts %s-%s%s" % (
            g["a"]["kind"], g["b"]["kind"], g["light"][0], g["light"][1], g["contacts"][0], g["contacts"][1],
            "; when " + r["cond"] if r["cond"] else ""))
        if ev.get("counterexample"):
            c = ev["counterexample"]
            out.append("Refuted by: a=%s b=%s light %d → a2=%s b2=%s" % (c["a"], c["b"], c["light"], c["a2"], c["b2"]))
        if ev.get("forbids"):
            out.append("What made it new: it forbids an outcome no earlier law forbade (b2=%s)" % ev["forbids"]["b2"][:16])
        if ev.get("overturned_by"):
            out.append("Overturned by: %s" % ev["overturned_by"])
    else:
        out.append("Arena: %s ground, light %s, %d epochs on %dx%d; kinds placed: %d" % (
            g["ground"], g["light"] if g["light"] is not None else "world", g["epochs"], g["size"], g["size"], len(g["place"])))
        for t in ev.get("trials", [])[:6]:
            out.append("  trial: %s → %s" % ("held" if t["held"] else "failed", " | ".join(
                "kind %d: %s" % (k, "→".join(str(x) for x in s[::4] + s[-1:])) for k, s in enumerate(t["kin"]))))
    if r["implied_by"] and json.loads(r["implied_by"]):
        out.append("Not new: follows from %s" % ", ".join("#%d" % i for i in json.loads(r["implied_by"])))
    reach = json.loads(r["reach"]) if r["reach"] else None
    if reach:
        out.append("Reach: holds in U%s; fails in U%s" % (",".join(map(str, reach["held"])) or "-",
                                                        ",".join(map(str, reach["refuted"])) or "-"))
    note = one("SELECT * FROM law_notes WHERE law=?", (r["id"],)) if _has("law_notes") else None
    if note:
        out.append("Chronicler (knows the true physics): %s [%s] %s" % (note["meaning"], note["accuracy"], note["why"]))
    return "\n".join(out)


def _has(table):
    return bool(one("SELECT name FROM sqlite_master WHERE type='table' AND name=?", (table,)))


def universe(args):
    if not args or not args[0].isdigit():
        return "Which universe? (a number)"
    uid = int(args[0])
    u = engine("universe/%d" % uid)
    if "error" in u:
        return u["error"]
    laws = u["laws"]
    out = ["U%d: %s, epoch %d, %s. Parent: %s%s. %d recurring forms now, %d ever." % (
        uid, u["status"], u["epoch"], "running" if u["active"] else "frozen (%s)" % u.get("fate"),
        "U%d" % u["parent"] if u["parent"] is not None else "none (fresh physics)",
        " (branched: %s)" % u["origin"] if u.get("origin") else "", u["forms"], u["forms_known"])]
    out.append("Physics: %d instruction kinds, tape %d, steps %d, contact %d‰, mutation %d ppm, radius %d, %d suns, ambient %d, "
               "seasons %s" % (len(laws["symbols"]), laws["tape_len"], laws["step_limit"], laws["contact_permille"],
                               laws["mutation_ppm"], laws["radius"], len(laws["suns"]), laws["ambient"], laws["season"] or "none"))
    out.append("Turning points: " + "; ".join("epoch %d %s" % (m["epoch"], m["text"]) for m in u["milestones"][:8]))
    out.append("Most numerous: " + ", ".join("%s ×%d" % (f["name"], f["count"]) for f in u["forms_alive"][:6]))
    if one("SELECT id FROM universes WHERE id=?", (uid,)):
        out.append(minds([str(uid)]))
        c = one("SELECT * FROM chronicles WHERE universe=? ORDER BY id DESC LIMIT 1", (uid,))
        if c:
            out.append("Latest chronicle (%s): %s" % (ago(c["ts"]), c["story"][:1200]))
        k = one("SELECT * FROM canons WHERE universe=? ORDER BY version DESC LIMIT 1", (uid,))
        if k:
            out.append("Canon v%d: %s" % (k["version"], k["text"][:800]))
    else:
        out.append("No minds have arisen here.")
    return "\n".join(out)


def multiverse(_args):
    mv = engine("multiverse")
    if "error" in mv:
        return mv["error"]
    return "\n".join("U%d %s%s epoch %d score %.1f parent %s%s" % (
        u["id"], u["status"], "" if u["active"] else " (frozen: %s)" % u.get("fate"), u["epoch"], u["score"] or 0,
        "U%d" % u["parent"] if u["parent"] is not None else "-", " — " + u["origin"] if u.get("origin") else "")
        for u in mv["universes"])


def minds(args):
    uid = int(args[0]) if args and args[0].isdigit() else None
    ms = rows("SELECT * FROM minds WHERE died_ts IS NULL%s ORDER BY universe, id" % (" AND universe=%d" % uid if uid is not None else ""))
    out = []
    for m in ms:
        t = one("SELECT action, journal FROM turns WHERE mind=? AND action != 'passage' ORDER BY id DESC LIMIT 1", (m["id"],))
        out.append("%s (#%d, U%d, gen %d, turn %d/%d, %s copies): %s%s" % (
            m["name"] or "unnamed", m["id"], m["universe"], m["generation"], m["turns"], config.LIFESPAN_TURNS, m["copies"],
            m["identity"] or "(no identity yet)", "\n    last: %s — %s" % (t["action"], (t["journal"] or "")[:200]) if t else ""))
    return "\n".join(out) or "No living minds."


def mind(args):
    key = " ".join(args).strip()
    m = one("SELECT * FROM minds WHERE id=?", (int(key),)) if key.isdigit() else \
        one("SELECT * FROM minds WHERE lower(name)=lower(?) ORDER BY died_ts IS NOT NULL, id DESC", (key,))
    if not m:
        return "No mind called %r." % key
    out = ["%s (#%d) of U%d, generation %d, %s, %d turns. Identity: %s" % (
        m["name"] or "unnamed", m["id"], m["universe"], m["generation"],
        "alive" if m["died_ts"] is None else "died: %s" % m["cause"], m["turns"], m["identity"] or "-")]
    out.append("Believes: " + "; ".join(json.loads(m["beliefs"] or "[]")))
    out.append("Wonders: " + "; ".join(json.loads(m["questions"] or "[]")))
    selves = rows("SELECT turn, identity FROM selves WHERE mind=? AND identity IS NOT NULL ORDER BY id", (m["id"],))
    if len(selves) > 1:
        out.append("How it changed: " + " → ".join("t%d: %s" % (s["turn"], s["identity"][:90]) for s in selves[-4:]))
    for t in rows("SELECT * FROM turns WHERE mind=? ORDER BY id DESC LIMIT 6", (m["id"],))[::-1]:
        d = json.loads(t["detail"] or "{}")
        out.append("  turn %s %s: %s — %s" % (t["turn"], t["action"], (t["journal"] or "")[:200], (d.get("outcome") or "")[:160]))
    who = names()
    for r in rows("SELECT * FROM laws WHERE mind=? ORDER BY id DESC LIMIT 5", (m["id"],)):
        out.append("  " + law_line(r, who))
    for w in rows("SELECT * FROM works WHERE mind=? AND kind != 'speech' ORDER BY id DESC LIMIT 3", (m["id"],)):
        out.append('  work #%d %s "%s": %s' % (w["id"], w["kind"], w["title"], w["body"][:200].replace("\n", " / ")))
    return "\n".join(out)


def works(args):
    uid = int(args[0]) if args and args[0].isdigit() else None
    who = names()
    ws = rows("SELECT * FROM works WHERE kind != 'speech'%s ORDER BY id DESC LIMIT 12" % (" AND universe=%d" % uid if uid is not None else ""))
    return "\n\n".join('#%d %s "%s" by %s (U%d, %s):\n%s' % (
        w["id"], w["kind"], w["title"], who.get(w["mind"], "?"), w["universe"], ago(w["ts"]), w["body"][:700]) for w in ws) or "No works yet."


def chronicle(args):
    uid = int(args[0]) if args and args[0].isdigit() else None
    c = one("SELECT * FROM chronicles%s ORDER BY id DESC LIMIT 1" % (" WHERE universe=%d" % uid if uid is not None else ""))
    return "U%d, %s:\n%s" % (c["universe"], ago(c["ts"]), c["story"]) if c else "No chronicle yet."


def search(args):
    q = "%" + " ".join(args) + "%"
    who = names()
    out = [law_line(r, who) for r in rows("SELECT * FROM laws WHERE statement LIKE ? OR rule LIKE ? ORDER BY id DESC LIMIT 8", (q, q))]
    out += ['work #%d "%s" by %s: %s' % (w["id"], w["title"], who.get(w["mind"], "?"), w["body"][:200])
            for w in rows("SELECT * FROM works WHERE title LIKE ? OR body LIKE ? ORDER BY id DESC LIMIT 6", (q, q))]
    out += ["%s turn %d: %s" % (who.get(t["mind"], "?"), t["turn"], t["journal"][:240])
            for t in rows("SELECT * FROM turns WHERE journal LIKE ? ORDER BY id DESC LIMIT 6", (q,))]
    out += ["chronicle U%d: …%s…" % (c["universe"], c["story"][:300])
            for c in rows("SELECT * FROM chronicles WHERE story LIKE ? ORDER BY id DESC LIMIT 2", (q,))]
    return "\n".join(out) or "Nothing mentions that."


COMMANDS = {"overview": overview, "news": news, "journal": journal, "law": law, "universe": universe,
            "multiverse": multiverse, "minds": minds, "mind": mind, "works": works, "chronicle": chronicle, "search": search}


def main(argv):
    cmd, args = (argv[1], argv[2:]) if len(argv) > 1 else ("overview", [])
    if cmd in ("-h", "--help", "help") or cmd not in COMMANDS:
        print(__doc__)
        return 0 if cmd in ("-h", "--help", "help") else 2
    print(COMMANDS[cmd](args))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
