"""Laws, not anecdotes: how a mind's understanding becomes knowledge on the record.

A claim used to be one experiment the mind designed with an outcome it predicted, and the
minds kept re-proving the first fact they found. A law here is general and the world
tests it on cases the mind does not choose:

  given   what varies: each body is a template ("any", "living", "matter", a form, a body
          with some positions left free as "?", or {"like": body, "vary": k}), and light and
          contacts are a value or a range
  when    (optional) a condition on the chosen bodies before they touch
  then    what must be true afterwards, in every case

The lab draws LAW_TRIALS cases that meet the condition and runs them under the universe's
own laws. One counterexample refutes the law. A law that holds is published only if it is
new: some outcome it forbids must still be allowed by everything already published
(`novelty`). Published laws are replicated later with fresh cases, and anything that
fails a replication is overturned on the record. Reach is how many other universes of the
multiverse the same law also holds in, which nobody inside can know.

Population laws (scope "arena") are judged over arena trials instead: a patch of ground,
kinds placed on it, epochs, and a share of trials in which `then` must be true.

The rule notation is a small expression language (comparisons, arithmetic, indexing,
slices, all/any over `for i in range(n)` and so on), evaluated by a whitelist walker with a
step budget. Nothing in it can reach outside the case it is given.
"""
from __future__ import annotations

import ast
import json
import random
import re

from .engine import EngineError

LAW_TRIALS = 48
MIN_MATCHED = 12            # a condition met fewer times than this is untestable as given
ARENA_TRIALS = 6
ARENA_MIN_SHARE = 0.75      # a population law must hold in at least this share of trials
STEP_BUDGET = 400_000

CONTACT_VARS = ("a", "b", "a2", "b2", "light", "contacts", "steps", "n")
INPUT_VARS = ("a", "b", "light", "contacts", "n")
ARENA_VARS = ("kin", "start", "final", "peak", "forms", "places", "top", "epochs", "n")


class RuleError(ValueError):
    pass


def _count(xs, v):
    return sum(1 for x in xs if x == v)


def _diff(x, y):
    return sum(1 for p, q in zip(x, y) if p != q) + abs(len(x) - len(y))


FUNCS = {
    "all": all, "any": any, "len": len, "sum": sum, "min": min, "max": max, "abs": abs,
    "range": range, "sorted": sorted, "list": list, "reversed": lambda xs: list(reversed(xs)),
    "count": _count, "diff": _diff, "same": lambda x, y: list(x) == list(y),
    "index": lambda xs, v: list(xs).index(v) if v in xs else -1,
}
BINOPS = {ast.Add: lambda p, q: p + q, ast.Sub: lambda p, q: p - q, ast.Mult: lambda p, q: p * q,
          ast.FloorDiv: lambda p, q: p // q, ast.Mod: lambda p, q: p % q,
          ast.BitAnd: lambda p, q: p & q, ast.BitOr: lambda p, q: p | q, ast.BitXor: lambda p, q: p ^ q}
CMPS = {ast.Eq: lambda p, q: p == q, ast.NotEq: lambda p, q: p != q, ast.Lt: lambda p, q: p < q,
        ast.LtE: lambda p, q: p <= q, ast.Gt: lambda p, q: p > q, ast.GtE: lambda p, q: p >= q,
        ast.In: lambda p, q: p in q, ast.NotIn: lambda p, q: p not in q}


