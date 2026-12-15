#!/usr/bin/env python3
"""Poll real development discovery, JWKS and API readiness; never accept a fake token."""
import argparse
import re
import json
import time
import urllib.error
import urllib.request

ISSUER = "http://localhost:8081/auth/v1/"
BASE = "http://127.0.0.1:8080"


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())


def read(url):
    with OPENER.open(url, timeout=8) as response:
        data = response.read(262145)
        if len(data) > 262144:
            raise ValueError("oversized JSON")
        return json.loads(data)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base",default=BASE)
    args=parser.parse_args()
    if not re.fullmatch(r"http://127\.0\.0\.1:[0-9]+",args.base): parser.error("Use a loopback API origin")
    if not __debug__:
        raise SystemExit("Qualification must not run with Python assertions disabled")
    deadline = time.monotonic() + 150
    while time.monotonic() < deadline:
        try:
            doc = read(ISSUER + ".well-known/openid-configuration")
            assert doc["issuer"] == ISSUER
            jwks = doc["jwks_uri"]
            assert jwks.startswith(ISSUER) and "?" not in jwks and "#" not in jwks
            keys = read(jwks)["keys"]
            assert any(k.get("kty") == "OKP" and k.get("crv") == "Ed25519" for k in keys)
            assert read(args.base + "/health/live") == {"status": "live"}
            assert read(args.base + "/health/ready") == {"status": "ready"}
            try:
                read(args.base + "/api/v1/identity")
            except urllib.error.HTTPError as error:
                assert error.code == 401
                assert error.headers.get("WWW-Authenticate") == "Bearer"
            else:
                raise AssertionError("unauthenticated probe unexpectedly succeeded")
            print("PASS: discovery, Ed25519 keys, readiness, unauthenticated probe rejection (not login qualification)")
            return 0
        except (OSError, ValueError, AssertionError, KeyError, TypeError):
            time.sleep(2)
    print("FAIL: real development stack did not satisfy discovery/readiness/probe checks")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
