import { useState } from 'react'
import { CategoryDot, Inspector } from '@/components/shared'
import { Separator } from '@/components/ui/separator'
import {
  CATEGORIES,
  DAY_START,
  NOW_LABEL,
  NOW_MIN,
  fmtDur,
  statsFor,
  type Block,
  type VariantProps,
} from '@/lib/data'
import { cn } from '@/lib/utils'

const END_MIN = 18 * 60
const HOURS = Array.from({ length: 10 }, (_, i) => 9 + i) // 09..18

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

export default function VariantStrip({ blocks, selectedId, onSelect, query }: VariantProps) {
  const [hoverId, setHoverId] = useState<string | null>(null)

  const q = query.trim().toLowerCase()
  const selected = blocks.find((b) => b.id === selectedId) ?? null
  const hovered = blocks.find((b) => b.id === hoverId) ?? null
  const readout = hovered ?? selected

  const matched = q ? blocks.filter((b) => matchesQuery(b, q)) : blocks
  const stats = statsFor(matched)
  const totalMinutes = matched.reduce((s, b) => s + b.minutes, 0)

  const pct = (min: number) => ((min - DAY_START) / (END_MIN - DAY_START)) * 100

  return (
    <div className="flex flex-col gap-5">
      <section aria-label="День одной полосой">
        <div className="mb-2 flex h-6 items-baseline justify-between gap-4">
          <p className="min-w-0 truncate text-sm" aria-live="polite">
            {readout ? (
              <>
                <span className="font-medium">{readout.title}</span>{' '}
                <span className="text-muted-foreground tabular-nums">
                  {readout.start}–{readout.end} · {fmtDur(readout.minutes)} · {readout.app}
                </span>
              </>
            ) : null}
          </p>
          <p className="text-muted-foreground flex shrink-0 items-center gap-1.5 text-xs tabular-nums">
            <span aria-hidden className="bg-foreground inline-block size-1.5 rounded-full" />
            сейчас · {NOW_LABEL}
          </p>
        </div>

        <div className="relative h-14 sm:h-16" onMouseLeave={() => setHoverId(null)}>
          <div aria-hidden className="bg-muted/40 absolute inset-0 rounded-lg border" />
          {HOURS.slice(1, -1).map((h) => (
            <span
              key={h}
              aria-hidden
              className="bg-border/70 absolute inset-y-0 w-px"
              style={{ left: `${pct(h * 60)}%` }}
            />
          ))}

          {blocks.map((block) => {
            const isSelected = block.id === selectedId
            const dimmed = Boolean(q) && !matchesQuery(block, q)
            const left = pct(block.startMin)
            const width = pct(block.endMin) - left
            return (
              <button
                key={block.id}
                type="button"
                aria-pressed={isSelected}
                aria-label={`${block.title}, ${block.start}–${block.end}`}
                title={`${block.title} · ${block.start}–${block.end} · ${fmtDur(block.minutes)}`}
                onClick={() => onSelect(block.id)}
                onMouseEnter={() => setHoverId(block.id)}
                onFocus={() => setHoverId(block.id)}
                onBlur={() => setHoverId(null)}
                className={cn(
                  'absolute top-1 bottom-1 flex min-w-[3px] cursor-pointer items-center overflow-hidden rounded-[4px] transition-opacity focus-visible:ring-2 focus-visible:ring-foreground focus-visible:outline-none',
                  isSelected
                    ? 'ring-foreground ring-offset-background z-10 opacity-100 ring-2 ring-offset-2'
                    : dimmed
                      ? 'opacity-15 hover:opacity-40'
                      : 'opacity-60 hover:opacity-90',
                )}
                style={{
                  left: `calc(${left}% + 1px)`,
                  width: `calc(${width}% - 2px)`,
                  backgroundColor: CATEGORIES[block.category].color,
                }}
              >
                {block.minutes >= 75 && (
                  <span className="hidden truncate px-2 text-left text-[11px] font-medium text-white/95 sm:block">
                    {block.title}
                  </span>
                )}
              </button>
            )
          })}

          <span
            aria-hidden
            className="bg-foreground pointer-events-none absolute -top-1 -bottom-1 z-20 w-px"
            style={{ left: `${pct(NOW_MIN)}%` }}
          />
          <span
            aria-hidden
            className="bg-foreground pointer-events-none absolute top-1/2 z-20 size-2 -translate-x-1/2 -translate-y-1/2 rounded-full"
            style={{ left: `${pct(NOW_MIN)}%` }}
          />
        </div>

        <div className="relative mt-2 h-5" aria-hidden>
          {HOURS.map((h) => (
            <span
              key={h}
              className="text-muted-foreground absolute text-[11px] tabular-nums"
              style={{
                left: `${pct(h * 60)}%`,
                transform: h === 9 ? 'translateX(0)' : h === 18 ? 'translateX(-100%)' : 'translateX(-50%)',
              }}
            >
              {String(h).padStart(2, '0')}
            </span>
          ))}
        </div>
      </section>

      <section className="grid items-start gap-6 lg:grid-cols-[320px_minmax(0,1fr)]" aria-label="Категории и детали блока">
        <div className="rounded-xl border bg-card p-4">
          <div className="flex items-baseline justify-between gap-3">
            <h3 className="text-sm font-medium">Категории дня</h3>
            {q && (
              <span className="text-muted-foreground text-xs tabular-nums">
                {matched.length} из {blocks.length} блоков
              </span>
            )}
          </div>

          {stats.byCategory.length === 0 ? (
            <p className="text-muted-foreground mt-3 text-sm">По запросу ничего не найдено.</p>
          ) : (
            <ul className="mt-3 grid gap-2.5">
              {stats.byCategory.map((cat) => {
                const share = totalMinutes ? Math.round((cat.minutes / totalMinutes) * 100) : 0
                return (
                  <li key={cat.id}>
                    <div className="flex items-center gap-2 text-[13px]">
                      <CategoryDot id={cat.id} />
                      <span>{cat.name}</span>
                      <span className="ml-auto tabular-nums">{fmtDur(cat.minutes)}</span>
                      <span className="text-muted-foreground w-9 text-right tabular-nums">{share}%</span>
                    </div>
                    <div className="bg-muted mt-1 h-1.5 overflow-hidden rounded-full">
                      <div className="h-full rounded-full opacity-70" style={{ width: `${share}%`, backgroundColor: cat.color }} />
                    </div>
                  </li>
                )
              })}
            </ul>
          )}

          <Separator className="my-4" />

          <dl className="grid grid-cols-2 gap-3 text-[13px]">
            <div>
              <dt className="text-muted-foreground">Активно</dt>
              <dd className="mt-0.5 font-medium tabular-nums">{fmtDur(stats.active)}</dd>
            </div>
            <div>
              <dt className="text-muted-foreground">Отвлечений</dt>
              <dd className="mt-0.5 font-medium tabular-nums">{fmtDur(stats.distraction)}</dd>
            </div>
            <div>
              <dt className="text-muted-foreground">Переключений</dt>
              <dd className="mt-0.5 font-medium tabular-nums">{Math.max(0, stats.switches)}</dd>
            </div>
            <div>
              <dt className="text-muted-foreground">Блоков</dt>
              <dd className="mt-0.5 font-medium tabular-nums">{matched.length}</dd>
            </div>
          </dl>
        </div>

        <div className="min-w-0 rounded-xl border bg-card p-4 sm:p-5">
          <Inspector block={selected} />
        </div>
      </section>
    </div>
  )
}
