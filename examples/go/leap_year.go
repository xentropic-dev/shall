package main

func LeapYear(year int64) (bool, error) {
	if year < 1 || year > 9999 {
		return false, ErrRejected
	}
	return year%4 == 0 && (year%100 != 0 || year%400 == 0), nil
}

func DaysInMonth(year, month int64) (int64, error) {
	leap, err := LeapYear(year)
	if err != nil || month < 1 || month > 12 {
		return 0, ErrRejected
	}
	// A lookup table, where the spec spells the rule out.
	days := [...]int64{31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31}[month-1]
	if month == 2 && leap {
		days = 29
	}
	return days, nil
}
