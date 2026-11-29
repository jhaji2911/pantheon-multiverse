"""SQLite record of every mind, turn, experiment, claim, work and canon."""
from __future__ import annotations

import json
import sqlite3
import threading
import time

from . import config

SCHEMA = """
CREATE TABLE IF NOT EXISTS universes(
  id INTEGER PRIMARY KEY, uplifted_cycle INTEGER, uplifted_ts REAL,
  canon_version INTEGER DEFAULT 0, deaths_since_canon INTEGER DEFAULT 0,
  held_since_canon INTEGER DEFAULT 0, suspended INTEGER DEFAULT 0);
CREATE TABLE IF NOT EXISTS minds(
  id INTEGER PRIMARY KEY AUTOINCREMENT, universe INTEGER, form TEXT, form_name TEXT, name TEXT,
  generation INTEGER, born_cycle INTEGER, born_ts REAL, died_cycle INTEGER, died_ts REAL, cause TEXT,
  turns INTEGER DEFAULT 0, last_turn_ts REAL DEFAULT 0, identity TEXT, beliefs TEXT DEFAULT '[]',
  questions TEXT DEFAULT '[]', reading INTEGER, session TEXT, contamination INTEGER DEFAULT 0);
CREATE TABLE IF NOT EXISTS turns(
  id INTEGER PRIMARY KEY AUTOINCREMENT, mind INTEGER, universe INTEGER, turn INTEGER, cycle INTEGER,
  ts REAL, action TEXT, journal TEXT, detail TEXT, model TEXT, route TEXT, note TEXT, tokens INTEGER, ms INTEGER);
CREATE TABLE IF NOT EXISTS selves(
  id INTEGER PRIMARY KEY AUTOINCREMENT, mind INTEGER, turn INTEGER, identity TEXT, beliefs TEXT,
  questions TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS experiments(
  id INTEGER PRIMARY KEY AUTOINCREMENT, mind INTEGER, universe INTEGER, turn INTEGER, a TEXT, b TEXT,
  contacts INTEGER, light INTEGER, result TEXT, why TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS claims(
  id INTEGER PRIMARY KEY AUTOINCREMENT, mind INTEGER, universe INTEGER, turn INTEGER, statement TEXT,
  test TEXT, predict TEXT, actual TEXT, verdict TEXT, tests_claim INTEGER, support INTEGER DEFAULT 0,
  challenges INTEGER DEFAULT 0, cites TEXT DEFAULT '[]', ts REAL);
CREATE TABLE IF NOT EXISTS works(
  id INTEGER PRIMARY KEY AUTOINCREMENT, mind INTEGER, universe INTEGER, turn INTEGER, kind TEXT,
  title TEXT, body TEXT, cites TEXT DEFAULT '[]', addressed TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS canons(
  id INTEGER PRIMARY KEY AUTOINCREMENT, universe INTEGER, version INTEGER, text TEXT, model TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS usage(
  id INTEGER PRIMARY KEY AUTOINCREMENT, ts REAL, day TEXT, route TEXT, model TEXT, kind TEXT, ok INTEGER,
  tokens INTEGER, allowance REAL, list_cost REAL, ms INTEGER, error TEXT);
CREATE TABLE IF NOT EXISTS chronicles(
  id INTEGER PRIMARY KEY AUTOINCREMENT, universe INTEGER, ts REAL, story TEXT, model TEXT, turns INTEGER);
CREATE TABLE IF NOT EXISTS claim_notes(
  claim INTEGER PRIMARY KEY, meaning TEXT, accuracy TEXT, why TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS plantings(
  id INTEGER PRIMARY KEY AUTOINCREMENT, mind INTEGER, universe INTEGER, turn INTEGER, cycle INTEGER, x INTEGER, y INTEGER,
  tape TEXT, copies INTEGER, note TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS laws(
  id INTEGER PRIMARY KEY AUTOINCREMENT, mind INTEGER, universe INTEGER, turn INTEGER, scope TEXT,
  statement TEXT, given TEXT, cond TEXT, rule TEXT, at_least REAL, verdict TEXT, status TEXT,
  trials INTEGER, passed INTEGER, evidence TEXT, novelty TEXT, implied_by TEXT DEFAULT '[]',
  tests_law INTEGER, cites TEXT DEFAULT '[]', seed INTEGER, replications INTEGER DEFAULT 0,
  replicated_ts REAL, reach TEXT, alerted INTEGER DEFAULT 0, ts REAL, x INTEGER, y INTEGER);
CREATE INDEX IF NOT EXISTS laws_u ON laws(universe, status);
CREATE TABLE IF NOT EXISTS law_notes(
  law INTEGER PRIMARY KEY, meaning TEXT, accuracy TEXT, why TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS bulletins(
  id INTEGER PRIMARY KEY AUTOINCREMENT, key TEXT UNIQUE, ts REAL, kind TEXT, universe INTEGER, text TEXT,
  sent INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS minds_u ON minds(universe);
CREATE INDEX IF NOT EXISTS turns_m ON turns(mind);
CREATE INDEX IF NOT EXISTS usage_day ON usage(day, route);
"""


