package main

// Fibonacci is iterative, where the spec is recursive.
func Fibonacci(n int64) (int64, error) {
	if n < 0 || n > 90 {
		return 0, ErrRejected
	}
	a, b := int64(0), int64(1)
	for i := int64(0); i < n; i++ {
		a, b = b, a+b
	}
	return a, nil
}