class Rule:
    """A compiled rule over a fixed vocabulary of names."""

    def __init__(self, text, names):
        self.text = str(text or "").strip()
        if not self.text:
            raise RuleError("an empty rule says nothing")
        if len(self.text) > 600:
            raise RuleError("a rule may be at most 600 characters")
        try:
            self.tree = ast.parse(self.text.replace("&&", " and ").replace("||", " or "), mode="eval")
        except SyntaxError as e:
            raise RuleError("the rule %r cannot be read: %s" % (self.text, e.msg)) from None
        self.names = set(names)
        self.uses = set()
        self._check(self.tree.body, set())

    def _check(self, node, bound):
        if isinstance(node, ast.Name):
            if node.id not in self.names and node.id not in bound and node.id not in FUNCS:
                raise RuleError("unknown name %r (you can use %s)" % (node.id, ", ".join(sorted(self.names))))
            if node.id in self.names:
                self.uses.add(node.id)
            return
        if isinstance(node, (ast.GeneratorExp, ast.ListComp)):
            inner = set(bound)
            for g in node.generators:
                self._check(g.iter, inner)
                if not isinstance(g.target, ast.Name):
                    raise RuleError("loop over one name at a time, like `for i in range(n)`")
                inner.add(g.target.id)
                for cond in g.ifs:
                    self._check(cond, inner)
            self._check(node.elt, inner)
            return
        if isinstance(node, ast.Call):
            if not isinstance(node.func, ast.Name) or node.func.id not in FUNCS or node.keywords:
                raise RuleError("only %s can be called" % ", ".join(sorted(FUNCS)))
            for arg in node.args:
                self._check(arg, bound)
            return
        allowed = (ast.BoolOp, ast.BinOp, ast.UnaryOp, ast.Compare, ast.Constant, ast.Subscript, ast.Slice,
                   ast.List, ast.Tuple, ast.IfExp, ast.And, ast.Or, ast.Not, ast.USub, ast.UAdd, ast.Load,
                   ast.comprehension) + tuple(BINOPS) + tuple(CMPS)
        if not isinstance(node, allowed):
            raise RuleError("%s is not part of the notation" % type(node).__name__)
        if isinstance(node, ast.Constant) and not isinstance(node.value, (int, bool)):
            raise RuleError("only whole numbers and true/false can be written in a rule")
        for child in ast.iter_child_nodes(node):
            self._check(child, bound)

    def __call__(self, env):
        budget = [STEP_BUDGET]
        try:
            return bool(self._eval(self.tree.body, dict(env), budget))
        except RuleError:
            raise
        except (IndexError, TypeError, ZeroDivisionError, ValueError) as e:
            raise RuleError("the rule %r could not be evaluated on a case: %s" % (self.text, e)) from None

    def _eval(self, node, env, budget):
        budget[0] -= 1
        if budget[0] < 0:
            raise RuleError("the rule takes too long to evaluate")
        ev = lambda n: self._eval(n, env, budget)  # noqa: E731
        if isinstance(node, ast.Constant):
            return node.value
        if isinstance(node, ast.Name):
            return env[node.id] if node.id in env else FUNCS[node.id]
        if isinstance(node, ast.BoolOp):
            if isinstance(node.op, ast.And):
                return all(ev(v) for v in node.values)
            return any(ev(v) for v in node.values)
        if isinstance(node, ast.UnaryOp):
            v = ev(node.operand)
            return (not v) if isinstance(node.op, ast.Not) else (-v if isinstance(node.op, ast.USub) else +v)
        if isinstance(node, ast.BinOp):
            p, q = ev(node.left), ev(node.right)
            if isinstance(node.op, ast.Mult) and (isinstance(p, list) or isinstance(q, list)):
                raise RuleError("lists cannot be multiplied")
            return BINOPS[type(node.op)](p, q)
        if isinstance(node, ast.Compare):
            left = ev(node.left)
            for op, right in zip(node.ops, node.comparators):
                r = ev(right)
                if not CMPS[type(op)](left, r):
                    return False
                left = r
            return True
        if isinstance(node, ast.IfExp):
            return ev(node.body) if ev(node.test) else ev(node.orelse)
        if isinstance(node, (ast.List, ast.Tuple)):
            return [ev(e) for e in node.elts]
        if isinstance(node, ast.Subscript):
            base = ev(node.value)
            if isinstance(node.slice, ast.Slice):
                s = node.slice
                return list(base[slice(s.lower and ev(s.lower), s.upper and ev(s.upper), s.step and ev(s.step))])
            return base[ev(node.slice)]
        if isinstance(node, ast.Call):
            args = [ev(a) for a in node.args]
            fn = FUNCS[node.func.id]
            if fn is range and (len(args) > 3 or max([abs(x) for x in args] or [0]) > 4096):
                raise RuleError("range is limited to 4096")
            return fn(*args)
        if isinstance(node, (ast.GeneratorExp, ast.ListComp)):
            return self._comp(node, node.generators, env, budget)
        raise RuleError("%s is not part of the notation" % type(node).__name__)

    def _comp(self, node, gens, env, budget):
        out = []

        def walk(k, scope):
            if k == len(gens):
                out.append(self._eval(node.elt, scope, budget))
                return
            g = gens[k]
            for v in self._eval(g.iter, scope, budget):
                inner = {**scope, g.target.id: v}
                if all(self._eval(c, inner, budget) for c in g.ifs):
                    walk(k + 1, inner)
        walk(0, env)
        return out


