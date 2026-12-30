#!/usr/bin/env python3
"""Throwaway SFTP server used by the opt-in live publish test (tests/live_hosts.rs).

Speaks real SSH + SFTP (paramiko) so the app's own `/usr/bin/sftp` client can be driven
end to end without touching the user's sshd or any remote host:

    python sftp_server.py --port 2222 --user ilester --host-key host_ed25519 --authorized-keys authorized_keys

Authentication is public key only; the filesystem view is the local filesystem rooted at
`--root` (absolute SFTP paths are mapped inside that directory, so `/www/index.html`
lands at `<root>/www/index.html`).
"""
import argparse
import os
import posixpath
import socket
import sys
import threading

import paramiko
from paramiko import SFTPAttributes, SFTPHandle, SFTPServer, SFTPServerInterface


class Handle(SFTPHandle):
    def stat(self):
        try:
            return SFTPAttributes.from_stat(os.fstat(self.readfile.fileno()))
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def chattr(self, attr):
        return paramiko.SFTP_OK

    def read(self, offset, length):
        try:
            self.readfile.seek(offset)
            return self.readfile.read(length)
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def write(self, offset, data):
        try:
            self.writefile.seek(offset)
            self.writefile.write(data)
            self.writefile.flush()
            return paramiko.SFTP_OK
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def close(self):
        for f in (self.readfile, self.writefile):
            try:
                if f is not None:
                    f.close()
            except OSError:
                pass
        return paramiko.SFTP_OK


class LocalSFTPServer(SFTPServerInterface):
    ROOT = "/"

    def _real(self, path):
        # SFTP path -> real path inside ROOT. Both absolute and relative SFTP paths resolve
        # inside ROOT ("/" and "." are ROOT).
        p = posixpath.normpath("/" + path.replace("\\", "/")).lstrip("/")
        return os.path.join(self.ROOT, p) if p else self.ROOT

    def list_folder(self, path):
        real = self._real(path)
        try:
            out = []
            for name in os.listdir(real):
                attr = SFTPAttributes.from_stat(os.lstat(os.path.join(real, name)))
                attr.filename = name
                out.append(attr)
            return out
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def stat(self, path):
        try:
            return SFTPAttributes.from_stat(os.stat(self._real(path)))
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def lstat(self, path):
        try:
            return SFTPAttributes.from_stat(os.lstat(self._real(path)))
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def open(self, path, flags, attr):
        real = self._real(path)
        try:
            binary_flag = getattr(os, "O_BINARY", 0)
            flags |= binary_flag
            mode = getattr(attr, "st_mode", None) or 0o644
            fd = os.open(real, flags, mode)
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)
        if flags & os.O_WRONLY:
            fstr = "wb"
        elif flags & os.O_RDWR:
            fstr = "r+b"
        else:
            fstr = "rb"
        try:
            f = os.fdopen(fd, fstr)
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)
        h = Handle(flags)
        h.readfile = f
        h.writefile = f
        return h

    def remove(self, path):
        try:
            os.remove(self._real(path))
            return paramiko.SFTP_OK
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def rename(self, oldpath, newpath):
        try:
            os.rename(self._real(oldpath), self._real(newpath))
            return paramiko.SFTP_OK
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def mkdir(self, path, attr):
        try:
            os.mkdir(self._real(path))
            return paramiko.SFTP_OK
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def rmdir(self, path):
        try:
            os.rmdir(self._real(path))
            return paramiko.SFTP_OK
        except OSError as e:
            return SFTPServer.convert_errno(e.errno)

    def canonicalize(self, path):
        # Report the SFTP-visible absolute path (inside ROOT), not the host path.
        p = posixpath.normpath("/" + path.replace("\\", "/"))
        return p

    def chattr(self, path, attr):
        return paramiko.SFTP_OK


class Server(paramiko.ServerInterface):
    def __init__(self, user, allowed_keys):
        self.user = user
        self.allowed_keys = allowed_keys

    def check_channel_request(self, kind, chanid):
        if kind == "session":
            return paramiko.OPEN_SUCCEEDED
        return paramiko.OPEN_FAILED_ADMINISTRATIVELY_PROHIBITED

    def get_allowed_auths(self, username):
        return "publickey"

    def check_auth_publickey(self, username, key):
        if username == self.user and any(k == key for k in self.allowed_keys):
            return paramiko.AUTH_SUCCESSFUL
        return paramiko.AUTH_FAILED


def load_key(path):
    for cls in (paramiko.Ed25519Key, paramiko.RSAKey, paramiko.ECDSAKey):
        try:
            return cls(filename=path)
        except Exception:  # noqa: BLE001 - try the next key type
            continue
    raise SystemExit(f"unsupported private key: {path}")


def handle_client(sock, args, host_key, authorized):
    try:
        t = paramiko.Transport(sock)
        t.add_server_key(host_key)
        LocalSFTPServer.ROOT = args.root
        t.set_subsystem_handler("sftp", SFTPServer, LocalSFTPServer)
        t.start_server(server=Server(args.user, authorized))
        while t.is_active():
            chan = t.accept(timeout=0.5)
            if chan is None:
                continue
            # SFTPServer runs on its own thread; keep the channel open until the client goes.
            while chan.active:
                if chan.recv_ready():
                    chan.recv(4096)
                else:
                    threading.Event().wait(0.05)
    except Exception as e:  # noqa: BLE001
        print(f"sftp: client error: {e}", file=sys.stderr, flush=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=2222)
    ap.add_argument("--root", required=True)
    ap.add_argument("--user", required=True)
    ap.add_argument("--host-key", required=True)
    ap.add_argument("--authorized-keys", required=True)
    args = ap.parse_args()

    host_key = load_key(args.host_key)
    authorized = [load_key(p) for p in args.authorized_keys.split(",")]

    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("127.0.0.1", args.port))
    s.listen(16)
    print(f"sftp listening on 127.0.0.1:{args.port} root={args.root} user={args.user}", flush=True)
    while True:
        conn, _ = s.accept()
        threading.Thread(target=handle_client, args=(conn, args, host_key, authorized), daemon=True).start()


if __name__ == "__main__":
    main()
