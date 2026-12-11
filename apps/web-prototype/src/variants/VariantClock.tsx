import { useMemo } from 'react'
import { CategoryBadge, CategoryDot } from '@/components/shared'
import { CATEGORIES, DAY_END, DAY_START, fmtDur, fmtMin, NOW_MIN, statsFor, type Block, type VariantProps } from '@/lib/data'
import { cn } from '@/lib/utils'

const CLOCK_END = 18 * 60
const TOTAL = CLOCK_END - DAY_START
const CX = 220
const CY = 220
const R = 150

function filterBlocks(blocks: Block[], query: string): Block[] {
  const q = query.trim().toLowerCase()
  if (!q) return blocks
  return blocks.filter((b) =>
    [b.title, b.summary, b.app, CATEGORIES[b.category].name, b.start, b.end, ...b.facts]
      .join(' ')
      .toLowerCase()
      .includes(q),
  )
}

function minToAngle(min: number): number {
  return ((min - DAY_START) / TOTAL) * 360
}

function polar(radius: number, angleDeg: number) {
  const rad = (angleDeg * Math.PI) / 180
  return { x: CX + radius * Math.sin(rad), y: CY - radius * Math.cos(rad) }
}

function arcPath(startMin: number, endMin: number): string {
  const a1 = minToAngle(startMin)
  const a2 = minToAngle(Math.min(endMin, CLOCK_END))
  if (a2 <= a1) return ''
  const p1 = polar(R, a1)
  const p2 = polar(R, a2)
  const largeArc = a2 - a1 > 180 ? 1 : 0
  return `M ${p1.x.toFixed(2)} ${p1.y.toFixed(2)} A ${R} ${R} 0 ${largeArc} 1 ${p2.x.toFixed(2)} ${p2.y.toFixed(2)}`
}

