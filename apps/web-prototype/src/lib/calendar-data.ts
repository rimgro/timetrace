import { BLOCKS, CATEGORIES, type Block, type CategoryId } from './data'
import { TODAY } from './dates'

// Three demo days, as in the original calendar. No demo event belongs to a blank date.
export function dayBlocks(offset: number): Block[] {
  if (offset === 0) return BLOCKS
  if (offset === -1) return BLOCKS.filter((b) => b.id !== 'c20').slice(0, -1)
  if (offset === -2) return BLOCKS.slice(0, 6)
  return []
}

export const hasData = (offset: number) => dayBlocks(offset).length > 0
export const locks = [{ from: 605, to: 615 }, { from: 780, to: 810 }]
export const dayEvents = [
  { min: 540, kind: 'unlock', label: 'Разблокировка экрана' },
  ...locks.flatMap(({ from, to }) => [
    { min: from, kind: 'lock', label: 'Экран заблокирован' },
    { min: to, kind: 'unlock', label: 'Разблокировка экрана' },
  ]),
  { min: 825, kind: 'meeting', label: 'Начало созвона' },
]

export function durationStats(blocks: Block[], today: boolean) {
  const intervals = today ? locks : []
  const locked = intervals.reduce((n, l) => n + l.to - l.from, 0)
  const totals = new Map<CategoryId, number>()
  // A locked lunch can have a journal entry, but it isn't active screen time.
  for (const b of blocks) {
    const overlap = intervals.reduce((n, l) => n + Math.max(0, Math.min(b.endMin, l.to) - Math.max(b.startMin, l.from)), 0)
    totals.set(b.category, (totals.get(b.category) ?? 0) + b.minutes - overlap)
  }
  const categories = Object.values(CATEGORIES)
    .map(cat => ({ ...cat, minutes: totals.get(cat.id) ?? 0 }))
    .filter(cat => cat.id !== 'idle' && cat.minutes > 0)
  const active = categories.reduce((n, c) => n + c.minutes, 0)
  const idle = totals.get('idle') ?? 0
  const gap = blocks.length ? Math.max(0, blocks.at(-1)!.endMin - blocks[0].startMin - active - idle - locked) : 0
  return { categories, active, idle, locked, gap }
}

// The demo's c10/c22 cover whole blocks, followed by their quarter-hour details.
// Trim the enclosing interval for display only. Don't alter the source fixture.
export function slots(block: Block) {
  return block.cards.map((card, i, cards) => {
    const next = cards[i + 1]
    return next && next.start < card.end ? { ...card, end: next.start } : card
  })
}

export type Edit = Partial<Pick<Block, 'title' | 'category' | 'locked'>>
export type Edits = Record<string, Edit>
export const editKey = 'timetrace:demo:calendar:' + TODAY.getTime()
export function readEdits(): Edits {
  try {
    const saved = JSON.parse(localStorage.getItem(editKey) ?? '{}')
    if (!saved || typeof saved !== 'object') return {}
    const result: Edits = {}
    for (const [key, item] of Object.entries(saved)) {
      if (!item || typeof item !== 'object') continue
      const value = item as Edit, edit: Edit = {}
      if (typeof value.title === 'string' && value.title.trim()) edit.title = value.title.trim()
      if (typeof value.locked === 'boolean') edit.locked = value.locked
      if (value.category && Object.hasOwn(CATEGORIES, value.category)) edit.category = value.category
      if (Object.keys(edit).length) result[key] = edit
    }
    return result
  } catch {
    return {}
  }
}
