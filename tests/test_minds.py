"""Offline tests for the minds layer: a fake universe, a fake model, a real store."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from minds import config                      # noqa: E402
from minds.engine import EngineError          # noqa: E402
from minds.life import World, outside_words   # noqa: E402
from minds.llm import Router, json_object     # noqa: E402
from minds.store import Store                 # noqa: E402

N = 32  # values per form in the fake universe

A = "a" * 16
B = "b" * 16


class FakeEngine:
    """One complex universe (id 3). A form's body is a list of N equal values. Lab law: b
    becomes a copy of a. `successors` maps a vanished body to the form now carrying it."""

    def __init__(self):
        self.counts = {A: 200, B: 90}
        self.bodies = {A: [7] * N, B: [9] * N}
        self.successors = {}
        self.status = "complex"
        self.labs = []

    def act(self, uid, author, x, y, tape, copies, note):
        self.acts = getattr(self, "acts", []) + [(uid, author, x, y, tape, copies)]
        return {"queued": True}

    def pace(self, uid, every):
        self.paced = (uid, every)

    def body(self, form):
        return self.bodies.setdefault(form, [ord(form[0]) % 256] * N)

    def multiverse(self):
        return {"universes": [{"id": 3, "active": True, "status": self.status, "score": 4.0, "epoch": 50000,
                               "branch_epoch": 0, "firsts": [{"kind": "abiogenesis", "epoch": 1000}]}]}

    def universe(self, uid):
        return {"epoch": 5000, "forms_alive": [{"id": k, "name": k[:6], "count": v} for k, v in self.counts.items() if v],
                "milestones": [{"epoch": 1000, "kind": "abiogenesis", "text": "life began"}],
                "laws": {"tape_len": N, "heads_from_tape": False, "null": 0, "step_limit": 4096,
                         "symbols": [{"op": "r→w", "bytes": [46], "meaning": "copy byte under read head to write head"}]}}

    def form(self, uid, form):
        if form not in self.counts:
            raise EngineError("no such form")
        return {"count": self.counts[form], "tape": self.body(form)}

    def clade(self, uid, body):
        for f, v in self.counts.items():
            if v and self.body(f) == body:
                break
        else:
            f = self.successors.get(tuple(body))
            if not f or not self.counts.get(f):
                raise EngineError("nothing like this body lives")
        return {"cycle": 5000, "self": {"form": f, "name": f[:6], "body": self.body(f), "copies": self.counts[f],
                                        "drift": 0, "home": {"x": 1, "y": 2, "light": 200}, "spread": [1] * 16}}

    def perceive(self, uid, body):
        me = self.clade(uid, body)["self"]
        return {"cycle": 5000, "world": {"width": 8, "height": 8, "places": 64, "values_per_form": N}, "self": me,
                "surroundings": {"radius": 6, "unformed_places": 10,
                                 "forms": [{"form": B, "name": B[:6], "here": 4, "body": self.body(B)}]},
                "census": [{"form": k, "name": k[:6], "copies": v} for k, v in self.counts.items()],
                "distinct_recurring_forms": 2, "witnessed": []}

    def see(self, form):
        return self.perceive(3, self.body(form))

    def lab(self, uid, a, b, contacts=1, light=255):
        self.labs.append((a, b, contacts, light))
        return {"universe": uid, "contacts": contacts, "light": light, "a_before": a, "b_before": b,
                "a_after": a, "b_after": list(a), "steps": [12] * contacts}


    def lab_batch(self, uid, cases):
        return [self.lab(uid, c["a"], c["b"], c["contacts"], c["light"]) for c in cases]

    def sample(self, uid, n=256, seed=0):
        return {"matter": [[(seed + i) % 256] * N for i in range(8)],
                "living": [{"form": k, "name": k[:6], "copies": v, "body": self.body(k)} for k, v in self.counts.items() if v]}

    def arena(self, uid, place, ground="matter", light=None, size=24, epochs=512, trials=1, seed=0):
        """The first placed kind spreads tenfold, the others die out, in every trial but the last."""
        grow = lambda t, k, c: [c, c * (10 if k == 0 and t < trials - 1 else 0)]  # noqa: E731
        return {"size": size, "epochs": epochs, "checkpoints": [0, epochs],
                "trials": [{"trial": t, "kin": [grow(t, k, p["copies"]) for k, p in enumerate(place)], "forms": 3,
                            "steps": 1, "top": [{"body": place[0]["body"], "copies": 40}]} for t in range(trials)]}


FREE = {"cost": 0, "opencode": {"billing_source": "go", "list_cost": 0, "allowance": 0}, "total_tokens": 10}
PLAN = {"cost": 0, "opencode": {"billing_source": "go", "list_cost": 0.001, "allowance": 0.004}, "total_tokens": 10}
PAYG = {"cost": 0.01, "opencode": {"billing_source": "balance", "list_cost": 0.01, "allowance": 0}, "total_tokens": 10}


class FakeClient:
    def __init__(self, replies):
        self.replies = list(replies)
        self.calls = []

    def chat(self, model, messages, max_tokens, temperature, session, extra=None):
        self.calls.append({"model": model, "user": messages[-1]["content"], "extra": extra})
        text, usage = self.replies.pop(0) if self.replies else ('{"act": {"do": "rest"}}', FREE)
        return {"ok": True, "text": text, "usage": usage, "ms": 5}


def act(a, **extra):
    return json.dumps({"journal": "thinking", **extra, "act": a})


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.store = Store(os.path.join(self.tmp.name, "m.db"))
        self.engine = FakeEngine()
        config.TURN_GAP_SECONDS = 0

    def tearDown(self):
        self.tmp.cleanup()

    def world(self, replies):
        self.client = FakeClient(replies)
        return World(self.store, self.engine, Router(self.store, self.client), log=lambda s: None)


class MindsTest(Base):
    def test_minds_arise_only_from_complex_universes_with_strong_forms(self):
        w = self.world([])
        self.engine.status = "alive"
        self.assertEqual(w.tend(), [])
        self.engine.status = "complex"
        happened = w.tend()
        self.assertTrue(any("minds arise" in h for h in happened))
        self.assertEqual(sorted(m["form"] for m in self.store.living(3)), sorted([A, B]))

    def test_experiment_runs_in_the_lab_and_is_remembered(self):
        w = self.world([(act({"do": "experiment", "a": "self", "b": B[:6], "contacts": 2}, self={"name": "Ilu"}), FREE)])
        w.tend()
        m = w.next_mind()
        r = w.turn(m)
        self.assertEqual(r["act"], "experiment")
        self.assertEqual(self.engine.labs[0][0], [7] * N)       # "self" resolved to its own body
        self.assertEqual(self.engine.labs[0][1], [9] * N)       # neighbour's body by name
        self.assertEqual(self.store.mind(m["id"])["name"], "Ilu")
        nxt = w.prompt(self.store.mind(m["id"]), self.engine.see(m["form"]), 2, False)
        self.assertIn("YOUR RECENT EXPERIMENTS", nxt)
        self.assertIn("32 positions changed", nxt)

    def test_laws_are_tested_on_cases_the_mind_does_not_choose(self):
        held = act({"do": "law", "statement": "touch copies the first onto the second",
                    "given": {"a": "any", "b": "any", "light": "any"}, "then": "same(b2, a)"})
        wrong = act({"do": "law", "statement": "the second is untouched", "given": {"a": "any", "b": "living"},
                     "then": "same(b2, b)"})
        w = self.world([(held, FREE), (wrong, FREE)])
        w.tend()
        r = w.turn(w.next_mind())
        self.assertIn("HELD", r["outcome"])
        self.assertIn("is NEW", r["outcome"])
        self.assertEqual(len(self.engine.labs), 48)
        self.assertGreater(len({tuple(a) for a, _, _, _ in self.engine.labs}), 20, "the world chose varied cases")
        r = w.turn(w.next_mind())
        self.assertIn("REFUTED", r["outcome"])
        self.assertEqual([x["status"] for x in self.store.all("SELECT status FROM laws ORDER BY id")], ["published", "refuted"])
        self.assertIn("THE JOURNAL OF YOUR PEOPLE", w.prompt(self.store.living(3)[0], self.engine.see(A), 2, False))

    def test_a_law_that_adds_nothing_is_not_published(self):
        first = act({"do": "law", "statement": "copies", "given": {"a": "any", "b": "any"}, "then": "same(b2, a)"})
        weaker = act({"do": "law", "statement": "the first value copies",
                      "given": {"a": "living", "b": "any", "light": [0, 9]}, "then": "b2[0] == a[0]"})
        other = act({"do": "law", "statement": "the source keeps itself", "given": {"a": "any", "b": "any"},
                     "then": "same(a2, a)"})
        w = self.world([(first, FREE), (weaker, FREE), (other, FREE)])
        w.tend()
        w.turn(w.next_mind())
        r = w.turn(w.next_mind())
        self.assertIn("NOT NEW", r["outcome"])
        self.assertIn("#1", r["outcome"])
        self.assertIn("is NEW", w.turn(w.next_mind())["outcome"])

    def test_laws_over_one_chosen_case_and_bad_rules_are_refused(self):
        fixed = act({"do": "law", "statement": "x", "given": {"a": "self", "b": "self", "light": 9}, "then": "True"})
        sneaky = act({"do": "law", "statement": "x", "given": {"a": "any", "b": "any"}, "then": "a.__class__"})
        w = self.world([(fixed, FREE), (sneaky, FREE)])
        w.tend()
        self.assertIn("cases you do not choose", w.turn(w.next_mind())["outcome"])
        self.assertIn("not part of the notation", w.turn(w.next_mind())["outcome"])
        self.assertIsNone(self.store.one("SELECT * FROM laws"))

    def test_population_laws_are_judged_over_arena_trials(self):
        given = {"place": [{"body": "self", "copies": 4}], "ground": "empty", "epochs": 128}
        spreads = act({"do": "law", "scope": "arena", "statement": "I spread", "given": given,
                       "then": "final[0] > start[0]", "at_least": 0.8})
        always = act({"do": "law", "scope": "arena", "statement": "I always spread", "given": given,
                      "then": "final[0] > start[0]"})
        w = self.world([(spreads, FREE), (always, FREE)])
        w.tend()
        self.assertIn("held in 5 of 6", w.turn(w.next_mind())["outcome"])
        self.assertIn("REFUTED", w.turn(w.next_mind())["outcome"])

    def test_replication_overturns_and_observers_are_told(self):
        from minds import journal
        w = self.world([(act({"do": "law", "statement": "copies", "given": {"a": "any", "b": "any"},
                              "then": "same(b2, a)"}), FREE)])
        w.tend()
        w.turn(w.next_mind())
        sent = []
        journal._last["alert"] = 0
        self.assertEqual(journal.herald(self.store, now=1e10, send=sent.append), "alerted 1 laws, 0 bulletins")
        self.assertIn("New law", sent[0])
        self.engine.lab = lambda uid, a, b, contacts=1, light=255: {
            "a_before": a, "b_before": b, "a_after": a, "b_after": list(b), "steps": [1]}
        journal._last["replicate"] = 0
        self.assertIn("OVERTURNED", journal.replicate(self.store, self.engine, now=1e10))
        journal._last["alert"] = 0
        journal.herald(self.store, now=2e10, send=sent.append)
        self.assertIn("Overturned", sent[1])

    def test_the_rule_notation_is_closed(self):
        from minds.science import Rule, RuleError, CONTACT_VARS
        env = {"a": [1, 2, 3], "b": [0, 0, 0], "a2": [1, 2, 3], "b2": [1, 2, 3], "light": 5, "contacts": 1,
               "steps": [3], "n": 3}
        self.assertTrue(Rule("all(b2[i] == a[i] for i in range(n)) and count(b, 0) == 3", CONTACT_VARS)(env))
        self.assertTrue(Rule("diff(b, b2) == 3 && a[1:] == [2, 3]", CONTACT_VARS)(env))
        for bad in ("__import__('os')", "a.pop()", "'x' * 9", "lambda: 1", "q == 1"):
            with self.assertRaises(RuleError):
                Rule(bad, CONTACT_VARS)(env)
        with self.assertRaises(RuleError):
            Rule("sum(sum(1 for j in range(4096)) for i in range(4096))", CONTACT_VARS)(env)

    def test_deep_work_goes_to_a_plan_model_and_is_budgeted(self):
        deep = act({"do": "deep", "task": "compose", "focus": "the first song"})
        song = act({"do": "write", "kind": "song", "title": "First", "body": "la"})
        w = self.world([(deep, FREE), (song, PLAN)])
        w.tend()
        r = w.turn(w.next_mind())
        self.assertEqual(r["route"], "deep")
        self.assertEqual(self.client.calls[0]["model"], config.FREE_MODELS[0])
        self.assertEqual(self.client.calls[1]["model"], config.DEEP_MODELS[0])
        self.assertEqual(self.client.calls[1]["extra"], {"reasoning_effort": "low"})
        self.assertIsNone(self.client.calls[0]["extra"])
        self.assertEqual(self.store.one("SELECT title FROM works")["title"], "First")
        self.assertAlmostEqual(self.store.deep_spent_today()["allowance"], 0.004)
        old = config.DEEP_DAILY_CALLS
        try:
            config.DEEP_DAILY_CALLS = 1
            self.assertFalse(w.router.deep_left())
        finally:
            config.DEEP_DAILY_CALLS = old

    def test_budget_is_checked_before_every_deep_attempt(self):
        # a deep model that reasons past its ceiling returns nothing usable but still draws allowance
        costly = {"cost": 0, "opencode": {"billing_source": "go", "list_cost": 0.1, "allowance": 0.4}, "total_tokens": 9000}
        old = config.DEEP_DAILY_ALLOWANCE
        try:
            config.DEEP_DAILY_ALLOWANCE = 0.3
            w = self.world([("(thinking ran out)", costly)] * 3 + [(act({"do": "rest"}), FREE)])
            r = w.router.think("theorize", "s", "u", validate=json_object, deep=True)
            self.assertEqual(r["route"], "free")
            deep_calls = [c for c in self.client.calls if c["model"] in config.DEEP_MODELS]
            self.assertEqual(len(deep_calls), 1, "after the first attempt overspent, no further deep attempt was made")
            self.assertIn("budget", r["note"])
        finally:
            config.DEEP_DAILY_ALLOWANCE = old

    def test_paid_or_metered_replies_are_refused_on_the_free_route(self):
        w = self.world([(act({"do": "rest"}), PLAN)] + [(act({"do": "rest"}), PAYG)] * 8)
        r = w.router.think("live", "s", "u", validate=json_object)
        self.assertIn("error", r)                 # free route refuses PLAN usage, deep refuses PAYG
        refused = self.store.all("SELECT error FROM usage WHERE ok=0")
        self.assertTrue(all("refused" in e["error"] for e in refused))

    def test_minds_die_with_their_form_and_outside_words_are_counted(self):
        w = self.world([(act({"do": "write", "kind": "poem", "title": "x", "body": "we are like a computer on Earth"}), FREE)])
        w.tend()
        m = w.next_mind()
        w.turn(m)
        self.assertGreaterEqual(self.store.mind(m["id"])["contamination"], 2)
        self.engine.counts[m["form"]] = 0
        w.tend()
        self.assertIn("vanished", self.store.mind(m["id"])["cause"])

    def test_a_mind_follows_its_kind_and_notices_when_its_body_changes(self):
        w = self.world([])
        w.tend()
        m = [x for x in self.store.living(3) if x["form"] == A][0]
        self.assertEqual(json.loads(m["body"]), [7] * N, "a mind remembers its body from birth")
        # its exact pattern is gone; a slightly different variant carries the kind on (silent drift)
        near = "n" * 16
        self.engine.bodies[near] = [7] * (N - 4) + [1] * 4
        self.engine.counts = {A: 0, B: 90, near: 40}
        self.engine.successors = {tuple([7] * N): near}
        w.tend()
        moved = self.store.mind(m["id"])
        self.assertIsNone(moved["died_ts"])
        self.assertEqual(moved["form"], near)
        self.assertIsNone(self.store.one("SELECT * FROM turns WHERE action='passage'"))
        # then the kind evolves far from where it started: that the mind notices
        far = "f" * 16
        self.engine.counts = {B: 90, far: 40}
        self.engine.successors = {tuple(self.engine.bodies[near]): far}
        w.tend()
        moved = self.store.mind(m["id"])
        self.assertEqual(moved["form"], far)
        self.assertIn("your body has changed", w.prompt(moved, self.engine.see(far), 1, False))

    def test_a_kind_bears_one_mind(self):
        w = self.world([])
        twin = "t" * 16
        self.engine.bodies[twin] = [7] * (N - 2) + [3, 3]      # within 8 values of A
        self.engine.counts = {A: 200, B: 90, twin: 80}
        w.tend()
        self.assertEqual(sorted(m["form"] for m in self.store.living(3)), sorted([A, B]))

    def test_canon_is_written_by_the_eldest_and_born_into_the_next_generation(self):
        w = self.world([])
        w.tend()
        for m in self.store.living(3):
            self.store.death(m["id"], 6000, "lived out its span")
        self.engine.counts = {A: 200, B: 90, "c" * 16: 50}
        w.tend()                                  # new minds born, generation 1 (no canon yet)
        self.client.replies = [("The touch copies. Keep the song.", PLAN)]
        self.assertIsNone(w.maybe_canon(3), "no canon before enough has been lived")
        for i in range(config.CANON_MIN_TURNS):
            self.store.x("INSERT INTO turns(mind, universe, turn, ts, action) VALUES (1, 3, ?, ?, 'rest')", (i, 1e10))
        self.assertEqual(w.maybe_canon(3), 1)
        canon = self.store.one("SELECT * FROM canons")
        self.assertIn("passed on by", canon["text"])
        for m in self.store.living(3):
            self.store.death(m["id"], 7000, "lived out its span")
        self.engine.counts = {"d" * 16: 80}
        w.tend()
        newborn = self.store.living(3)[0]
        self.assertEqual(newborn["generation"], 2)
        self.assertIn("WHAT YOU WERE BORN KNOWING (canon v1)", w.prompt(newborn, self.engine.see(newborn["form"]), 1, False))


class CivilizationTest(Base):
    def test_minds_plant_designed_patterns_and_see_how_they_fare(self):
        plant = act({"do": "plant", "body": [5] * N, "where": [130, 2], "copies": 4, "why": "to see if it spreads"},
                    self={"name": "Ilu"})
        w = self.world([(plant, FREE)])
        w.tend()
        m = w.next_mind()
        r = w.turn(m)
        self.assertIn("planted 4 copies at (2,2)", r["outcome"], "x wraps around the 8-wide world")
        self.assertEqual(self.engine.acts[0][1:6], ("Ilu", 2, 2, [5] * N, 4))
        # what it planted took hold: the mind sees that
        self.engine.bodies["p" * 16] = [5] * N
        self.engine.counts["p" * 16] = 33
        prompt = w.prompt(self.store.mind(m["id"]), self.engine.see(m["form"]), 2, False)
        self.assertIn("WHAT YOU PLANTED", prompt)
        self.assertIn("33 patterns like it live now", prompt)
        # and it cannot plant again straight away
        self.client.replies = [(plant, FREE)]
        self.store.x("UPDATE minds SET last_turn_ts=0 WHERE id=?", (m["id"],))
        r = w.turn(self.store.mind(m["id"]))
        self.assertIn("you can plant again from turn", r["outcome"])

    def test_a_universe_holds_more_minds_as_its_knowledge_grows(self):
        self.assertEqual(self.store.capacity(3), config.MINDS_PER_UNIVERSE)
        for i in range(6):
            self.store.x("INSERT INTO claims(mind, universe, verdict) VALUES (1, 3, 'held')")
        for i in range(3):
            self.store.x("INSERT INTO works(mind, universe, kind) VALUES (1, 3, 'poem')")
        self.assertEqual(self.store.capacity(3), config.MINDS_PER_UNIVERSE + 3 + 1)
        for i in range(60):
            self.store.x("INSERT INTO claims(mind, universe, verdict) VALUES (1, 3, 'held')")
        self.assertEqual(self.store.capacity(3), config.MINDS_MAX)


class ChronicleTest(Base):
    def test_the_chronicler_explains_claims_for_observers(self):
        from minds import chronicle
        w = self.world([])
        w.tend()
        mid = self.store.living(3)[0]["id"]
        cid = self.store.x("INSERT INTO claims(mind, universe, turn, statement, test, predict, actual, verdict, ts) "
                           "VALUES (?, 3, 1, 'touch copies the first onto the second', ?, '{}', '{}', 'held', 0)",
                           (mid, json.dumps({"a": [5] * N, "b": [0] * N, "contacts": 1, "light": 255})))
        story = json.dumps({"story": "Two minds woke in universe 3 and set out to learn what touching does. " * 2,
                            "claims": [{"id": cid, "meaning": "touching copies", "accuracy": "correct", "why": "the copy instruction"},
                                       {"id": 999, "meaning": "invented", "accuracy": "correct", "why": "x"}]})
        self.client.replies = [(story, FREE)]
        self.assertTrue(chronicle.write(self.store, self.engine, w.router, 3))
        self.assertIn("COPY", self.client.calls[-1]["user"].upper())          # it was shown the true physics
        notes = self.store.all("SELECT * FROM claim_notes")
        self.assertEqual([n["claim"] for n in notes], [cid], "notes only for claims that exist")
        self.assertNotIn("Chronicler", w.prompt(self.store.living(3)[0], self.engine.see(A), 2, False),
                         "nothing the Chronicler writes reaches a mind")


if __name__ == "__main__":
    unittest.main()
