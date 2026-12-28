package main

import "strings"

var numerals = []struct {
	value   int64
	numeral string
}{
	{1000, "M"}, {900, "CM"}, {500, "D"}, {400, "CD"},
	{100, "C"}, {90, "XC"}, {50, "L"}, {40, "XL"},
	{10, "X"}, {9, "IX"}, {5, "V"}, {4, "IV"}, {1, "I"},
}

// Roman uses a table and a loop, where the spec is a chain of cases.
func Roman(n int64) (string, error) {
	if n < 1 || n > 3999 {
		return "", ErrRejected
	}
	var out strings.Builder
	for _, entry := range numerals {
		for n >= entry.value {
			out.WriteString(entry.numeral)
			n -= entry.value
		}
	}
	return out.String(), nil
}
