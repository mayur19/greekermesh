#!/usr/bin/env python3
"""Mock payout service with simulated credits (standard library only).

Development mode never moves real money (ENV-010). This service stands in
for a payment rail so settlement can be tested end to end:

  POST /payouts  {"key": "...", "provider": 7, "amount": 1234}
                 -> {"key": ..., "status": "paid", "sequence": n}
                 A key seen before returns the original result and pays
                 nothing new.
  GET  /payouts  -> every payout recorded, in order

With --drop-after-commit N, every Nth new payout is recorded and then the
connection is closed without a reply, so the caller cannot know whether it
was paid. That is the case settlement must reconcile instead of retrying
blindly.

Binds to 127.0.0.1 only.
"""

import argparse
import json
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

MAX_BODY = 4096


class State:
    def __init__(self, drop_every=0):
        self.lock = threading.Lock()
        self.paid = []
        self.by_key = {}
        self.drop_every = drop_every
        self.new_count = 0


def make_handler(state):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def reply(self, code, obj):
            body = json.dumps(obj).encode()
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            if self.path != "/payouts":
                return self.reply(404, {"error": "not found"})
            with state.lock:
                self.reply(200, {"payouts": list(state.paid)})

        def do_POST(self):
            if self.path != "/payouts":
                return self.reply(404, {"error": "not found"})
            try:
                n = int(self.headers.get("Content-Length", "0"))
                if n <= 0 or n > MAX_BODY:
                    raise ValueError("bad length")
                req = json.loads(self.rfile.read(n))
                key, provider, amount = str(req["key"]), int(req["provider"]), int(req["amount"])
                if not key or len(key) > 128 or amount <= 0 or provider < 0:
                    raise ValueError("bad payout")
            except (ValueError, KeyError, TypeError) as e:
                return self.reply(400, {"error": str(e)})
            with state.lock:
                if key in state.by_key:
                    return self.reply(200, state.by_key[key])
                rec = {"key": key, "provider": provider, "amount": amount, "status": "paid", "sequence": len(state.paid) + 1}
                state.paid.append(rec)
                state.by_key[key] = rec
                state.new_count += 1
                drop = state.drop_every and state.new_count % state.drop_every == 0
            if drop:
                self.close_connection = True
                self.connection.close()
                return
            self.reply(200, rec)

    return Handler


def serve(port=0, drop_every=0):
    state = State(drop_every)
    srv = ThreadingHTTPServer(("127.0.0.1", port), make_handler(state))
    return srv, state


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--port", type=int, default=7610)
    ap.add_argument("--drop-after-commit", type=int, default=0)
    a = ap.parse_args(argv)
    srv, _ = serve(a.port, a.drop_after_commit)
    print(json.dumps({"listen": "127.0.0.1:%d" % srv.server_address[1]}), flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    main(sys.argv[1:])
