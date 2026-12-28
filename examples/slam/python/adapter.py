"""Adapter: reads one case per line on stdin, answers on stdout.

    python3 adapter.py              the correct implementation (slam.py)
    python3 adapter.py slam_float64 the one that uses ordinary floats
"""

import importlib
import json
import struct
import sys

impl = importlib.import_module(sys.argv[1] if len(sys.argv) > 1 else "slam")
sys.stdin.reconfigure(encoding="utf-8")


def decode(arg):
    if isinstance(arg, dict):
        return struct.unpack(">f", bytes.fromhex(arg["f32"][2:]))[0]
    return arg


for line in sys.stdin:
    case = json.loads(line)
    reply = {"id": case["id"]}
    try:
        reply["ok"] = getattr(impl, case["requirement"])(*map(decode, case["args"]))
    except impl.Rejected:
        reply["rejected"] = True
    print(json.dumps(reply))
