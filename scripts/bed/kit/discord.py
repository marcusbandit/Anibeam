"""A stand-in Discord client: the local IPC socket (a named pipe on Windows) that the app finds
through ANIBEAM_DISCORD_IPC. It answers the handshake with READY, takes every command,
keeps each activity it is sent, and can hand the app a Join the way Discord does."""

import itertools
import json
import os
import pathlib
import socket
import struct
import sys
import threading
import time

HANDSHAKE, FRAME, CLOSE, PING, PONG = 0, 1, 2, 3, 4
_names = itertools.count(1)


class Discord:
    def __init__(self, folder: pathlib.Path):
        self.events, self.lock = [], threading.Lock()
        self.conn = None
        self.handshakes = 0
        if sys.platform == "win32":
            self.path = rf"\\.\pipe\anibeam-bed-{os.getpid()}-{next(_names)}"
            threading.Thread(target=self._pipes, daemon=True).start()
        else:
            # Short: a socket's path takes 104 characters on a Mac
            self.path = str(folder / f"d{next(_names)}")
            self.server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            self.server.bind(self.path)
            self.server.listen(4)
            threading.Thread(target=self._accept, daemon=True).start()

    # ---- what a check reads

    def note(self, kind, **more):
        with self.lock:
            self.events.append({"at": round(time.time(), 2), "kind": kind, **more})

    def activities(self):
        """Every SET_ACTIVITY's activity, None for a clear, in order, with when it came."""
        with self.lock:
            return [(e["at"], e["activity"]) for e in self.events if e["kind"] == "activity"]

    def wait(self, test, timeout=30.0):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            got = test()
            if got:
                return got
            time.sleep(0.2)
        return test()

    def join(self, secret: str):
        """Someone pressed Join on Discord: the other side's secret, unasked."""
        self._send(FRAME, {"cmd": "DISPATCH", "evt": "ACTIVITY_JOIN", "nonce": None, "data": {"secret": secret}})
        self.note("sent-join", secret=secret)

    # ---- the wire

    def _accept(self):
        while True:
            c, _ = self.server.accept()
            threading.Thread(target=self._serve, args=(Sock(c),), daemon=True).start()

    def _pipes(self):
        while True:
            p = Pipe(self.path)
            p.connect()
            self._serve(p)

    def _send(self, op, value):
        c = self.conn
        if c is None:
            raise RuntimeError("no app is connected to the stand-in Discord")
        body = json.dumps(value).encode()
        c.write(struct.pack("<II", op, len(body)) + body)

    def _serve(self, c):
        self.note("connected")
        try:
            while True:
                op, n = struct.unpack("<II", c.read(8))
                value = json.loads(c.read(n) or b"{}")
                if op == HANDSHAKE:
                    self.conn = c
                    self.handshakes += 1
                    self.note("handshake", client_id=value.get("client_id"), v=value.get("v"))
                    self._send(FRAME, {"cmd": "DISPATCH", "evt": "READY", "nonce": None, "data": {
                        "v": 1, "user": {"id": "1000000000000000001", "username": "alex", "global_name": "Alex Example"}}})
                elif op == PING:
                    self._send(PONG, value)
                elif op == CLOSE:
                    break
                elif op == FRAME:
                    cmd, nonce, args = value.get("cmd"), value.get("nonce"), value.get("args", {})
                    if cmd == "SET_ACTIVITY":
                        self.note("activity", activity=args.get("activity"), pid=args.get("pid"))
                        self._send(FRAME, {"cmd": cmd, "evt": None, "nonce": nonce, "data": args.get("activity")})
                    elif cmd == "SUBSCRIBE":
                        self.note("subscribe", evt=value.get("evt"))
                        self._send(FRAME, {"cmd": cmd, "evt": None, "nonce": nonce, "data": {"evt": value.get("evt")}})
                    else:
                        self.note("command", cmd=cmd, args=args)
                        self._send(FRAME, {"cmd": cmd, "evt": None, "nonce": nonce, "data": {}})
        except (OSError, ValueError, struct.error, EOFError):
            pass
        finally:
            if self.conn is c:
                self.conn = None
            c.close()
            self.note("closed")


class Sock:
    def __init__(self, s):
        self.s, self.wlock = s, threading.Lock()

    def read(self, n):
        out = b""
        while len(out) < n:
            got = self.s.recv(n - len(out))
            if not got:
                raise EOFError
            out += got
        return out

    def write(self, data):
        with self.wlock:
            self.s.sendall(data)

    def close(self):
        self.s.close()


class Pipe:
    """One instance of a named pipe, overlapped so a write can go while a read waits."""

    def __init__(self, path):
        import _winapi

        self.w = _winapi
        self.h = _winapi.CreateNamedPipe(
            path, _winapi.PIPE_ACCESS_DUPLEX | _winapi.FILE_FLAG_OVERLAPPED,
            _winapi.PIPE_TYPE_BYTE | _winapi.PIPE_READMODE_BYTE | _winapi.PIPE_WAIT,
            _winapi.PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, _winapi.NULL)
        self.wlock = threading.Lock()

    def connect(self):
        ov = self.w.ConnectNamedPipe(self.h, overlapped=True)
        try:
            ov.GetOverlappedResult(True)
        except OSError as e:
            if getattr(e, "winerror", None) != 535:  # ERROR_PIPE_CONNECTED
                raise

    def read(self, n):
        out = b""
        while len(out) < n:
            ov, _ = self.w.ReadFile(self.h, n - len(out), overlapped=True)
            got, _ = ov.GetOverlappedResult(True)
            data = ov.getbuffer()[:got]
            if not data:
                raise EOFError
            out += bytes(data)
        return out

    def write(self, data):
        with self.wlock:
            ov, _ = self.w.WriteFile(self.h, data, overlapped=True)
            ov.GetOverlappedResult(True)

    def close(self):
        try:
            self.w.CloseHandle(self.h)
        except OSError:
            pass
