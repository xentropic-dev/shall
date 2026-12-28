"""Slam, implemented from slam.req.md."""

import math
import struct


class Rejected(Exception):
    pass


def f32(x):
    """Round a Python float (64-bit) to the nearest 32-bit float.

    The spec does each operation in single precision. Python has only
    doubles, so every arithmetic result is rounded back down here. For one
    +, -, * or / on values that are already 32-bit, that gives exactly the
    single-precision answer.
    """
    return struct.unpack("<f", struct.pack("<f", x))[0]


def _check(force, mass):
    if not (0.0 <= force <= 100.0 and 0.5 <= mass <= 50.0):
        raise Rejected


def _check_tiles(tiles):
    if not 0 <= tiles <= 200:
        raise Rejected


def slam_distance(force, mass):
    _check(force, mass)
    return math.floor(f32(force / mass))


def tiles_travelled(force, mass, gap):
    _check_tiles(gap)
    return min(slam_distance(force, mass), gap)


def impact_damage(force, mass, gap):
    _check_tiles(gap)
    if slam_distance(force, mass) <= gap:
        return 0
    unspent = f32(force - f32(f32(gap) * mass))
    return math.floor(f32(unspent / 4.0))


def combat_log(attacker, tiles):
    _check_tiles(tiles)
    if not 1 <= len(attacker) <= 20:
        raise Rejected
    unit = "tile" if tiles == 1 else "tiles"
    return f"{attacker} slams the target back {tiles} {unit}"
