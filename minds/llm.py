"""OpenCode Go client and the router that decides which model a thought deserves.

  free   ordinary life on the plan's free models. A reply is accepted only if OpenCode
         reports Go billing with zero cost, zero list cost and zero allowance drawn.
  deep   work that needs depth (working out a law, a major work, a generation's canon) on a
         Go-plan model. Accepted only with Go billing and zero cost (pay-as-you-go balance is
         never touched); the allowance it draws is recorded and capped per day.

A free route that fails or returns something unusable on every free model escalates to
deep once, while the day's deep budget lasts. Every attempt is written to `usage`.
"""
from __future__ import annotations

import json
import os
import re
import time
import urllib.error
import urllib.request
import uuid

from . import config

UA = "pantheon-minds/0.1 (+local)"
RETRY = {408, 409, 425, 429, 500, 502, 503, 504}


def api_key() -> str:
    key = os.environ.get("OPENCODE_GO_API_KEY")
    if key:
        return key
    try:
        text = (config.pathlib.Path.home() / ".hermes" / ".env").read_text(errors="replace")
    except OSError:
        return ""
    for line in text.splitlines():
        m = re.match(r"^(?:export\s+)?OPENCODE_GO_API_KEY\s*=\s*(.*)$", line.strip())
        if m:
            return m.group(1).strip().strip('"').strip("'")
    return ""


class OpenCode:
    """Minimal OpenAI-compatible chat client for the OpenCode Go endpoint."""

    def __init__(self, base=None, key=None):
        self.base = (base or config.OPENCODE_BASE).rstrip("/")
        self.key = key if key is not None else api_key()

    def chat(self, model, messages, max_tokens, temperature, session, extra=None):
        body = json.dumps({"model": model, "messages": messages, "max_tokens": max_tokens,
                           "temperature": temperature, **(extra or {})}).encode()
        last = ""
        for attempt in range(3):
            req = urllib.request.Request(self.base + "/chat/completions", data=body, method="POST")
            req.add_header("Authorization", "Bearer " + self.key)
            req.add_header("Content-Type", "application/json")
            req.add_header("User-Agent", UA)
            req.add_header("x-opencode-session", session or str(uuid.uuid4()))
            t0 = time.time()
            try:
                with urllib.request.urlopen(req, timeout=300) as resp:
                    data = json.loads(resp.read().decode())
                msg = (data.get("choices") or [{}])[0].get("message") or {}
                return {"ok": True, "text": msg.get("content") or "", "usage": data.get("usage") or {},
                        "ms": int((time.time() - t0) * 1000)}
            except urllib.error.HTTPError as e:
                try:
                    detail = e.read().decode()[:300]
                except Exception:                                    # noqa: BLE001
                    detail = ""
                last = "HTTP %s %s" % (e.code, detail)
                if e.code not in RETRY:
                    break
            except TimeoutError as e:
                # a slow model would be slow again: hand the thought to the next model instead
                return {"ok": False, "error": "timed out after %ds: %s" % (time.time() - t0, e), "usage": {}, "ms": 0}
            except Exception as e:                                   # noqa: BLE001
                last = "%s: %s" % (type(e).__name__, e)
            time.sleep(2 * (attempt + 1))
        return {"ok": False, "error": last, "usage": {}, "ms": 0}


def billing(usage):
    oc = (usage or {}).get("opencode") or {}
    return {"source": oc.get("billing_source"), "cost": float((usage or {}).get("cost") or 0),
            "list_cost": float(oc.get("list_cost") or 0), "allowance": float(oc.get("allowance") or 0)}


def free_ok(usage):
    b = billing(usage)
    return b["source"] == "go" and b["cost"] == 0 and b["list_cost"] == 0 and b["allowance"] == 0


def plan_ok(usage):
    b = billing(usage)
    return b["source"] == "go" and b["cost"] == 0


