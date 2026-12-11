#!/usr/bin/env python3
"""Application-level network-fault proxy (standard library only).

Sits between the coordinator and a worker on localhost and misbehaves on
request, so recovery code can be tested without real networks:

  pass        forward everything
  delay       wait --delay-ms before forwarding each chunk
  slow-drip   forward one byte every --delay-ms
  drop-after  forward --bytes bytes per connection, then close it
  blackhole   hold all traffic for --duration-ms (a partition), then resume
  reset       abort every open connection now (RST), then pass

The mode can be changed while running by sending one JSON line, for
example {"mode": "blackhole", "duration_ms": 3000}, to the control port.
Only loopback addresses are accepted for listening and targets.

Usage:
  netproxy.py --listen 127.0.0.1:0 --target 127.0.0.1:7501 [--control 127.0.0.1:0]
"""

import argparse
import json
import socket
import struct
import sys
import threading
import time

MODES = {"pass", "delay", "slow-drip", "drop-after", "blackhole", "reset"}
CHUNK = 65536
MAX_CONTROL_LINE = 4096


def parse_addr(text):
    host, _, port = text.rpartition(":")
    if host not in ("127.0.0.1", "localhost", "::1"):
        raise ValueError("only loopback addresses are allowed: " + text)
    return host, int(port)


class Proxy:
    def __init__(self, listen, target, mode="pass", delay_ms=0, nbytes=0, duration_ms=0):
        self.target = target
        self.lock = threading.Lock()
        self.conns = []
        self.set_mode({"mode": mode, "delay_ms": delay_ms, "bytes": nbytes, "duration_ms": duration_ms})
        self.server = socket.create_server(listen)
        self.address = self.server.getsockname()[:2]
        self.stopped = False

    def set_mode(self, cfg):
        mode = cfg.get("mode", "pass")
        if mode not in MODES:
            raise ValueError("unknown mode " + str(mode))
        with self.lock:
            self.mode = mode
            self.delay = max(0, int(cfg.get("delay_ms", 0))) / 1000.0
            self.limit = max(0, int(cfg.get("bytes", 0)))
            self.hold_until = time.monotonic() + max(0, int(cfg.get("duration_ms", 0))) / 1000.0
            if mode == "reset":
                for a, b in self.conns:
                    for s in (a, b):
                        try:
                            s.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
                            s.close()
                        except OSError:
                            pass
                self.conns = []
                self.mode = "pass"

    def serve_forever(self):
        while not self.stopped:
            try:
                client, _ = self.server.accept()
            except OSError:
                return
            try:
                upstream = socket.create_connection(self.target, timeout=5)
            except OSError:
                client.close()
                continue
            with self.lock:
                self.conns.append((client, upstream))
            sent = [0]
            for src, dst in ((client, upstream), (upstream, client)):
                threading.Thread(target=self.pump, args=(src, dst, sent), daemon=True).start()

    def pump(self, src, dst, sent):
        try:
            while True:
                data = src.recv(CHUNK)
                if not data:
                    break
                while True:
                    with self.lock:
                        mode, delay, limit, hold = self.mode, self.delay, self.limit, self.hold_until
                    if mode == "blackhole" and time.monotonic() < hold:
                        time.sleep(0.01)
                        continue
                    break
                if mode == "delay":
                    time.sleep(delay)
                if mode == "drop-after":
                    room = limit - sent[0]
                    if room <= 0:
                        break
                    data = data[:room]
                if mode == "slow-drip":
                    for i in range(len(data)):
                        dst.sendall(data[i:i + 1])
                        time.sleep(delay)
                else:
                    dst.sendall(data)
                sent[0] += len(data)
                if mode == "drop-after" and sent[0] >= limit:
                    break
        except OSError:
            pass
        finally:
            for s in (src, dst):
                try:
                    s.close()
                except OSError:
                    pass

    def serve_control(self, addr):
        ctl = socket.create_server(addr)
        self.control_address = ctl.getsockname()[:2]

        def loop():
            while not self.stopped:
                try:
                    c, _ = ctl.accept()
                except OSError:
                    return
                with c:
                    try:
                        line = c.makefile("rb").readline(MAX_CONTROL_LINE)
                        self.set_mode(json.loads(line))
                        c.sendall(b'{"ok":true}\n')
                    except (ValueError, OSError) as e:
                        c.sendall(json.dumps({"ok": False, "error": str(e)}).encode() + b"\n")

        threading.Thread(target=loop, daemon=True).start()

    def stop(self):
        self.stopped = True
        self.server.close()


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--listen", default="127.0.0.1:0")
    ap.add_argument("--target", required=True)
    ap.add_argument("--control", default="127.0.0.1:0")
    ap.add_argument("--mode", default="pass", choices=sorted(MODES))
    ap.add_argument("--delay-ms", type=int, default=0)
    ap.add_argument("--bytes", type=int, default=0)
    ap.add_argument("--duration-ms", type=int, default=0)
    a = ap.parse_args(argv)
    p = Proxy(parse_addr(a.listen), parse_addr(a.target), a.mode, a.delay_ms, a.bytes, a.duration_ms)
    p.serve_control(parse_addr(a.control))
    print(json.dumps({"listen": "%s:%d" % p.address, "control": "%s:%d" % p.control_address}), flush=True)
    p.serve_forever()


if __name__ == "__main__":
    main(sys.argv[1:])
