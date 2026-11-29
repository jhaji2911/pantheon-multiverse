"""Read-only JSON API over the minds record, for the observatory (GET only)."""
from __future__ import annotations

import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from . import config, journal


def universe_view(store, uid):
    u = store.universe(uid)
    threshold = "%d epochs of evolution after abiogenesis, complex for 16 censuses, %d+ forms of %d+ copies" % (
        config.UPLIFT_AFTER_LIFE, config.UPLIFT_MIN_FORMS, config.MIND_FORM_MIN)
    if not u:
        return {"uplifted": False, "threshold": threshold}
    names = {m["id"]: (m["name"] or "unnamed (form %s)" % m["form_name"])
             for m in store.all("SELECT id, name, form_name FROM minds WHERE universe=?", (uid,))}
    minds = []
    for m in store.all("SELECT * FROM minds WHERE universe=? ORDER BY died_ts IS NOT NULL, id DESC", (uid,)):
        journal = store.all("SELECT turn, action, journal, model, route, note FROM turns WHERE mind=? AND action != 'passage' ORDER BY id DESC LIMIT 12", (m["id"],))
        selves = store.all("SELECT turn, identity FROM selves WHERE mind=? AND identity IS NOT NULL ORDER BY id", (m["id"],))
        passages = [{"turn": t["turn"], "cycle": t["cycle"], "text": json.loads(t["detail"] or "{}").get("outcome")}
                    for t in store.all("SELECT turn, cycle, detail FROM turns WHERE mind=? AND action='passage' ORDER BY id", (m["id"],))]
        minds.append({
            "home": [m["home_x"], m["home_y"]] if m["home_x"] is not None else None, "copies": m["copies"],
            "body": json.loads(m["body"]) if m["body"] else None, "passages": passages,
            "id": m["id"], "name": m["name"], "form": m["form"], "form_name": m["form_name"],
            "generation": m["generation"], "turns": m["turns"], "alive": m["died_ts"] is None, "cause": m["cause"],
            "born_cycle": m["born_cycle"], "died_cycle": m["died_cycle"], "identity": m["identity"],
            "beliefs": json.loads(m["beliefs"] or "[]"), "questions": json.loads(m["questions"] or "[]"),
            "selves": selves, "contamination": m["contamination"],
            "journal": [{"turn": t["turn"], "action": t["action"], "text": t["journal"], "model": t["model"],
                         "route": t["route"], "note": t["note"]} for t in journal],
        })
    cited = {}
    for row in store.all("SELECT cites FROM works WHERE universe=? UNION ALL SELECT cites FROM claims WHERE universe=?", (uid, uid)):
        for c in json.loads(row["cites"] or "[]"):
            cited[c] = cited.get(c, 0) + 1
    notes = {n["claim"]: n for n in store.all("SELECT * FROM claim_notes")}
    claims = [{
        "note": {k: notes[c["id"]][k] for k in ("meaning", "accuracy", "why")} if c["id"] in notes else None,
        "cites": json.loads(c["cites"] or "[]"), "mind": c["mind"], "x": c["x"], "y": c["y"],
        "id": c["id"], "author": names.get(c["mind"], "?"), "turn": c["turn"], "statement": c["statement"],
        "test": json.loads(c["test"]), "predict": json.loads(c["predict"]), "actual": json.loads(c["actual"]),
        "verdict": c["verdict"], "tests_claim": c["tests_claim"], "support": c["support"], "challenges": c["challenges"],
    } for c in store.all("SELECT * FROM claims WHERE universe=? ORDER BY id DESC LIMIT 200", (uid,))]
    works = [{
        "id": w["id"], "author": names.get(w["mind"], "?"), "turn": w["turn"], "kind": w["kind"], "title": w["title"],
        "body": w["body"], "cites": json.loads(w["cites"] or "[]"), "cited_by": cited.get(w["id"], 0), "to": w["addressed"],
        "mind": w["mind"], "x": w["x"], "y": w["y"],
    } for w in store.all("SELECT * FROM works WHERE universe=? ORDER BY id DESC LIMIT 200", (uid,))]
    canons = store.all("SELECT version, text, model, ts FROM canons WHERE universe=? ORDER BY version DESC", (uid,))
    experiments = store.one("SELECT COUNT(*) AS n FROM experiments WHERE universe=?", (uid,))["n"]
    recent = []
    for e in store.all("SELECT * FROM experiments WHERE universe=? ORDER BY id DESC LIMIT 40", (uid,)):
        r = json.loads(e["result"])
        recent.append({"id": e["id"], "author": names.get(e["mind"], "?"), "mind": e["mind"], "turn": e["turn"],
                       "contacts": e["contacts"], "light": e["light"], "why": e["why"],
                       "a_before": r["a_before"], "b_before": r["b_before"], "a_after": r["a_after"],
                       "b_after": r["b_after"], "steps": r["steps"]})
    chron = store.all("SELECT story, model, ts, turns FROM chronicles WHERE universe=? ORDER BY id DESC LIMIT 6", (uid,))
    laws = journal.papers(store, uid, every=True, limit=120)
    return {"uplifted": True, "uplifted_cycle": u["uplifted_cycle"], "suspended": bool(u["suspended"]),
            "threshold": threshold, "minds": minds, "claims": claims, "works": works, "canons": canons,
            "experiments": experiments, "recent_experiments": recent, "chronicles": chron, "laws": laws,
            "capacity": store.capacity(uid), "capacity_max": config.MINDS_MAX,
            "plantings": [{**p_, "tape": json.loads(p_["tape"]), "author": names.get(p_["mind"], "?")}
                          for p_ in store.all("SELECT id, mind, turn, cycle, x, y, tape, copies, note, ts FROM plantings WHERE universe=? ORDER BY id DESC LIMIT 100", (uid,))],
            "generations": (store.one("SELECT MAX(generation) AS g FROM minds WHERE universe=?", (uid,)) or {}).get("g")}