export default function VariantClock({ blocks, selectedId, onSelect, query }: VariantProps) {
  const filtered = useMemo(() => filterBlocks(blocks, query), [blocks, query])
  const stats = useMemo(() => statsFor(filtered), [filtered])
  const selected = filtered.find((b) => b.id === selectedId) ?? null

  const innerHours = [10, 11, 12, 13, 14, 15, 16, 17]
  const nowAngle = minToAngle(NOW_MIN)
  const nowOuter = polar(182, nowAngle)
  const nowInner = polar(170, nowAngle)

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-6 p-4 lg:flex-row lg:items-start">
      {/* Ring */}
      <div className="w-full shrink-0 lg:sticky lg:top-4 lg:w-[440px]">
        <div className="relative mx-auto aspect-square w-full max-w-[440px]">
          <svg
            viewBox="0 0 440 440"
            className="block h-full w-full overflow-visible"
            role="img"
            aria-label={`Кольцо дня: ${fmtMin(DAY_START)}–${fmtMin(DAY_END)}`}
          >
            {/* Track */}
            <circle cx={CX} cy={CY} r={R} fill="none" strokeWidth={26} style={{ stroke: 'var(--border)' }} />

            {/* Hour ticks 10–17 */}
            {innerHours.map((h) => {
              const a = minToAngle(h * 60)
              const p1 = polar(174, a)
              const p2 = polar(186, a)
              const lp = polar(202, a)
              return (
                <g key={h}>
                  <line
                    x1={p1.x}
                    y1={p1.y}
                    x2={p2.x}
                    y2={p2.y}
                    strokeWidth={1.5}
                    style={{ stroke: 'var(--muted-foreground)' }}
                  />
                  <text
                    x={lp.x}
                    y={lp.y}
                    textAnchor="middle"
                    dominantBaseline="middle"
                    fontSize={11}
                    style={{ fill: 'var(--muted-foreground)' }}
                  >
                    {String(h).padStart(2, '0')}
                  </text>
                </g>
              )
            })}

            {/* Top tick shared by 09 and 18 */}
            <line x1={CX} y1={CY - 186} x2={CX} y2={CY - 174} strokeWidth={1.5} style={{ stroke: 'var(--muted-foreground)' }} />
            <text
              x={CX - 9}
              y={CY - 200}
              textAnchor="end"
              dominantBaseline="middle"
              fontSize={11}
              style={{ fill: 'var(--muted-foreground)' }}
            >
              09
            </text>
            <text
              x={CX + 9}
              y={CY - 200}
              textAnchor="start"
              dominantBaseline="middle"
              fontSize={11}
              style={{ fill: 'var(--muted-foreground)' }}
            >
              18
            </text>

            {/* Halo under the selected arc */}
            {selected && (
              <path
                d={arcPath(selected.startMin, selected.endMin)}
                fill="none"
                strokeWidth={40}
                strokeLinecap="butt"
                style={{ stroke: 'var(--foreground)' }}
                opacity={0.14}
              />
            )}

            {/* Block arcs */}
            {filtered.map((b) => {
              const isSelected = b.id === selectedId
              return (
                <path
                  key={b.id}
                  d={arcPath(b.startMin, b.endMin)}
                  fill="none"
                  stroke={CATEGORIES[b.category].color}
                  strokeWidth={isSelected ? 34 : 26}
                  strokeLinecap="butt"
                  opacity={isSelected ? 1 : selected ? 0.5 : 0.9}
                  className="cursor-pointer transition-opacity hover:opacity-100"
                  onClick={() => onSelect(b.id)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault()
                      onSelect(b.id)
                    }
                  }}
                  tabIndex={0}
                  role="button"
                  aria-label={`${b.start}–${b.end} ${b.title}, ${fmtDur(b.minutes)}`}
                  aria-pressed={isSelected}
                >
                  <title>{`${b.start}–${b.end} · ${b.title} · ${fmtDur(b.minutes)}`}</title>
                </path>
              )
            })}

            {/* Now marker */}
            {NOW_MIN >= DAY_START && NOW_MIN <= CLOCK_END && (
              <g>
                <line
                  x1={nowInner.x}
                  y1={nowInner.y}
                  x2={nowOuter.x}
                  y2={nowOuter.y}
                  strokeWidth={2}
                  opacity={0.65}
                  style={{ stroke: 'var(--foreground)' }}
                />
                <title>Сейчас · {fmtMin(NOW_MIN)}</title>
              </g>
            )}
          </svg>

          {/* Center */}
          <div className="pointer-events-none absolute inset-0 flex items-center justify-center px-[19%]">
            {selected ? (
              <div className="flex min-w-0 flex-col items-center gap-1.5 text-center">
                <p className="text-xs text-muted-foreground tabular-nums">
                  {selected.start}–{selected.end}
                </p>
                <p className="line-clamp-3 text-base leading-snug font-semibold text-pretty">{selected.title}</p>
                <p className="text-sm text-muted-foreground tabular-nums">{fmtDur(selected.minutes)}</p>
                <CategoryBadge id={selected.category} />
                {selected.state === 'provisional' && (
                  <p className="text-[11px] text-muted-foreground">предварительно</p>
                )}
              </div>
            ) : (
              <div className="flex flex-col items-center gap-1.5 text-center">
                <p className="text-sm text-muted-foreground tabular-nums">
                  {filtered.length} блок{filtered.length === 1 ? '' : filtered.length < 5 ? 'а' : 'ов'}
                </p>
              </div>
            )}
          </div>
        </div>

        {/* Legend */}
        <div className="mt-3 flex flex-wrap justify-center gap-x-4 gap-y-1.5">
          {stats.byCategory.map((cat) => (
            <span key={cat.id} className="flex items-center gap-1.5 text-xs text-muted-foreground">
              <CategoryDot id={cat.id} />
              {cat.name}
              <span className="tabular-nums">{fmtDur(cat.minutes)}</span>
            </span>
          ))}
        </div>
      </div>

      {/* Block list */}
      <div className="min-w-0 flex-1 rounded-xl border bg-card p-3 shadow-xs">
        <div className="flex items-baseline justify-between gap-3 px-1.5 pt-1 pb-2">
          <p className="text-xs text-muted-foreground tabular-nums">
            {filtered.length} из {blocks.length}
          </p>
        </div>

        {filtered.length === 0 ? (
          <p className="px-2.5 py-6 text-center text-sm text-muted-foreground">
            По запросу «{query.trim()}» ничего не найдено.
          </p>
        ) : (
          <div className="flex flex-col gap-0.5">
            {filtered.map((b) => {
              const isSelected = b.id === selectedId
              return (
                <button
                  key={b.id}
                  type="button"
                  onClick={() => onSelect(b.id)}
                  aria-pressed={isSelected}
                  title={`${b.start}–${b.end} · ${b.title}`}
                  className={cn(
                    'flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left transition-colors',
                    isSelected ? 'bg-accent ring-1 ring-primary/60' : 'hover:bg-accent/70',
                  )}
                >
                  <CategoryDot id={b.category} />
                  <span className="w-[92px] shrink-0 text-xs text-muted-foreground tabular-nums">
                    {b.start}–{b.end}
                  </span>
                  <span className="min-w-0 flex-1 truncate text-[13px]">{b.title}</span>
                  <span className="hidden w-20 shrink-0 truncate text-right text-xs text-muted-foreground sm:block">
                    {b.app}
                  </span>
                  <span className="w-16 shrink-0 text-right text-xs text-muted-foreground tabular-nums">
                    {fmtDur(b.minutes)}
                  </span>
                </button>
              )
            })}
          </div>
        )}
      </div>
    </div>
  )
}
