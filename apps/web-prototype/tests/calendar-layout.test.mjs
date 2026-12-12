import assert from 'node:assert/strict'
import { test } from 'node:test'
import { dayLayout, fitDay, rowHeightFor, EDGE } from '../src/lib/day-layout.ts'

// The demo includes a 5-minute chat and gaps of 10 and 3 minutes.
const blocks = [
  [540, 600], [600, 605], [615, 660], [660, 672], [675, 750],
  [750, 780], [780, 810], [810, 825], [825, 870], [870, 900],
  [900, 990], [990, 1005], [1005, 1072],
].map(([startMin, endMin]) => ({ startMin, endMin }))

for (const height of [467, 648, 840, 1020]) {
  test('fits all 13 blocks and the current-time marker in ' + height + 'px', () => {
    const rowMin = rowHeightFor(blocks, height)
    const scale = fitDay(blocks, height, rowMin)
    const layout = dayLayout(blocks, scale, rowMin)
    assert.ok(layout.height + 2 * EDGE <= height)
    assert.equal(layout.laid.length, 13)
    for (const { block, top, height } of layout.laid) {
      assert.ok(height - 4 >= 24)
      assert.equal(top, layout.yAt(block.startMin))
      assert.ok(Math.abs(layout.yAt(block.endMin) - top - height) < 1e-6)
    }
    assert.equal(layout.height, layout.yAt(1072))
  })
}
test('ruler and pointer agree inside short events, gaps and long events at all zooms', () => {
  for (const scale of [0.2, 0.75, 1, 1.8, 3, 5]) {
    const layout = dayLayout(blocks, scale)
    for (let minute = layout.start; minute <= layout.end; minute += 0.25) {
      assert.ok(Math.abs(layout.minuteAt(layout.yAt(minute)) - minute) < 1e-6)
    }
  }
})
test('unusually short landscape views can pan without shrinking the tap targets', () => {
  const minimum = rowHeightFor(blocks, 260)
  const layout = dayLayout(blocks, fitDay(blocks, 260, minimum), minimum)
  assert.ok(layout.height > 260)
  assert.ok(layout.laid.every(row => row.height - 4 >= 24))
})
test('empty days have an inert ruler', () => {
  const layout = dayLayout([], fitDay([], 750))
  assert.equal(layout.height, 0)
  assert.equal(layout.minuteAt(200), 0)
  assert.equal(layout.yAt(555), 0)
})
test('a single block lays out at its own time', () => {
  const layout = dayLayout([{ startMin: 600, endMin: 660 }], 1)
  assert.deepEqual(layout.laid.map(({ top, height }) => [top, height]), [[0, 60]])
  assert.equal(layout.yAt(600), 0)
  assert.equal(layout.yAt(660), 60)
})
test('pixel-to-minute inversion agrees inside the canvas', () => {
  for (const scale of [0.2, 1, 3]) {
    const layout = dayLayout(blocks, scale)
    for (let pixel = 0; pixel <= layout.height; pixel += 7.3) {
      assert.ok(Math.abs(layout.yAt(layout.minuteAt(pixel)) - pixel) < 1e-6)
    }
  }
})
// Unsupported input (see the precondition in day-layout.ts) must degrade
// sequentially: monotonic tops, never a negative height for the renderer.
test('overlapping, zero-length and reversed blocks keep heights non-negative', () => {
  const weird = [
    { startMin: 540, endMin: 600 }, { startMin: 570, endMin: 630 },
    { startMin: 640, endMin: 640 }, { startMin: 700, endMin: 660 },
  ]
  const layout = dayLayout(weird, 1)
  const tops = layout.laid.map(row => row.top)
  assert.deepEqual(tops, [...tops].sort((a, b) => a - b))
  assert.ok(layout.laid.every(row => row.height >= 0))
  assert.equal(layout.laid[2].height, 0)
  assert.equal(layout.laid[3].height, 0)
})
