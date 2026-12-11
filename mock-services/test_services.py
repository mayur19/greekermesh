#!/usr/bin/env python3
"""Tests for the mock services. Run: python3 -I mock-services/test_services.py"""

import http.client
import json
import os
import socket
import sys
import threading
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import netproxy  # noqa: E402
import payout  # noqa: E402


def echo_server():
    srv = socket.create_server(("127.0.0.1", 0))

    def loop():
        while True:
            try:
                c, _ = srv.accept()
            except OSError:
                return

            def serve(c=c):
                with c:
                    while True:
                        d = c.recv(65536)
                        if not d:
                            return
                        c.sendall(d)

            threading.Thread(target=serve, daemon=True).start()

    threading.Thread(target=loop, daemon=True).start()
    return srv


def start_proxy(target, **kw):
    p = netproxy.Proxy(("127.0.0.1", 0), target, **kw)
    threading.Thread(target=p.serve_forever, daemon=True).start()
    return p


def recv_exact(s, n, timeout=2.0):
    s.settimeout(timeout)
    buf = b""
    while len(buf) < n:
        d = s.recv(n - len(buf))
        if not d:
            break
        buf += d
    return buf


class ProxyTests(unittest.TestCase):
    def setUp(self):
        self.echo = echo_server()
        self.target = self.echo.getsockname()[:2]

    def tearDown(self):
        self.echo.close()

    def test_pass(self):
        p = start_proxy(self.target)
        with socket.create_connection(p.address) as s:
            s.sendall(b"hello")
            self.assertEqual(recv_exact(s, 5), b"hello")
        p.stop()

    def test_delay(self):
        p = start_proxy(self.target, mode="delay", delay_ms=150)
        with socket.create_connection(p.address) as s:
            t = time.monotonic()
            s.sendall(b"x")
            self.assertEqual(recv_exact(s, 1), b"x")
            self.assertGreaterEqual(time.monotonic() - t, 0.25)  # delayed both ways
        p.stop()

    def test_drop_after_bytes(self):
        p = start_proxy(self.target, mode="drop-after", nbytes=4)
        with socket.create_connection(p.address) as s:
            s.sendall(b"abcdefgh")
            got = recv_exact(s, 8)
            self.assertLessEqual(len(got), 4)
        p.stop()

    def test_blackhole_then_resume(self):
        p = start_proxy(self.target)
        with socket.create_connection(p.address) as s:
            p.set_mode({"mode": "blackhole", "duration_ms": 400})
            t = time.monotonic()
            s.sendall(b"late")
            self.assertEqual(recv_exact(s, 4), b"late")
            self.assertGreaterEqual(time.monotonic() - t, 0.35)
        p.stop()

    def test_reset_closes_connections(self):
        p = start_proxy(self.target)
        s = socket.create_connection(p.address)
        s.sendall(b"a")
        recv_exact(s, 1)
        p.set_mode({"mode": "reset"})
        s.settimeout(2)
        try:
            s.sendall(b"b")
            data = s.recv(10)
        except OSError:
            data = b""
        self.assertEqual(data, b"")
        s.close()
        p.stop()

    def test_control_rejects_unknown_mode_and_non_loopback(self):
        p = start_proxy(self.target)
        with self.assertRaises(ValueError):
            p.set_mode({"mode": "explode"})
        with self.assertRaises(ValueError):
            netproxy.parse_addr("10.0.0.1:80")
        p.stop()


class PayoutTests(unittest.TestCase):
    def post(self, port, body):
        c = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
        c.request("POST", "/payouts", json.dumps(body), {"Content-Type": "application/json"})
        r = c.getresponse()
        return r.status, json.loads(r.read() or b"{}")

    def test_idempotent_keys(self):
        srv, state = payout.serve(0)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        port = srv.server_address[1]
        a = self.post(port, {"key": "w1-p7", "provider": 7, "amount": 1500})
        b = self.post(port, {"key": "w1-p7", "provider": 7, "amount": 1500})
        self.assertEqual(a, b)
        self.assertEqual(len(state.paid), 1)
        self.assertEqual(self.post(port, {"key": "", "provider": 1, "amount": 5})[0], 400)
        srv.shutdown()

    def test_drop_after_commit_still_pays_once(self):
        srv, state = payout.serve(0, drop_every=1)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        port = srv.server_address[1]
        with self.assertRaises((http.client.HTTPException, OSError)):
            self.post(port, {"key": "w2-p1", "provider": 1, "amount": 10})
        self.assertEqual(len(state.paid), 1)  # committed before the drop
        status, rec = self.post(port, {"key": "w2-p1", "provider": 1, "amount": 10})
        self.assertEqual((status, rec["sequence"]), (200, 1))  # retry with the key: no second payout
        self.assertEqual(len(state.paid), 1)
        srv.shutdown()


if __name__ == "__main__":
    unittest.main(verbosity=1)
