import json
import sys


def ticket_price(age):
    if not 0 <= age <= 120:
        raise ValueError("no such age")
    if age < 5:
        return 0
    if age < 16:
        return 6
    return 8 if age >= 65 else 12


for line in sys.stdin:
    case = json.loads(line)
    try:
        reply = {"id": case["id"], "ok": ticket_price(*case["args"])}
    except ValueError:
        reply = {"id": case["id"], "rejected": True}
    print(json.dumps(reply), flush=True)
