"""python3 -m minds run | once | status

  run      serve the minds API and live: sweep for arising/dying minds and canons, and keep
           CONCURRENCY minds thinking at once, longest-waiting first (each mind waits at
           least TURN_GAP seconds between its turns)
  once     one sweep and at most one turn, printed
  status   today's model usage and the living
"""
from __future__ import annotations

import json
import sys
import time
import traceback
from concurrent.futures import ThreadPoolExecutor

from . import config
from .engine import Engine, EngineError
from . import chronicle, journal
from .life import World
from .llm import Router
from .server import serve, status
from .store import Store


def build():
    config.DATA.mkdir(parents=True, exist_ok=True)
    store = Store(config.DB_PATH)
    return store, World(store, Engine(), Router(store))


def sweep(world, log):
    for h in world.tend():
        log("· " + h)
    for uid in world.store.minded():
        v = world.maybe_canon(uid)
        if v:
            log("· U%d passed on canon v%d" % (uid, v))
    for what in (journal.replicate(world.store, world.engine), journal.observe(world.store, world.engine),
                 journal.herald(world.store)):
        if what:
            log("· journal: " + what)


def live_turn(world, m, log):
    try:
        r = world.turn(m)
        log("  %s → %s" % (m["name"] or "mind %d" % m["id"], json.dumps(r)[:300]))
    except Exception:                                                # noqa: BLE001
        log("! turn of mind %d: %s" % (m["id"], traceback.format_exc(limit=3)))


def write_chronicle(world, uid, log):
    try:
        cid = chronicle.write(world.store, world.engine, world.router, uid)
        log("· U%d chronicle %s" % (uid, "#%d written" % cid if cid else "failed"))
    except Exception:                                                # noqa: BLE001
        log("! chronicle of U%d: %s" % (uid, traceback.format_exc(limit=3)))


def step(world, state, log):
    """One sweep and at most one turn (for `once`)."""
    sweep(world, log)
    m = world.next_mind()
    if m:
        live_turn(world, m, log)


def main(argv):
    cmd = argv[1] if len(argv) > 1 else "run"
    store, world = build()
    state = {"running": False}
    log = lambda s: print(time.strftime("%H:%M:%S"), s, flush=True)  # noqa: E731
    if cmd == "status":
        print(json.dumps(status(store, state), indent=1))
        return 0
    if cmd == "once":
        step(world, state, log)
        return 0
    if cmd != "run":
        print(__doc__)
        return 2
    serve(store, state)
    log("minds: API on http://127.0.0.1:%d, engine %s, %d at once" % (config.PORT, config.ENGINE, config.CONCURRENCY))
    state["running"] = True
    pool = ThreadPoolExecutor(max_workers=config.CONCURRENCY)
    thinking = {}                                                    # mind id -> future
    while True:
        try:
            sweep(world, log)
            for mid in [k for k, f in thinking.items() if f.done()]:
                del thinking[mid]
            for uid in world.store.minded():
                key = "chronicle-%d" % uid
                u = world.store.universe(uid)
                if key not in thinking and not u["suspended"] and len(thinking) < config.CONCURRENCY \
                        and chronicle.due(world.store, uid):
                    thinking[key] = pool.submit(write_chronicle, world, uid, log)
            for m in world.ready_minds(exclude=set(thinking), gap=config.TURN_GAP_SECONDS):
                if len(thinking) >= config.CONCURRENCY:
                    break
                thinking[m["id"]] = pool.submit(live_turn, world, m, log)
            state["last_sweep"] = time.time()
            state["last_error"] = None
        except EngineError as e:
            state["last_error"] = str(e)
            log("! engine: %s" % e)
            time.sleep(10)
        except Exception as e:                                       # noqa: BLE001
            state["last_error"] = "%s: %s" % (type(e).__name__, e)
            log("! %s" % traceback.format_exc(limit=3))
        time.sleep(3)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
