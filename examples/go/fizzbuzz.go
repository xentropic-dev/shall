package main

import "strconv"

func FizzBuzz(n int64) (string, error) {
	if n < 1 || n > 100 {
		return "", ErrRejected
	}
	switch {
	case n%15 == 0:
		return "FizzBuzz", nil
	case n%3 == 0:
		return "Fizz", nil
	case n%5 == 0:
		return "Buzz", nil
	}
	return strconv.FormatInt(n, 10), nil
}
