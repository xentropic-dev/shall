// Adapter: reads one case per line on stdin, answers on stdout.
package main

import (
	"bufio"
	"encoding/json"
	"math"
	"os"
	"strconv"
)

type request struct {
	ID          int64             `json:"id"`
	Requirement string            `json:"requirement"`
	Args        []json.RawMessage `json:"args"`
}

func f32Arg(raw json.RawMessage) float32 {
	var wrapped struct {
		F32 string `json:"f32"`
	}
	if err := json.Unmarshal(raw, &wrapped); err != nil {
		panic(err)
	}
	bits, err := strconv.ParseUint(wrapped.F32[2:], 16, 32)
	if err != nil {
		panic(err)
	}
	return math.Float32frombits(uint32(bits))
}

func intArg(raw json.RawMessage) int64 {
	var n int64
	if err := json.Unmarshal(raw, &n); err != nil {
		panic(err)
	}
	return n
}

func textArg(raw json.RawMessage) string {
	var s string
	if err := json.Unmarshal(raw, &s); err != nil {
		panic(err)
	}
	return s
}

func main() {
	in := bufio.NewScanner(os.Stdin)
	in.Buffer(make([]byte, 1<<20), 1<<20)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	enc := json.NewEncoder(out)

	for in.Scan() {
		var r request
		if err := json.Unmarshal(in.Bytes(), &r); err != nil {
			panic(err)
		}
		a := r.Args
		var result any
		var err error
		switch r.Requirement {
		case "slam_distance":
			result, err = SlamDistance(f32Arg(a[0]), f32Arg(a[1]))
		case "tiles_travelled":
			result, err = TilesTravelled(f32Arg(a[0]), f32Arg(a[1]), intArg(a[2]))
		case "impact_damage":
			result, err = ImpactDamage(f32Arg(a[0]), f32Arg(a[1]), intArg(a[2]))
		case "combat_log":
			result, err = CombatLog(textArg(a[0]), intArg(a[1]))
		default:
			enc.Encode(map[string]any{"id": r.ID, "error": "unknown requirement " + r.Requirement})
			continue
		}
		if err != nil {
			enc.Encode(map[string]any{"id": r.ID, "rejected": true})
		} else {
			enc.Encode(map[string]any{"id": r.ID, "ok": result})
		}
	}
}
