import { Fragment } from 'react'
import { CategoryDot, Inspector } from '@/components/shared'
import {
  CATEGORIES,
  fmtDur,
  fmtMin,
  statsFor,
  type Block,
  type VariantProps,
} from '@/lib/data'
import { cn } from '@/lib/utils'

const HOURS = Array.from({ length: 9 }, (_, i) => 9 + i) // 09..17 — старты часов дня до 18:00
const QUARTERS = [0, 15, 30, 45]

function matchesQuery(block: Block, q: string): boolean {
  if (!q) return true
  const haystack = [
    block.title,
    block.summary,
    block.app,
    CATEGORIES[block.category].name,
    block.category,
    block.start,
    block.end,
    ...block.facts,
  ]
    .join(' ')
    .toLowerCase()
  return haystack.includes(q)
}

export default function VariantGrid({ blocks, selectedId, onSelect, query }: VariantProps) {
  const q = query.trim().toLowerCase()
  const selected = blocks.find((b) => b.id === selectedId) ?? null
  const matched = q ? blocks.filter((b) => matchesQuery(b, q)) : blocks
  const stats = statsFor(matched)

  const blockAt = (min: number) => blocks.find((b) => min >= b.startMin && min < b.endMin) ?? null

  return (
    <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
      <section aria-label="Сетка дня по 15 минут">
        <div
          className="grid gap-1"
          style={{ gridTemplateColumns: '2.5rem repeat(9, minmax(0, 1fr))' }}
        >
          <div aria-hidden />
          {HOURS.map((h) => (
            <div
              key={h}
              className="text-muted-foreground pb-1 text-center text-xs tabular-nums"
            >
              {String(h).padStart(2, '0')}:00
            </div>
          ))}

          {QUARTERS.map((qm) => (
            <Fragment key={qm}>
              <div className="text-muted-foreground flex items-center justify-end pr-2 text-xs tabular-nums">
                :{String(qm).padStart(2, '0')}
              </div>
              {HOURS.map((h) => {
                const min = h * 60 + qm
                const block = blockAt(min)
                if (!block) {
                  return (
                    <div
                      key={h}
                      aria-hidden
                      className="bg-muted/20 h-10 rounded-[4px] border border-border/70 sm:h-12"
                    />
                  )
                }
                const isSelected = block.id === selectedId
                const dimmed = Boolean(q) && !matchesQuery(block, q)
                return (
                  <button
                    key={h}
                    type="button"
                    aria-pressed={isSelected}
                    aria-label={`${fmtMin(min)} — ${block.title}, ${block.start}–${block.end}`}
                    title={`${block.title} · ${block.start}–${block.end}`}
                    onClick={() => onSelect(block.id)}
                    className={cn(
                      'h-10 cursor-pointer rounded-[4px] transition-opacity focus-visible:ring-2 focus-visible:ring-foreground focus-visible:outline-none sm:h-12',
                      isSelected
                        ? 'ring-foreground opacity-100 ring-2 ring-inset'
                        : dimmed
                          ? 'opacity-15 hover:opacity-50'
                          : 'opacity-70 hover:opacity-100',
                    )}
                    style={{ backgroundColor: CATEGORIES[block.category].color }}
                  />
                )
              })}
            </Fragment>
          ))}
        </div>

        <div className="text-muted-foreground mt-4 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-xs">
          {stats.byCategory.map((cat) => (
            <span key={cat.id} className="inline-flex items-center gap-1.5">
              <CategoryDot id={cat.id} />
              {cat.name} <span className="tabular-nums">{fmtDur(cat.minutes)}</span>
            </span>
          ))}
          {q && (
            <span className="tabular-nums">
              по запросу: {matched.length} из {blocks.length} блоков
            </span>
          )}
        </div>
      </section>

      <div className="min-w-0 rounded-xl border bg-card p-4 sm:p-5 lg:sticky lg:top-4">
        <Inspector block={selected} />
      </div>
    </div>
  )
}