def today():
    return time.strftime("%Y-%m-%d")


class Store:
    def __init__(self, path):
        self.path = str(path)
        self.lock = threading.RLock()
        self.db = sqlite3.connect(self.path, check_same_thread=False)
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA journal_mode=WAL")
        self.db.executescript(SCHEMA)
        cols = {r[1] for r in self.db.execute("PRAGMA table_info(minds)")}
        for col, decl in (("body", "TEXT"), ("home_x", "INTEGER"), ("home_y", "INTEGER"), ("copies", "INTEGER")):
            if col not in cols:
                self.db.execute("ALTER TABLE minds ADD COLUMN %s %s" % (col, decl))   # where and how it lives now
        for table in ("works", "claims"):                                           # where each was made
            have = {r[1] for r in self.db.execute("PRAGMA table_info(%s)" % table)}
            for col in ("x", "y"):
                if col not in have:
                    self.db.execute("ALTER TABLE %s ADD COLUMN %s INTEGER" % (table, col))
            # made before places were recorded: stand them where their author lived
            self.db.execute("UPDATE %s SET x = (SELECT home_x FROM minds WHERE minds.id = %s.mind), "
                            "y = (SELECT home_y FROM minds WHERE minds.id = %s.mind) WHERE x IS NULL" % (table, table, table))
        self.db.commit()

    def x(self, sql, args=()):
        with self.lock:
            cur = self.db.execute(sql, args)
            self.db.commit()
            return cur.lastrowid

    def all(self, sql, args=()):
        with self.lock:
            return [dict(r) for r in self.db.execute(sql, args).fetchall()]

    def one(self, sql, args=()):
        rows = self.all(sql, args)
        return rows[0] if rows else None

    # ------------------------------------------------------------ universes
    def universe(self, uid):
        return self.one("SELECT * FROM universes WHERE id=?", (uid,))

    def minded(self):
        return [r["id"] for r in self.all("SELECT id FROM universes ORDER BY id")]

    def uplift(self, uid, cycle):
        self.x("INSERT OR IGNORE INTO universes(id, uplifted_cycle, uplifted_ts) VALUES (?,?,?)", (uid, cycle, time.time()))

    # ------------------------------------------------------------ minds
    def living(self, uid=None):
        if uid is None:
            return self.all("SELECT * FROM minds WHERE died_ts IS NULL ORDER BY id")
        return self.all("SELECT * FROM minds WHERE died_ts IS NULL AND universe=? ORDER BY id", (uid,))

    def mind(self, mid):
        return self.one("SELECT * FROM minds WHERE id=?", (mid,))

    def birth(self, uid, form, form_name, generation, cycle, session, body=None):
        return self.x("INSERT INTO minds(universe, form, form_name, generation, born_cycle, born_ts, session, body) "
                      "VALUES (?,?,?,?,?,?,?,?)", (uid, form, form_name, generation, cycle, time.time(), session,
                                                   json.dumps(body) if body else None))

    def death(self, mid, cycle, cause):
        m = self.mind(mid)
        self.x("UPDATE minds SET died_cycle=?, died_ts=?, cause=? WHERE id=?", (cycle, time.time(), cause, mid))
        self.x("UPDATE universes SET deaths_since_canon = deaths_since_canon + 1 WHERE id=?", (m["universe"],))

    def update_self(self, mid, turn, name=None, identity=None, beliefs=None, questions=None):
        m = self.mind(mid)
        changed = False
        if name and not m["name"]:
            self.x("UPDATE minds SET name=? WHERE id=?", (name[:40], mid))
        if identity is not None and identity != m["identity"]:
            self.x("UPDATE minds SET identity=? WHERE id=?", (identity[:400], mid))
            changed = True
        if beliefs is not None:
            new = json.dumps([str(b)[:300] for b in beliefs][:8])
            if new != m["beliefs"]:
                self.x("UPDATE minds SET beliefs=? WHERE id=?", (new, mid))
                changed = True
        if questions is not None:
            new = json.dumps([str(q)[:300] for q in questions][:6])
            if new != m["questions"]:
                self.x("UPDATE minds SET questions=? WHERE id=?", (new, mid))
                changed = True
        if changed:
            m = self.mind(mid)
            self.x("INSERT INTO selves(mind, turn, identity, beliefs, questions, ts) VALUES (?,?,?,?,?,?)",
                   (mid, turn, m["identity"], m["beliefs"], m["questions"], time.time()))

    def place(self, mid, me):
        """Record a mind's current form, body, home and how many patterns carry it."""
        self.x("UPDATE minds SET form=?, form_name=?, body=?, home_x=?, home_y=?, copies=? WHERE id=?",
               (me["form"], me["name"], json.dumps(me["body"]), me["home"]["x"], me["home"]["y"], me["copies"], mid))

    def capacity(self, uid):
        """How many minds a universe can hold now: a base, plus more as its minds' knowledge
        and works accumulate, up to the ceiling."""
        held = self.one("SELECT COUNT(*) AS n FROM claims WHERE universe=? AND verdict='held'", (uid,))["n"] \
            + self.one("SELECT COUNT(*) AS n FROM laws WHERE universe=? AND status='published'", (uid,))["n"]
        works = self.one("SELECT COUNT(*) AS n FROM works WHERE universe=? AND kind != 'speech'", (uid,))["n"]
        return min(config.MINDS_MAX, config.MINDS_PER_UNIVERSE + held // 2 + works // 3)

    # ------------------------------------------------------------ usage
    def log_usage(self, route, model, kind, ok, tokens, allowance, list_cost, ms, error):
        self.x("INSERT INTO usage(ts, day, route, model, kind, ok, tokens, allowance, list_cost, ms, error) "
               "VALUES (?,?,?,?,?,?,?,?,?,?,?)",
               (time.time(), today(), route, model, kind, int(bool(ok)), tokens, allowance, list_cost, ms, error))

    def deep_spent_today(self):
        """Deep calls and allowance today; `calls` counts the minds' own deep work only (the
        Chronicler has its own call cap), allowance counts everything."""
        r = self.one("SELECT COALESCE(SUM(kind != 'chronicle'),0) AS calls, COALESCE(SUM(kind = 'chronicle'),0) AS chronicle, "
                     "COALESCE(SUM(allowance),0) AS allowance FROM usage WHERE day=? AND route='deep'", (today(),))
        return {"calls": r["calls"], "chronicle_calls": r["chronicle"], "allowance": r["allowance"]}

    def usage_today(self):
        return self.all("SELECT route, model, COUNT(*) AS calls, SUM(ok) AS ok, SUM(tokens) AS tokens, "
                        "SUM(allowance) AS allowance FROM usage WHERE day=? GROUP BY route, model "
                        "ORDER BY route, calls DESC", (today(),))
