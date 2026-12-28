import heapq

from common import Rejected

WIDTH = 6


def shortest_path(grid, start_x, start_y, goal_x, goal_y):
    """A* with the Manhattan distance as its estimate.

    The spec says nothing about how to search; it only fixes the answer.
    """
    if len(grid) != 6:
        raise Rejected
    if any(len(row) != WIDTH or set(row) - set(".#") for row in grid):
        raise Rejected
    if any(not 0 <= c <= 5 for c in (start_x, start_y, goal_x, goal_y)):
        raise Rejected

    def is_open(x, y):
        return 0 <= x < WIDTH and 0 <= y < len(grid) and grid[y][x] == "."

    if not is_open(start_x, start_y) or not is_open(goal_x, goal_y):
        return -1

    def estimate(x, y):
        return abs(x - goal_x) + abs(y - goal_y)

    best = {(start_x, start_y): 0}
    frontier = [(estimate(start_x, start_y), 0, start_x, start_y)]
    while frontier:
        _, steps, x, y = heapq.heappop(frontier)
        if (x, y) == (goal_x, goal_y):
            return steps
        if steps > best[(x, y)]:
            continue
        for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if is_open(nx, ny) and steps + 1 < best.get((nx, ny), 99):
                best[(nx, ny)] = steps + 1
                heapq.heappush(frontier, (steps + 1 + estimate(nx, ny), steps + 1, nx, ny))
    return -1
