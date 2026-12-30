#!/usr/bin/env python3
"""Loopback git smart-HTTP server that demands Basic auth, for the live push check.

Every request re-executes git-http-backend (the same backend GitHub's git front end
speaks to) after checking the Authorization header. The log records one line per request
with the scheme, the decoded username and whether the password matched, so the test can
tell "git never sent credentials" apart from "the server refused them".

  python3 git_auth_server.py --port 2399 --root DIR --user x-access-token \
      --password TOKEN --log FILE
"""
import argparse
import base64
import os
import subprocess
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

GIT_EXEC = subprocess.check_output(["git", "--exec-path"], text=True).strip()
BACKEND = os.path.join(GIT_EXEC, "git-http-backend")


def decode_basic(header):
    if not header.startswith("Basic "):
        return None
    try:
        raw = base64.b64decode(header[len("Basic "):].strip()).decode("utf-8")
    except Exception:
        return None
    if ":" not in raw:
        return None
    user, _, password = raw.partition(":")
    return user, password


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server_version = "hugokit-git-auth"

    def log_message(self, fmt, *args):
        pass

    def deny(self):
        self.send_response(401)
        self.send_header("WWW-Authenticate", 'Basic realm="hugokit-live"')
        self.send_header("Content-Length", "0")
        self.end_headers()

    def handle_git(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length) if length else b""
        header = self.headers.get("Authorization", "")
        pair = decode_basic(header)
        ok = pair is not None and pair[0] == self.server.expect_user and pair[1] == self.server.expect_pass
        scheme = header.split(" ", 1)[0] if header else "none"
        user = pair[0] if pair else "-"
        with open(self.server.log_path, "a") as log:
            log.write(
                "METHOD=%s PATH=%s SCHEME=%s USER=%s AUTH_OK=%d\n"
                % (self.command, self.path.split("?", 1)[0], scheme, user, 1 if ok else 0)
            )
        if not ok:
            self.deny()
            return
        path, _, query = self.path.partition("?")
        env = dict(os.environ)
        env.update(
            {
                "GIT_PROJECT_ROOT": self.server.root,
                "GIT_HTTP_EXPORT_ALL": "1",
                "PATH_INFO": path,
                "QUERY_STRING": query,
                "REQUEST_METHOD": self.command,
                "CONTENT_TYPE": self.headers.get("Content-Type", ""),
                "CONTENT_LENGTH": str(len(body)),
                "REMOTE_USER": user,
                "REMOTE_ADDR": "127.0.0.1",
                "HTTP_GIT_PROTOCOL": self.headers.get("Git-Protocol", ""),
            }
        )
        proc = subprocess.run([BACKEND], input=body, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        head, _, payload = proc.stdout.partition(b"\r\n\r\n")
        status = "200 OK"
        headers = []
        for line in head.decode("latin-1").split("\r\n"):
            if not line:
                continue
            name, _, value = line.partition(":")
            if name.lower() == "status":
                status = value.strip()
            else:
                headers.append((name.strip(), value.strip()))
        code = int(status.split(" ", 1)[0])
        reason = status.split(" ", 1)[1] if " " in status else ""
        self.send_response_only(code, reason)
        for name, value in headers:
            self.send_header(name, value)
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        self.handle_git()

    def do_POST(self):
        self.handle_git()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--root", required=True)
    ap.add_argument("--user", default="x-access-token")
    ap.add_argument("--password", required=True)
    ap.add_argument("--log", required=True)
    args = ap.parse_args()
    httpd = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    httpd.root = os.path.abspath(args.root)
    httpd.expect_user = args.user
    httpd.expect_pass = args.password
    httpd.log_path = args.log
    httpd.serve_forever()


if __name__ == "__main__":
    main()
