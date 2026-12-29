# Shortest path on a grid

Find the fewest steps between two cells of a small grid, moving up, down,
left or right and never through a wall.

A grid is six rows of six cells. A `.` is open floor and a `#` is a wall.
This one has a wall across most of its second row:

    ......
    .####.
    ......
    ......
    ......
    ......

Cells are named by column `x` and row `y`, both counting from zero, with
row zero at the top.

```spec
term Row:   text, 6..6 chars of ".#"
term Grid:  list of Row, 6..6 items
term Coord: integer, 0..5
```

## What counts as a path

A cell can be stood on when it is inside the grid and is open floor.

```spec
define open(grid: Grid, x: integer, y: integer) -> bool
  = x >= 0 and x < 6 and y >= 0 and y < 6
    and char_at(at(grid, y), x) == "."
```

`fewest` is the fewest steps from a cell to the goal when at most `budget`
steps are allowed, or 99 when the goal cannot be reached in that many.
From a cell that is not the goal, the best you can do is one step plus the
best from any neighbour, with one less step to spend.

```spec
term Budget: integer, 0..36

define fewest(grid: Grid, x: integer, y: integer, goal_x: Coord, goal_y: Coord, budget: Budget) -> integer
  = if not open(grid, x, y) then 99
    else if x == goal_x and y == goal_y then 0
    else if budget == 0 then 99
    else min(99, 1 + min(
      min(fewest(grid, x + 1, y, goal_x, goal_y, budget - 1),
          fewest(grid, x - 1, y, goal_x, goal_y, budget - 1)),
      min(fewest(grid, x, y + 1, goal_x, goal_y, budget - 1),
          fewest(grid, x, y - 1, goal_x, goal_y, budget - 1))))
```

## The requirement

The answer is the number of steps on a shortest path, or -1 when there is
no path, which includes the case where the start or the goal is a wall. A
grid has 36 cells, so no shortest path needs more than 36 steps.

```spec
requirement shortest_path(grid: Grid, start_x: Coord, start_y: Coord, goal_x: Coord, goal_y: Coord) -> integer
  = let steps = fewest(grid, start_x, start_y, goal_x, goal_y, 36) in
    if steps >= 99 then -1 else steps
```

This definition tries every route, which is far too slow to ship but easy
to believe. The implementations in this repository use A* instead. The
spec does not say how to search; it only fixes the answer, and
`shall match` checks that A* gives the same one.

A path is never shorter than the straight-line distance in steps, and
going there is as far as coming back:

```spec
define distance(a: integer, b: integer) -> integer
  = abs(a - b)

property for all grid: Grid, ax: Coord, ay: Coord, bx: Coord, by: Coord:
  shortest_path(grid, ax, ay, bx, by) == -1
    or shortest_path(grid, ax, ay, bx, by) >= distance(ax, bx) + distance(ay, by)

property for all grid: Grid, ax: Coord, ay: Coord, bx: Coord, by: Coord:
  shortest_path(grid, ax, ay, bx, by) == shortest_path(grid, bx, by, ax, ay)
```

## Examples

Straight along the top row, and standing still:

```spec
example shortest_path(
  ["......",
   "......",
   "......",
   "......",
   "......",
   "......"], 0, 0, 5, 0) = 5

example shortest_path(
  ["......",
   "......",
   "......",
   "......",
   "......",
   "......"], 2, 3, 2, 3) = 0
```

Around the end of a wall. From just above it to just below it is four
steps, not two:

```spec
example shortest_path(
  ["......",
   ".####.",
   "......",
   "......",
   "......",
   "......"], 1, 0, 1, 2) = 4
```

Through a winding corridor, the long way round:

```spec
example shortest_path(
  [".#....",
   ".#.##.",
   ".#.#..",
   ".#.#.#",
   ".#.#..",
   "...#.."], 0, 0, 5, 5) = 22
```

Walled off completely, and starting inside a wall:

```spec
example shortest_path(
  ["..#...",
   "..#...",
   "..#...",
   "..#...",
   "..#...",
   "..#..."], 0, 0, 5, 0) = -1

example shortest_path(
  ["#.....",
   "......",
   "......",
   "......",
   "......",
   "......"], 0, 0, 5, 0) = -1
```

A grid with a short row, a grid with a cell that is neither floor nor
wall, and a goal outside the grid are all refused:

```spec
example shortest_path(
  [".....",
   "......",
   "......",
   "......",
   "......",
   "......"], 0, 0, 4, 0) is rejected

example shortest_path(
  ["..x...",
   "......",
   "......",
   "......",
   "......",
   "......"], 0, 0, 5, 0) is rejected

example shortest_path(
  ["......",
   "......",
   "......",
   "......",
   "......",
   "......"], 0, 0, 6, 0) is rejected
```
