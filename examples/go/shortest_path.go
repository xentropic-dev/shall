package main

import "container/heap"

const width = 6

type node struct {
	priority, steps, x, y int64
}

type frontier []node

func (f frontier) Len() int           { return len(f) }
func (f frontier) Less(i, j int) bool { return f[i].priority < f[j].priority }
func (f frontier) Swap(i, j int)      { f[i], f[j] = f[j], f[i] }
func (f *frontier) Push(x any)        { *f = append(*f, x.(node)) }
func (f *frontier) Pop() any {
	old := *f
	last := old[len(old)-1]
	*f = old[:len(old)-1]
	return last
}

func abs(n int64) int64 {
	if n < 0 {
		return -n
	}
	return n
}

// ShortestPath is A* with the Manhattan distance as its estimate. The spec
// says nothing about how to search; it only fixes the answer.
func ShortestPath(grid []string, startX, startY, goalX, goalY int64) (int64, error) {
	if len(grid) != 6 {
		return 0, ErrRejected
	}
	cells := make([][]rune, len(grid))
	for i, row := range grid {
		// Runes, not bytes: a row holding "é" has the wrong alphabet, not the wrong length.
		cells[i] = []rune(row)
		if len(cells[i]) != width {
			return 0, ErrRejected
		}
		for _, c := range cells[i] {
			if c != '.' && c != '#' {
				return 0, ErrRejected
			}
		}
	}
	for _, c := range []int64{startX, startY, goalX, goalY} {
		if c < 0 || c > 5 {
			return 0, ErrRejected
		}
	}

	height := int64(len(grid))
	open := func(x, y int64) bool {
		return x >= 0 && x < width && y >= 0 && y < height && cells[y][x] == '.'
	}
	if !open(startX, startY) || !open(goalX, goalY) {
		return -1, nil
	}

	estimate := func(x, y int64) int64 { return abs(x-goalX) + abs(y-goalY) }
	best := map[[2]int64]int64{{startX, startY}: 0}
	queue := &frontier{{estimate(startX, startY), 0, startX, startY}}
	for queue.Len() > 0 {
		current := heap.Pop(queue).(node)
		if current.x == goalX && current.y == goalY {
			return current.steps, nil
		}
		if current.steps > best[[2]int64{current.x, current.y}] {
			continue
		}
		for _, d := range [][2]int64{{1, 0}, {-1, 0}, {0, 1}, {0, -1}} {
			nx, ny := current.x+d[0], current.y+d[1]
			known, seen := best[[2]int64{nx, ny}]
			if open(nx, ny) && (!seen || current.steps+1 < known) {
				best[[2]int64{nx, ny}] = current.steps + 1
				heap.Push(queue, node{current.steps + 1 + estimate(nx, ny), current.steps + 1, nx, ny})
			}
		}
	}
	return -1, nil
}
