// Adapter: reads one case per line on stdin, answers on stdout.
// It serves every example, so the same binary matches any of the specs.
package main

import (
	"bufio"
	"encoding/json"
	"errors"
	"os"
)

// ErrRejected marks an input that breaks one of the spec's terms.
var ErrRejected = errors.New("rejected")

type request struct {
	ID          int64             `json:"id"`
	Requirement string            `json:"requirement"`
	Args        []json.RawMessage `json:"args"`
}

func decode[T any](raw json.RawMessage) T {
	var value T
	if err := json.Unmarshal(raw, &value); err != nil {
		panic(err)
	}
	return value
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
		integer := func(i int) int64 { return decode[int64](a[i]) }

		var result any
		var err error
		switch r.Requirement {
		case "fizzbuzz":
			result, err = FizzBuzz(integer(0))
		case "leap_year":
			result, err = LeapYear(integer(0))
		case "days_in_month":
			result, err = DaysInMonth(integer(0), integer(1))
		case "fibonacci":
			result, err = Fibonacci(integer(0))
		case "roman":
			result, err = Roman(integer(0))
		case "shortest_path":
			result, err = ShortestPath(decode[[]string](a[0]), integer(1), integer(2), integer(3), integer(4))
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
