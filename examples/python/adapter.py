"""Adapter: reads one case per line on stdin, answers on stdout.

It serves every example, so the same command matches any of the specs.

    python3 adapter.py                  the implementations in this folder
    python3 adapter.py fibonacci_binet  the same, with functions from that
                                        module replacing the usual ones
"""

import importlib
import json
import struct
import sys

from common import Rejected

sys.stdin.reconfigure(encoding="utf-8")

functions = {}
for module in ["fizzbuzz", "leap_year", "fibonacci", "roman", "shortest_path"] + sys.argv[1:]:
    for name, value in vars(importlib.import_module(module)).items():
        if callable(value) and not name.startswith("_"):
            functions[name] = value


def decode(arg):
    # An f32 arrives as its raw bits: {"f32": "0x41200000"}.
    if isinstance(arg, dict):
        return struct.unpack(">f", bytes.fromhex(arg["f32"][2:]))[0]
    return arg


for line in sys.stdin:
    case = json.loads(line)
    reply = {"id": case["id"]}
    try:
        reply["ok"] = functions[case["requirement"]](*map(decode, case["args"]))
    except Rejected:
        reply["rejected"] = True
    print(json.dumps(reply))
