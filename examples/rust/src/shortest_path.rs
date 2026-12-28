use crate::Rejected;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const WIDTH: usize = 6;

/// A* with the Manhattan distance as its estimate. The spec says nothing
/// about how to search; it only fixes the answer.
pub fn shortest_path(grid: &[&str], start_x: i64, start_y: i64, goal_x: i64, goal_y: i64) -> Result<i64, Rejected> {
    if grid.len() != 6 {
        return Err(Rejected);
    }
    let mut open_cells: Vec<Vec<bool>> = Vec::new();
    for row in grid {
        // Count characters, not bytes: a row holding "é" is the wrong alphabet, not the wrong length.
        let cells: Vec<char> = row.chars().collect();
        if cells.len() != WIDTH || cells.iter().any(|c| *c != '.' && *c != '#') {
            return Err(Rejected);
        }
        open_cells.push(cells.iter().map(|c| *c == '.').collect());
    }
    if [start_x, start_y, goal_x, goal_y].iter().any(|c| !(0..=5).contains(c)) {
        return Err(Rejected);
    }

    let height = open_cells.len() as i64;
    let open = |x: i64, y: i64| (0..WIDTH as i64).contains(&x) && (0..height).contains(&y) && open_cells[y as usize][x as usize];
    if !open(start_x, start_y) || !open(goal_x, goal_y) {
        return Ok(-1);
    }

    let estimate = |x: i64, y: i64| (x - goal_x).abs() + (y - goal_y).abs();
    let index = |x: i64, y: i64| y as usize * WIDTH + x as usize;
    let mut best = vec![i64::MAX; WIDTH * height as usize];
    best[index(start_x, start_y)] = 0;
    let mut frontier = BinaryHeap::new();
    frontier.push(Reverse((estimate(start_x, start_y), 0, start_x, start_y)));

    while let Some(Reverse((_, steps, x, y))) = frontier.pop() {
        if (x, y) == (goal_x, goal_y) {
            return Ok(steps);
        }
        if steps > best[index(x, y)] {
            continue;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if open(nx, ny) && steps + 1 < best[index(nx, ny)] {
                best[index(nx, ny)] = steps + 1;
                frontier.push(Reverse((steps + 1 + estimate(nx, ny), steps + 1, nx, ny)));
            }
        }
    }
    Ok(-1)
}
