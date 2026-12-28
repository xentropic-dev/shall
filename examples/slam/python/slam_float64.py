"""Slam with ordinary Python floats.

This is the version most people would write first. It reads correctly and
passes every hand-picked example except one, but Python floats are 64-bit,
so it disagrees with the spec on inputs where rounding decides the answer.
It is here to show `shall match` catching that.
"""

import math

from slam import Rejected, _check, _check_tiles, combat_log  # noqa: F401


def slam_distance(force, mass):
    _check(force, mass)
    return math.floor(force / mass)


def tiles_travelled(force, mass, gap):
    _check_tiles(gap)
    return min(slam_distance(force, mass), gap)


def impact_damage(force, mass, gap):
    _check_tiles(gap)
    if slam_distance(force, mass) <= gap:
        return 0
    return math.floor((force - gap * mass) / 4.0)
