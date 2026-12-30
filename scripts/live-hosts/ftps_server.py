#!/usr/bin/env python3
"""Throwaway explicit-TLS FTP server for the opt-in live publish test (tests/live_hosts.rs).

Uses pyftpdlib (`pip install pyftpdlib`). Control and data channels both require TLS
(equivalent to curl's `--ssl-reqd`). The certificate is self-signed for 127.0.0.1; trust it
in the client by exporting `CURL_CA_BUNDLE=<cert.pem>`.

    python ftps_server.py --port 2121 --root /tmp/hkftp/root --user deploy --password s3cret \
        --cert cert.pem --key key.pem
"""
import argparse

from pyftpdlib.authorizers import DummyAuthorizer
from pyftpdlib.handlers import TLS_FTPHandler
from pyftpdlib.servers import FTPServer


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=2121)
    ap.add_argument("--root", required=True)
    ap.add_argument("--user", required=True)
    ap.add_argument("--password", required=True)
    ap.add_argument("--cert", required=True)
    ap.add_argument("--key", required=True)
    args = ap.parse_args()

    authorizer = DummyAuthorizer()
    # Full read/write/delete/mkdir permissions for the test account.
    authorizer.add_user(args.user, args.password, args.root, perm="elradfmwMT")

    handler = TLS_FTPHandler
    handler.certfile = args.cert
    handler.keyfile = args.key
    handler.tls_control_required = True
    handler.tls_data_required = True
    handler.authorizer = authorizer
    handler.passive_ports = range(61000, 61050)

    server = FTPServer(("127.0.0.1", args.port), handler)
    print(f"ftps listening on 127.0.0.1:{args.port} root={args.root} user={args.user}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