def status(store, world_state):
    spent = store.deep_spent_today()
    return {
        "ok": True, "running": world_state.get("running", False), "last_sweep": world_state.get("last_sweep"),
        "last_error": world_state.get("last_error"), "living": len(store.living()), "minded": store.minded(),
        "deep_today": {**spent, "cap_calls": config.DEEP_DAILY_CALLS, "cap_chronicle_calls": config.CHRONICLE_DAILY_CALLS,
                       "cap_allowance": config.DEEP_DAILY_ALLOWANCE},
        "usage_today": store.usage_today(), "free_models": config.FREE_MODELS, "deep_models": config.DEEP_MODELS,
    }


def serve(store, world_state, port=None):
    port = port or config.PORT

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def _send(self, code, obj):
            body = json.dumps(obj).encode()
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Access-Control-Allow-Origin", "*")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            parts = self.path.split("?")[0].strip("/").split("/")
            try:
                if parts == ["api", "status"]:
                    return self._send(200, status(store, world_state))
                if parts == ["api", "journal"]:
                    q = dict(x.split("=", 1) for x in (self.path.split("?", 1)[1:] or [""])[0].split("&") if "=" in x)
                    uid = int(q["universe"]) if q.get("universe", "").isdigit() else None
                    every = q.get("all") == "1"
                    return self._send(200, {"papers": journal.papers(store, uid, every=every),
                                            "counts": {r["status"]: r["n"] for r in store.all(
                                                "SELECT status, COUNT(*) AS n FROM laws GROUP BY status")}})
                if len(parts) == 3 and parts[:2] == ["api", "universe"] and parts[2].isdigit():
                    return self._send(200, universe_view(store, int(parts[2])))
                return self._send(404, {"error": "no such endpoint"})
            except Exception as e:                                   # noqa: BLE001
                return self._send(500, {"error": str(e)})

    httpd = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    t = threading.Thread(target=httpd.serve_forever, daemon=True)
    t.start()
    return httpd