def json_object(text):
    """The first balanced {...} in a reply, parsed. Raises ValueError if there is none."""
    text = re.sub(r"<think>.*?</think>", "", text or "", flags=re.S)
    start = text.find("{")
    while start != -1:
        depth, in_str, esc = 0, False, False
        for i in range(start, len(text)):
            ch = text[i]
            if in_str:
                if esc:
                    esc = False
                elif ch == "\\":
                    esc = True
                elif ch == '"':
                    in_str = False
                continue
            if ch == '"':
                in_str = True
            elif ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    try:
                        return json.loads(text[start:i + 1])
                    except ValueError:
                        break
        start = text.find("{", start + 1)
    raise ValueError("no JSON object in reply")


class Router:
    def __init__(self, store, client=None):
        self.store = store
        self.client = client or OpenCode()

    def deep_left(self, kind=None):
        spent = self.store.deep_spent_today()
        calls_ok = (spent["chronicle_calls"] < config.CHRONICLE_DAILY_CALLS if kind == "chronicle"
                    else spent["calls"] < config.DEEP_DAILY_CALLS)
        return calls_ok and spent["allowance"] < config.DEEP_DAILY_ALLOWANCE

    def _try(self, route, model, kind, system, user, validate, session):
        max_tokens = config.DEEP_MAX_TOKENS if route == "deep" else config.LIVE_MAX_TOKENS
        # unbounded, reasoning models deliberate past any ceiling on open questions; "low" still
        # reasons (~7k tokens) but finishes
        extra = {"reasoning_effort": config.DEEP_REASONING_EFFORT} if route == "deep" and config.DEEP_REASONING_EFFORT else None
        out = self.client.chat(model, [{"role": "system", "content": system}, {"role": "user", "content": user}],
                               max_tokens, 0.8 if route == "free" else 0.7, session, extra)
        usage = out.get("usage") or {}
        b = billing(usage)
        rec = {"route": route, "model": model, "kind": kind, "ms": out.get("ms", 0),
               "tokens": int(usage.get("total_tokens") or 0), "allowance": b["allowance"], "list_cost": b["list_cost"]}
        if not out.get("ok"):
            self.store.log_usage(**rec, ok=False, error=out.get("error"))
            return None, out.get("error")
        guard = free_ok if route == "free" else plan_ok
        if not guard(usage):
            err = "refused: billing %s cost %s list %s allowance %s is not a %s call" % (
                b["source"], b["cost"], b["list_cost"], b["allowance"], "free Go" if route == "free" else "Go-plan")
            self.store.log_usage(**rec, ok=False, error=err)
            return None, err
        try:
            value = validate(out["text"]) if validate else out["text"]
        except Exception as exc:                                     # noqa: BLE001
            err = "unusable reply: %s" % exc
            self.store.log_usage(**rec, ok=False, error=err)
            return None, err
        self.store.log_usage(**rec, ok=True, error=None)
        return {"value": value, "text": out["text"], "model": model, "route": route,
                "tokens": rec["tokens"], "ms": rec["ms"]}, None

    def think(self, kind, system, user, validate=None, deep=False, session=None):
        """Returns {value, text, model, route, tokens, ms, note} or {error, attempts}.

        The deep budget is checked before every deep attempt (a failed reply can still draw
        allowance), and one thought makes at most DEEP_ATTEMPTS deep attempts."""
        errors, note, deep_tries = [], None, 0
        plan = [("deep", m) for m in config.DEEP_MODELS] if deep else []
        plan += [("free", m) for m in config.FREE_MODELS]
        if not deep:
            plan += [("deep", m) for m in config.DEEP_MODELS[:1]]   # escalation if every free model fails
        for route, model in plan:
            if route == "deep":
                if deep_tries >= config.DEEP_ATTEMPTS:
                    continue
                if not self.deep_left(kind):
                    note = note or "deep budget for today is spent"
                    continue
                deep_tries += 1
            got, err = self._try(route, model, kind, system, user, validate, session)
            if got:
                if route == "free" and deep:
                    note = note or "every deep model failed; thought on a free model instead"
                elif route == "deep" and not deep:
                    note = "escalated: every free model failed"
                return {**got, "note": note}
            errors.append("%s/%s: %s" % (route, model, err))
        return {"error": "; ".join(errors)[-900:], "attempts": len(errors)}
