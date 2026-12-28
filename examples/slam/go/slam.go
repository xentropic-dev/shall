// Slam, implemented from slam.req.md.
package main

import (
	"errors"
	"fmt"
	"math"
	"unicode/utf8"
)

var ErrRejected = errors.New("rejected")

func check(force, mass float32) error {
	if force < 0 || force > 100 || mass < 0.5 || mass > 50 {
		return ErrRejected
	}
	return nil
}

func checkTiles(tiles int64) error {
	if tiles < 0 || tiles > 200 {
		return ErrRejected
	}
	return nil
}

func floor(x float32) int64 {
	return int64(math.Floor(float64(x)))
}

func SlamDistance(force, mass float32) (int64, error) {
	if err := check(force, mass); err != nil {
		return 0, err
	}
	return floor(force / mass), nil
}

func TilesTravelled(force, mass float32, gap int64) (int64, error) {
	if err := checkTiles(gap); err != nil {
		return 0, err
	}
	distance, err := SlamDistance(force, mass)
	if err != nil {
		return 0, err
	}
	return min(distance, gap), nil
}

func ImpactDamage(force, mass float32, gap int64) (int64, error) {
	if err := checkTiles(gap); err != nil {
		return 0, err
	}
	distance, err := SlamDistance(force, mass)
	if err != nil {
		return 0, err
	}
	if distance <= gap {
		return 0, nil
	}
	// The explicit float32 conversion matters. Without it Go is allowed to
	// fuse the multiply and subtract into one operation on some processors,
	// which rounds once where the spec rounds twice.
	spent := float32(float32(gap) * mass)
	return floor((force - spent) / 4.0), nil
}

func CombatLog(attacker string, tiles int64) (string, error) {
	if err := checkTiles(tiles); err != nil {
		return "", err
	}
	// RuneCountInString, not len: a Name is measured in characters, and len counts bytes.
	if n := utf8.RuneCountInString(attacker); n < 1 || n > 20 {
		return "", ErrRejected
	}
	unit := "tiles"
	if tiles == 1 {
		unit = "tile"
	}
	return fmt.Sprintf("%s slams the target back %d %s", attacker, tiles, unit), nil
}
