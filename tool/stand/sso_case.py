#!/usr/bin/env python3
"""One sign-in through the gateway's browser flow (ADR 0060 §4), with no browser.

The script is the native client and the browser at once: it starts an attempt, walks the
IdP's pages (dex with its LDAP connector: one login form), lets the gateway's callback send
it back, and exchanges the one-time code for a session. It then reads `/api/me`.

    sso_case.py --gateway https://host:8470 --ca ca.pem --method dex \
        --user alice --password-file /root/stand-ldap-users.pass --expect role:engineer

`--expect` is `role:<name>` (a session with that role), `no_role` (a session that can only
ask for access) or `refused` (the IdP gives no person: wrong password). Exit 0 when what
happened is what was expected. The password is read from a file and the session is never
printed.
"""

import argparse
import base64
import hashlib
import html
import http.cookiejar
import os
import re
import ssl
import struct
import sys
import urllib.error
import urllib.parse
import urllib.request

RETURN = "http://127.0.0.1:47319/sso"  # nothing listens there: the script reads the redirect


def enc(v):
    """Canonical CBOR of text, and of a map of text to text."""
    def head(major, n):
        if n < 24:
            return bytes([major << 5 | n])
        if n < 256:
            return bytes([major << 5 | 24, n])
        return bytes([major << 5 | 25]) + struct.pack(">H", n)
    if isinstance(v, str):
        b = v.encode()
        return head(3, len(b)) + b
    keys = sorted(v, key=lambda k: (len(k.encode()), k.encode()))
    return head(5, len(v)) + b"".join(enc(k) + enc(v[k]) for k in keys)


def dec(b, i=0):
    """A CBOR value at `i` and the place after it."""
    major, info = b[i] >> 5, b[i] & 31
    i += 1
    if major == 7:
        if info in (20, 21):
            return info == 21, i
        if info in (22, 23):
            return None, i
        size = {25: 2, 26: 4, 27: 8}[info]
        return struct.unpack(">" + {2: "e", 4: "f", 8: "d"}[size], b[i:i + size])[0], i + size
    if info < 24:
        n = info
    else:
        size = {24: 1, 25: 2, 26: 4, 27: 8}[info]
        n, i = int.from_bytes(b[i:i + size], "big"), i + size
    if major == 0:
        return n, i
    if major == 1:
        return -1 - n, i
    if major in (2, 3):
        raw = b[i:i + n]
        return (raw if major == 2 else raw.decode()), i + n
    if major == 4:
        out = []
        for _ in range(n):
            x, i = dec(b, i)
            out.append(x)
        return out, i
    if major == 5:
        out = {}
        for _ in range(n):
            k, i = dec(b, i)
            out[k], i = dec(b, i)
        return out, i
    return dec(b, i)  # a tag: its content


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):
        return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--gateway", required=True)
    ap.add_argument("--ca", required=True)
    ap.add_argument("--method", required=True)
    ap.add_argument("--user", required=True)
    ap.add_argument("--password-file")
    ap.add_argument("--wrong-password", action="store_true")
    ap.add_argument("--expect", required=True)
    a = ap.parse_args()
    password = "not-the-password"
    if not a.wrong_password:
        with open(a.password_file, encoding="utf-8") as f:
            password = f.read().strip()

    ctx = ssl.create_default_context(cafile=a.ca)
    ctx.verify_flags &= ~ssl.VERIFY_X509_STRICT  # site CA certificates carry no key identifier
    opener = urllib.request.build_opener(
        NoRedirect, urllib.request.HTTPSHandler(context=ctx),
        urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))

    def call(url, data=None, headers=None):
        """(status, headers, body); a redirect and an error status are answers too."""
        req = urllib.request.Request(url, data=data, headers=headers or {})
        try:
            with opener.open(req, timeout=20) as r:
                return r.status, r.headers, r.read()
        except urllib.error.HTTPError as e:
            return e.code, e.headers, e.read()

    def api(path, body=None, bearer=None):
        h = {"Content-Type": "application/cbor"}
        if bearer:
            h["Authorization"] = "Bearer " + bearer
        status, _, raw = call(a.gateway + path, None if body is None else enc(body), h)
        try:
            return status, dec(raw)[0] if raw else {}
        except (IndexError, KeyError, ValueError, struct.error):
            return status, {"raw": raw[:120].decode("utf-8", "replace")}

    def end(got):
        print("got:", got, "| expected:", a.expect)
        sys.exit(0 if got == a.expect else 1)

    verifier = base64.urlsafe_b64encode(os.urandom(48)).rstrip(b"=").decode()
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
    status, started = api(f"/api/sso/{a.method}/start",
                          {"client": "stand", "return": RETURN, "challenge": challenge})
    if status != 200:
        end(f"start: HTTP {status} {started.get('code') or started.get('message') or ''}".strip())
    url, attempt = started["url"], started["attempt"]
    idp = urllib.parse.urlsplit(url)
    print("start: an attempt, the browser goes to", f"{idp.scheme}://{idp.netloc}{idp.path}")

    posted = False
    for _ in range(12):
        if url.startswith(RETURN):
            break
        status, headers, body = call(url)
        if status in (301, 302, 303, 307):
            url = urllib.parse.urljoin(url, headers["Location"])
            continue
        if status != 200:
            end(f"page: HTTP {status} at {urllib.parse.urlsplit(url).path}")
        page = body.decode("utf-8", "replace")
        if posted or 'name="password"' not in page:
            end("refused" if posted else "page: no login form")
        action = re.search(r'<form[^>]*action="([^"]*)"', page)
        target = urllib.parse.urljoin(url, html.unescape(action.group(1))) if action else url
        form = urllib.parse.urlencode({"login": a.user, "password": password}).encode()
        posted = True
        status, headers, body = call(target, form, {"Content-Type": "application/x-www-form-urlencoded"})
        if status not in (301, 302, 303):
            end("refused")  # the form again, with the IdP's error
        url = urllib.parse.urljoin(target, headers["Location"])
    else:
        end("page: too many redirects")

    back = urllib.parse.parse_qs(urllib.parse.urlsplit(url).query)
    if back.get("attempt", [""])[0] != attempt or "code" not in back:
        end("return: " + (back.get("error", ["no code"])[0]))
    status, session = api("/api/sso/exchange",
                          {"attempt": attempt, "code": back["code"][0], "verifier": verifier})
    if status != 200 or "session" not in session:
        end(f"exchange: HTTP {status} {session.get('code') or session.get('message') or ''}".strip())
    # the one-time code is spent: a second exchange must give nothing
    again, _ = api("/api/sso/exchange", {"attempt": attempt, "code": back["code"][0], "verifier": verifier})
    if again == 200:
        end("exchange: the one-time code worked twice")
    if session.get("code") == "no_role":
        end("no_role")
    status, me = api("/api/me", bearer=session["session"])
    if status != 200:
        end(f"me: HTTP {status}")
    roles = me.get("roles") or []
    print("me:", {k: me.get(k) for k in ("user", "name", "roles", "source") if k in me})
    end("role:" + roles[0] if len(roles) == 1 else "roles:" + ",".join(map(str, roles)))


if __name__ == "__main__":
    main()