# ---------------------------------------------------------------------- templates and cases
class Specimens:
    """What a universe offers to draw cases from: matter as it lies, and its living forms."""

    def __init__(self, engine, uid, seed):
        s = engine.sample(uid, 256, seed)
        self.matter = s["matter"]
        self.living = [f["body"] for f in s["living"]]
        self.names = {f["name"]: f["body"] for f in s["living"]} | {f["form"]: f["body"] for f in s["living"]}


def resolve_given(given, n, body_of):
    """Turn a mind's `given` into a stored, universe-independent form: named bodies become
    their values. `body_of(x)` resolves "self" and form names for the author."""
    if not isinstance(given, dict):
        raise RuleError("'given' must say what a and b are, and the light and contacts")
    out = {}
    for side in ("a", "b"):
        out[side] = _template(given.get(side, "any"), n, body_of, side)
    out["light"] = _span(given.get("light", "any"), 0, 255, "light")
    out["contacts"] = _span(given.get("contacts", 1), 1, 16, "contacts")
    return out


def _template(t, n, body_of, side):
    if t is None:
        t = "any"
    if isinstance(t, str) and t.strip().lower() in ("any", "living", "matter"):
        return {"kind": t.strip().lower()}
    if isinstance(t, dict) and "like" in t:
        k = int(t.get("vary") or 1)
        return {"kind": "like", "body": _fixed(t["like"], n, body_of, side), "vary": max(1, min(n // 2, k))}
    if isinstance(t, list) and len(t) == n and any(v is None or v == "?" for v in t):
        vals = [None if v is None or v == "?" else int(v) for v in t]
        if not all(v is None or 0 <= v <= 255 for v in vals):
            raise RuleError("values in %s must be 0-255 or \"?\"" % side)
        return {"kind": "template", "values": vals}
    return {"kind": "fixed", "body": _fixed(t, n, body_of, side)}


def _fixed(t, n, body_of, side):
    try:
        return body_of(t)
    except ValueError as e:
        raise RuleError("%s: %s" % (side, e)) from None


def _span(v, lo, hi, what):
    if v == "any" or v is None:
        return [lo, hi]
    if isinstance(v, list) and len(v) == 2:
        p, q = sorted(int(x) for x in v)
        return [max(lo, p), min(hi, q)]
    try:
        x = max(lo, min(hi, int(v)))
    except (TypeError, ValueError):
        raise RuleError("%s must be a number, [low, high] or \"any\"" % what) from None
    return [x, x]


def is_general(g):
    return any(g[s]["kind"] != "fixed" for s in ("a", "b")) or g["light"][0] != g["light"][1] \
        or g["contacts"][0] != g["contacts"][1]


def draw_body(t, rng, spec, n):
    """One body from a template, and where it came from."""
    k = t["kind"]
    if k == "fixed":
        return list(t["body"]), "fixed"
    if k == "any":
        return [rng.randrange(256) for _ in range(n)], "any"
    if k == "living" and spec.living:
        return list(rng.choice(spec.living)), "living"
    if k in ("matter", "living"):
        return list(rng.choice(spec.matter)) if spec.matter else [rng.randrange(256) for _ in range(n)], "matter"
    if k == "template":
        return [rng.randrange(256) if v is None else v for v in t["values"]], "template"
    body = list(t["body"])
    for i in rng.sample(range(n), t["vary"]):
        body[i] = rng.randrange(256)
    return body, "like"


def fits(t, body, source, n):
    """Whether a case's body lies inside a template's domain."""
    k = t["kind"]
    if k == "any":
        return True
    if k == "matter":
        return source in ("matter", "living")
    if k == "living":
        return source == "living"
    if k == "fixed":
        return list(body) == list(t["body"])
    if k == "template":
        return all(v is None or v == body[i] for i, v in enumerate(t["values"]))
    return _diff(body, t["body"]) <= t["vary"]


def in_domain(law, case, n):
    g = law["given"]
    if not (g["light"][0] <= case["light"] <= g["light"][1] and g["contacts"][0] <= case["contacts"] <= g["contacts"][1]):
        return False
    if not (fits(g["a"], case["a"], case["src"][0], n) and fits(g["b"], case["b"], case["src"][1], n)):
        return False
    if law.get("when"):
        try:
            return Rule(law["when"], INPUT_VARS)(case_env(case, n))
        except RuleError:
            return False
    return True


def case_env(c, n):
    env = {"a": c["a"], "b": c["b"], "light": c["light"], "contacts": c["contacts"], "n": n}
    if "a2" in c:
        env.update(a2=c["a2"], b2=c["b2"], steps=c.get("steps", []))
    return env


def run_cases(engine, uid, given, when, n, seed, k=LAW_TRIALS):
    """Draw cases from `given` that meet `when`, run them in the lab, return them."""
    rng = random.Random(seed)
    spec = Specimens(engine, uid, seed)
    cond = Rule(when, INPUT_VARS) if when else None
    cases = []
    for _ in range(k * 25):
        if len(cases) >= k:
            break
        a, sa = draw_body(given["a"], rng, spec, n)
        b, sb = draw_body(given["b"], rng, spec, n)
        c = {"a": a, "b": b, "src": [sa, sb], "light": rng.randint(*given["light"]),
             "contacts": rng.randint(*given["contacts"])}
        if cond is None or cond(case_env(c, n)):
            cases.append(c)
    if not cases:
        return []
    res = engine.lab_batch(uid, [{k_: c[k_] for k_ in ("a", "b", "contacts", "light")} for c in cases])
    for c, r in zip(cases, res):
        c.update(a2=r["a_after"], b2=r["b_after"], steps=r["steps"])
    return cases


def judge_contact(engine, uid, law, n, seed):
    """Test a contact law. Returns (verdict, cases, counterexample)."""
    then = Rule(law["then"], CONTACT_VARS)
    cases = run_cases(engine, uid, law["given"], law.get("when"), n, seed)
    if len(cases) < MIN_MATCHED:
        return "untestable", cases, None
    for c in cases:
        if not then(case_env(c, n)):
            return "refuted", cases, c
    return "held", cases, None


# ---------------------------------------------------------------------- novelty
def fakes(case, n, rng):
    """Outcomes the world did not produce for this case's inputs: what a law could forbid."""
    a, b, a2, b2 = case["a"], case["b"], case["a2"], case["b2"]
    out = [(list(a), list(b)), (list(a2), list(a)), (list(b2), list(a2)), (list(a), list(b2)), (list(a2), list(b)),
           (list(a2), b2[1:] + b2[:1]), (list(a2), b2[-1:] + b2[:-1])]
    for k in (1, 1, 1, 1, 2, 3, 8):
        x, y = list(a2), list(b2)
        target = x if rng.random() < 0.5 else y
        for i in rng.sample(range(n), k):
            target[i] = (target[i] + rng.randrange(1, 256)) % 256
        out.append((x, y))
    return [{**case, "a2": x, "b2": y} for x, y in out if (x, y) != (a2, b2)]


def novelty(law, cases, known, n, seed):
    """Does `law` say something the published laws don't? Returns (novel, implied_by, example):
    an outcome it forbids that every applicable published law still allows, or else the
    laws that already forbid everything it forbids."""
    if not known:
        return True, [], None
    rng = random.Random(seed ^ 0x40E1)
    then = Rule(law["then"], CONTACT_VARS)
    compiled = []
    for k in known:
        try:
            compiled.append((k, Rule(k["then"], CONTACT_VARS)))
        except RuleError:
            continue
    implied = set()
    for c in cases:
        applicable = [(k, r) for k, r in compiled if in_domain(k, c, n)]
        for f in fakes(c, n, rng):
            env = case_env(f, n)
            try:
                if then(env):
                    continue                                     # the new law allows it too
            except RuleError:
                continue
            blockers = []
            for k, r in applicable:
                try:
                    if not r(env):
                        blockers.append(k["id"])
                except RuleError:
                    pass
            if not blockers:
                return True, [], f
            implied.add(blockers[0])
    return False, sorted(implied), None


# ---------------------------------------------------------------------- population laws
def resolve_arena(given, n, body_of):
    if not isinstance(given, dict):
        raise RuleError("'given' must say what to place, on what ground, at what light, for how long")
    place = given.get("place") or []
    if not isinstance(place, list) or not 1 <= len(place) <= 4:
        raise RuleError("place 1 to 4 kinds")
    out = []
    for i, p in enumerate(place):
        if not isinstance(p, dict):
            raise RuleError("each placement is {\"body\": BODY, \"copies\": n, \"where\": [x, y] or \"scatter\"}")
        where = p.get("where")
        at = [int(where[0]), int(where[1])] if isinstance(where, list) and len(where) == 2 else None
        out.append({"body": _fixed(p.get("body"), n, body_of, "place[%d]" % i),
                    "copies": max(1, min(64, int(p.get("copies") or 9))), "at": at})
    ground = str(given.get("ground") or "matter").lower()
    if ground not in ("matter", "any", "empty"):
        raise RuleError("ground is \"matter\" (as it lies in your world), \"any\" (random) or \"empty\"")
    light = given.get("light")
    light = None if light in (None, "world") else max(0, min(255, int(light)))
    size = max(16, min(32, int(given.get("size") or 24))) // 4 * 4
    epochs = max(64, min(2048, int(given.get("epochs") or 512)))
    return {"place": out, "ground": ground, "light": light, "size": size, "epochs": epochs}


def arena_envs(res, n):
    envs = []
    for t in res["trials"]:
        kin = t["kin"]
        envs.append({"kin": kin, "start": [s[0] for s in kin], "final": [s[-1] for s in kin],
                     "peak": [max(s) for s in kin], "forms": t["forms"], "places": res["size"] ** 2,
                     "top": t["top"][0]["copies"] if t["top"] else 0, "epochs": res["epochs"], "n": n})
    return envs


def run_arena(engine, uid, g, trials, seed):
    return engine.arena(uid, [{"body": p["body"], "copies": p["copies"], "at": p["at"]} for p in g["place"]],
                        ground="random" if g["ground"] == "any" else g["ground"], light=g["light"],
                        size=g["size"], epochs=g["epochs"], trials=trials, seed=seed)


def judge_arena(engine, uid, law, n, seed):
    then = Rule(law["then"], ARENA_VARS)
    res = run_arena(engine, uid, law["given"], ARENA_TRIALS, seed)
    envs = arena_envs(res, n)
    passed = [then(e) for e in envs]
    share = sum(passed) / len(passed)
    need = max(ARENA_MIN_SHARE, float(law.get("at_least") or 1.0))
    verdict = "held" if share >= need - 1e-9 else "refuted"
    return verdict, res, passed


def arena_signature(g):
    return json.dumps({"place": [[p["body"], p["copies"], p["at"]] for p in g["place"]], "ground": g["ground"],
                       "light": g["light"], "size": g["size"], "epochs": g["epochs"]})


def normal(text):
    return re.sub(r"\s+", "", str(text or ""))
