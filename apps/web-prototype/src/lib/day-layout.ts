import type { Block } from './data'

export const clamp = (n: number, min: number, max: number) => Math.min(max, Math.max(min, n))
export const MAX_SCALE = 5
export const EDGE = 20

const gapMin = (minutes: number) => minutes >= 8 ? 20 : minutes > 0 ? 2 : 0

/** Use 33px rows by default, keeping at least a 24px hit area plus 4px
 * spacing on a short screen. Below that limit the canvas can still pan. */
export function rowHeightFor(blocks: Block[], height: number) {
  const gaps = blocks.reduce((sum, b, i) => sum + (i ? gapMin(b.startMin - blocks[i - 1].endMin) : 0), 0)
  return clamp(Math.floor((height - 2 * EDGE - gaps) / Math.max(1, blocks.length)), 28, 33)
}

// Small blocks need a hit target even at "whole day". The ruler, zoom anchor,
// lock bands and "now" marker all use the same piecewise-linear mapping.
//
// Precondition: blocks are sorted by startMin, non-overlapping, and every
// endMin > startMin (as produced by mergeBlocks in data.ts). Overlapping,
// zero-length or unsorted input still lays out sequentially with monotonic
// tops and non-negative heights, but top/height then no longer match
// yAt(startMin)/yAt(endMin) — callers must not rely on that.
export function dayLayout(blocks: Block[], scale: number, rowMin = 33) {
  const start = blocks[0]?.startMin ?? 0
  const end = blocks.at(-1)?.endMin ?? start
  let cursor = start
  let y = 0
  const points = [{ min: start, y }]
  const advance = (min: number, minimum: number) => {
    if (min <= cursor) return
    y += Math.max(minimum, (min - cursor) * scale)
    points.push({ min, y })
    cursor = min
  }
  const laid = blocks.map((block) => {
    const gapTop = y
    advance(block.startMin, gapMin(block.startMin - cursor))
    const top = y
    advance(block.endMin, rowMin)
    return { block, top, height: y - top, gapTop }
  })
  function interpolate(value: number, from: 'min' | 'y', to: 'min' | 'y') {
    if (value <= points[0][from]) return points[0][to]
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1], b = points[i]
      if (value <= b[from]) return a[to] + (b[to] - a[to]) * (value - a[from]) / (b[from] - a[from])
    }
    return points.at(-1)![to]
  }
  return {
    laid, start, end, height: y,
    yAt: (minute: number) => interpolate(minute, 'min', 'y'),
    minuteAt: (pixel: number) => interpolate(pixel, 'y', 'min'),
  }
}

export function fitDay(blocks: Block[], height: number, rowMin = 33) {
  if (!blocks.length) return 1
  let lo = 0.2, hi = MAX_SCALE
  // A naive available/minutes scale loses the final event to short-block padding.
  for (let i = 0; i < 20; i++) {
    const mid = (lo + hi) / 2
    if (dayLayout(blocks, mid, rowMin).height + 2 * EDGE <= height) lo = mid
    else hi = mid
  }
  return lo
}
