#!/usr/bin/env python3
"""Generate spec/fixtures/*.cbor.hex and fixtures.json.

Canonical CBOR as cbor2 produces it with canonical=True: integer keys ascending,
text keys ordered by length then bytewise, floats in shortest lossless form.
This matches wyrm-core's encoder; the Rust test asserts byte equality.

Usage:  python spec/fixtures/gen.py           # regenerate
        python spec/fixtures/gen.py --check   # exit 1 if on-disk fixtures differ
"""
import json
import sys
from pathlib import Path

import cbor2

HERE = Path(__file__).resolve().parent
TS = 1760000000123456
PTOK = b"\x01" + b"\x00" * 8  # placeholder: version byte + 8 bytes


def fixtures():
    fx = []

    def add(name, desc, obj, note=None):
        b = cbor2.dumps(obj, canonical=True)
        fx.append({"name": name, "description": desc, "hex": b.hex(), "len": len(b), "json": obj, "note": note})

    # ~val
    add("val_number", "~val: a number, good, uhlc ts", {0: 21.4, 1: 0, 2: TS})
    add("val_bool_bad", "~val: bool, bad quality", {0: False, 1: 2, 2: TS})
    add("val_string", "~val: a string", {0: "on", 1: 0, 2: TS})
    add("val_enum_idx", "~val: an enum as its index", {0: 2, 1: 0, 2: TS})
    add("val_binary", "~val: raw bytes", {0: b"\x01\x02\x03\x04", 1: 0, 2: TS})
    add("val_uncertain", "~val: uncertain/stale after a restart", {0: 21.4, 1: 1, 2: TS})
    # 0.2.42 (ADR 0076): dataflows/<id>/progress/<pipeline>
    add("val_flow_progress", "~val of the node progress/<pipeline>: the last run and its steps",
        {0: {"pipeline": "main", "run": 3, "state": "running", "start": TS,
             "steps": {"backup": {"state": "done", "start": TS, "end": TS + 400000},
                       "j1/copy": {"state": "running", "message": "file 2 of 5", "start": TS + 400000,
                                   "count": 1, "total": 5},
                       "notify": {"state": "pending"}}},
         1: 0, 2: TS + 900000})
    # 0.2.43 (ADR 0076 §1): the steps of a repeat's instances and their aggregate; 0.2.44: an
    # instance is its row number, `rows` in row order with the label of the `key` column
    add("val_flow_progress_repeat", "~val of the node progress/<pipeline> with a repeat: the steps of the instances (by row number) and the field repeated",
        {0: {"pipeline": "main", "run": 1, "state": "running", "start": TS,
             "steps": {"r/0/work": {"state": "done", "start": TS, "end": TS + 200000},
                       "r/1/work": {"state": "failed", "message": "timeout", "start": TS,
                                    "end": TS + 300000},
                       "r/2/work": {"state": "running", "start": TS + 100000}},
             "repeated": {"r/work": {"state": "running", "instances": 3, "done": 1, "failed": 1,
                                     "running": 1,
                                     "rows": [{"row": 0, "step": "r/0/work", "label": "a"},
                                              {"row": 1, "step": "r/1/work", "label": "a"},
                                              {"row": 2, "step": "r/2/work"}]}}},
         1: 0, 2: TS + 400000})

    # ~val?history=
    add("hist_raw", "~val?history=: rows [t, v, q]", [[TS, 21.4, 0], [TS + 500000, 21.5, 1], [TS + 1000000, None, 2]])
    add("hist_agg", "~val?history=&agg=avg&window=1m: rows [t_start, v]", [[TS, 21.45], [TS + 60000000, 22]])

    # ~meta
    add("meta_number_full", "full ~meta of a numeric leaf node (is=wy:number, type=number)",
        {0: 2, 1: 1, 2: "°C", 4: 0, 5: 0,
         6: {"precision": 1, "min": -40.0, "max": 120.0, "interval_ms": 1000},
         7: {"display": "Supply air temp", "tag": ["hvac", "floor2"]}, 10: 17})
    add("meta_folder_full", "full ~meta of a container with the action reset",
        {0: 1, 9: ["supply_temp", "return_temp", "fan"], 10: 5, 14: 3,
         8: {"reset": {"params": {"mode": {1: 4, 3: ["soft", "hard"]}}, "result": 0, "stream": False}}})
    add("meta_action_ui", "~meta of a driver's connection: actions with display/group, parameters with display/description/placeholder/editor; edit with clears (0.2.38)",
        {0: 1, 10: 4,
         8: {"add_device": {"params": {
                 "name": {1: 2, "required": True, "display": "Name"},
                 "unit": {1: 1, "default": 1, "display": "Slave ID", "description": "1..247"},
                 "host": {1: 2, "placeholder": "10.0.1.199"},
                 "password": {1: 2, "editor": "password"}},
                 "level": 4, "display": "Add device", "group": "new"},
             "edit": {"params": {"max": {1: 1, "clears": True, "display": "Max"}},
                      "level": 4, "display": "Edit", "group": "edit"},
             "restart": {"params": {}, "level": 4, "display": "Restart"},
             "remove": {"params": {}, "level": 4, "display": "Remove", "group": "edit"}}})
    add("meta_profile_only", "~meta of a child that matches its profile in full", {0: 2, 10: 3})
    add("meta_view_list", "~meta?view=list: the array of children, short form", [
        {0: 2, 1: 1, 2: "°C", 11: False, 10: 17, 12: "Supply air temp"},
        {0: 2, 1: 1, 11: False, 10: 9, 16: True},
        {0: 4, 1: 3, 11: False, 10: 2, 4: 2, 13: True},
        {0: 1, 11: True, 10: 5, 17: True},
    ])
    add("meta_view_keys", "~meta?view=keys: prefix-compressed keys (a '/' suffix = push, '' = pop)",
        ["ahu1/", "supply_temp", "return_temp", "fan", "", "ahu2/", "supply_temp", ""])
    add("meta_patch", "~meta patch: {rev, patch}", {10: 18, "patch": {4: 2}})
    add("profile_extends", "pub/<profile>/~meta: the ~meta fields + the text key extends",
        {1: 1, 2: "°C", "extends": "wy:number"})

    # attachment
    add("att_reply_ok", "attachment of a set/invoke answer: ok", {0: 0})
    add("att_reply_err", "attachment of an answer: out_of_range with a detail", {0: 0x29, 7: "value 150 > max 120"})
    add("att_stream_mid", "attachment of a stream answer", {9: 7, 10: 3, 11: False})
    add("att_stream_last", "attachment of the last answer of a stream", {9: 7, 10: 4, 11: True})
    add("att_refreshed", "attachment: the cache is not valid", {0: 2, 3: True})
    add("att_304", "attachment: ~meta has not changed since rev", {0: 0, 8: 17})
    add("att_request_set", "attachment of a set request with a ptok (placeholder) and a trace",
        {4: PTOK, 12: "user:olena", 13: b"\xde\xad\xbe\xef" * 4})
    add("att_request_flow", "attachment of a request from a flow with maxperm=write", {4: PTOK, 5: 3, 12: "flow:peak-shaving"})
    add("att_zstd", "attachment of a list answer with compression", {0: 0, 14: "zstd"})

    # ptok claims (unsigned body)
    add("ptok_claims_v1", "ptok v1 claims (before signing): 0x01 || cbor(claims) || ed25519 sig(64)",
        {"sub": "user:olena", "roles": ["operator"],
         "grants": [{"k": "wy/plant-a/downstream/**", "p": 2}, {"k": "wy/plant-a/downstream/bacnet/**", "p": 3},
                    {"k": "wy/plant-a/sys/**", "p": 0}],
         "max": 3, "iat": 1760000000, "exp": 1760000300, "jti": b"\x11" * 16, "site": "plant-a"})
    add("ptok_claims_auth", "ptok claims of an action token with \"auth\": all grants of the caller (only for checks in their name)",
        {"sub": "user:olena", "roles": [],
         "grants": [{"k": "wy/plant-a/downstream/**", "p": 3}],
         "auth": [{"k": "wy/plant-a/downstream/**", "p": 3}, {"k": "wy/plant-a/downstream/plc1/**", "p": 1},
                  {"k": "wy/plant-a/dataflows/**", "p": 2}],
         "max": 3, "iat": 1760000000, "exp": 1760000300, "jti": b"\x22" * 16, "site": "plant-a"})
    add("ptok_claims_args", "ptok claims of an approval bound to its arguments: \"args\" = SHA-256 of the request body",
        {"sub": "user:olena", "roles": [],
         "grants": [{"k": "wy/plant-a/sys/links/~act/install_url", "p": 4}],
         "args": bytes(range(32)),
         "max": 4, "iat": 1760000000, "exp": 1760000300, "jti": b"\x33" * 16, "site": "plant-a"})
    return fx


def jsonable(o):
    if isinstance(o, bytes):
        return o.hex()
    if isinstance(o, dict):
        return {str(k): jsonable(v) for k, v in o.items()}
    if isinstance(o, list):
        return [jsonable(x) for x in o]
    return o


def render(fx):
    return json.dumps([{**f, "json": jsonable(f["json"])} for f in fx], ensure_ascii=False, indent=1) + "\n"


def main():
    fx = fixtures()
    text = render(fx)
    if "--check" in sys.argv:
        ok = (HERE / "fixtures.json").read_text(encoding="utf-8") == text
        for f in fx:
            ok &= (HERE / f"{f['name']}.cbor.hex").read_text() == f["hex"] + "\n"
        print("fixtures in sync" if ok else "fixtures OUT OF SYNC — run gen.py")
        sys.exit(0 if ok else 1)
    (HERE / "fixtures.json").write_text(text, encoding="utf-8")
    for f in fx:
        (HERE / f"{f['name']}.cbor.hex").write_text(f["hex"] + "\n")
    print(f"{len(fx)} fixtures, {sum(f['len'] for f in fx)} bytes")


if __name__ == "__main__":
    main()
