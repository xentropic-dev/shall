# Slam

A slam knocks the target straight back, away from the attacker. How far
it goes depends on the `Force` of the slam and the `Mass` of the target.
If a wall is in the way, the target stops there and takes damage.

```spec
term Force: f32, 0.0..100.0
term Mass:  f32, 0.5..50.0
term Tiles: integer, 0..200
term Name:  text, 1..20 chars
```

All arithmetic on `f32` values is IEEE 754 single precision, one operation
at a time. An implementation that computes in double precision and rounds
at the end will disagree on some inputs.

## Distance

The target is thrown a whole number of tiles, rounded down. A weak slam on
a heavy target moves it nowhere.

```spec
requirement slam_distance(force: Force, mass: Mass) -> Tiles
  = floor(force / mass)
```

The same slam never throws a heavier target further than a lighter one:

```spec
property for all force: Force, light: Mass, heavy: Mass:
  light <= heavy implies slam_distance(force, heavy) <= slam_distance(force, light)
```

## Examples: slam_distance

| force     | mass     | result   |
|----------:|---------:|---------:|
| 10.0      | 3.0      | 3        |
| 2.0       | 5.0      | 0        |
| 100.0     | 0.5      | 200      |
| 48.729107 | 8.121518 | 6        |
| 10.0      | 0.25     | rejected |

The fourth row is the reason for the note about precision: in double
precision that division gives 5.99999977, which rounds down to 5.

## Walls

`gap` is the number of free tiles between the target and the nearest wall
behind it. The target cannot pass through the wall.

```spec
requirement tiles_travelled(force: Force, mass: Mass, gap: Tiles) -> Tiles
  = min(slam_distance(force, mass), gap)
```

```spec
property for all force: Force, mass: Mass, gap: Tiles:
  tiles_travelled(force, mass, gap) <= gap
```

## Impact

A target that would have travelled further than the gap hits the wall.
The force not spent on travelling is what hurts: a quarter of it becomes
damage, rounded down. A target that stops short of the wall, or exactly
at it, takes none.

```spec
requirement impact_damage(force: Force, mass: Mass, gap: Tiles) -> integer
  = if slam_distance(force, mass) <= gap then 0
    else floor((force - f32(gap) * mass) / 4.0)
```

Damage is never negative and never more than a quarter of the largest
possible force:

```spec
property for all force: Force, mass: Mass, gap: Tiles:
  impact_damage(force, mass, gap) >= 0 and impact_damage(force, mass, gap) <= 25
```

## Examples: impact_damage

| force | mass | gap | result |
|------:|-----:|----:|-------:|
| 100.0 | 1.0  | 100 | 0      |
| 100.0 | 1.0  | 20  | 20     |
| 100.0 | 1.0  | 0   | 25     |
| 30.0  | 10.0 | 2   | 2      |

## Combat log

Every slam is announced. The `attacker` is named as given, with no
trimming or change of case, and "tile" is singular for exactly one tile.

```spec
requirement combat_log(attacker: Name, tiles: Tiles) -> text
  = attacker ++ " slams the target back " ++ text(tiles)
    ++ (if tiles == 1 then " tile" else " tiles")
```

A `Name` is 1 to 20 characters, counted as characters and not as bytes.

## Examples: combat_log

| attacker | tiles | result                              |
|:---------|------:|:------------------------------------|
| "Aya"    | 3     | "Aya slams the target back 3 tiles" |
| "Aya"    | 1     | "Aya slams the target back 1 tile"  |
| "Zoë"    | 0     | "Zoë slams the target back 0 tiles" |
| ""       | 3     | rejected                            |

## Open questions

- [x] Does a slam with zero force still move the target? No: the distance is 0.
- [x] Is the wall tile itself counted in `gap`? No: `gap` counts free tiles only.
