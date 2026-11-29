"""Client for pantheond. Minds use only `perceive` and `lab`; the service itself also
reads the observer endpoints to decide when minds arise and when they die."""
from __future__ import annotations

import json
import urllib.error
import urllib.request

from . import config


class EngineError(RuntimeError):
    pass


class Engine:
    def __init__(self, base=None):
        self.base = (base or config.ENGINE).rstrip("/")

    def _req(self, path, body=None, timeout=30):
        data = json.dumps(body).encode() if body is not None else None
        req = urllib.request.Request(self.base + path, data=data, method="POST" if body is not None else "GET",
                                     headers={"content-type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                return json.loads(resp.read())
        except urllib.error.HTTPError as e:
            try:
                msg = json.loads(e.read()).get("error")
            except Exception:                                        # noqa: BLE001
                msg = str(e)
            raise EngineError(msg) from None
        except (urllib.error.URLError, OSError, ValueError) as e:
            raise EngineError("pantheond unreachable at %s: %s" % (self.base, e)) from None

    def multiverse(self):
        return self._req("/api/multiverse")

    def universe(self, uid):
        return self._req("/api/universe/%d" % uid)

    def form(self, uid, form):
        return self._req("/api/universe/%d/form/%s" % (uid, form))

    def clade(self, uid, body):
        """The population now carrying a body: nearest living pattern and its kind."""
        return self._req("/api/clade", {"universe": uid, "body": body})

    def perceive(self, uid, body):
        return self._req("/api/perceive", {"universe": uid, "body": body})

    def pace(self, uid, every):
        return self._req("/api/pace", {"universe": uid, "every": every})

    def act(self, uid, author, x, y, tape, copies, note):
        return self._req("/api/act", {"universe": uid, "author": author, "x": x, "y": y, "tape": tape,
                                      "copies": copies, "note": note})

    def lab(self, uid, a, b, contacts=1, light=255):
        return self._req("/api/lab", {"universe": uid, "a": a, "b": b, "contacts": contacts, "light": light})

    def lab_batch(self, uid, cases):
        out = []
        for i in range(0, len(cases), 512):
            out += self._req("/api/lab", {"universe": uid, "cases": cases[i:i + 512]}, timeout=60)["results"]
        return out

    def sample(self, uid, n=256, seed=0):
        return self._req("/api/sample", {"universe": uid, "n": n, "seed": seed})

    def arena(self, uid, place, ground="matter", light=None, size=24, epochs=512, trials=1, seed=0):
        return self._req("/api/arena", {"universe": uid, "place": place, "ground": ground, "light": light, "size": size,
                                        "epochs": epochs, "trials": trials, "seed": seed}, timeout=300)
