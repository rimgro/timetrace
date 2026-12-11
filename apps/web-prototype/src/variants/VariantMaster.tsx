import { Fragment, useRef, type KeyboardEvent } from 'react'
import { Lock } from 'lucide-react'
import { CategoryDot, Inspector } from '@/components/shared'
import { Separator } from '@/components/ui/separator'
import { CATEGORIES, fmtDur, type Block, type VariantProps } from '@/lib/data'
import { cn } from '@/lib/utils'

function matchesQuery(b: Block, raw: string): boolean {
  const q = raw.trim().toLowerCase()
  if (!q) return true
  const hay = [b.title, b.summary, b.app, b.start, b.end, CATEGORIES[b.category].name, ...b.facts]
    .join(' ')
    .toLowerCase()
  return q.split(/\s+/).every((tok) => hay.includes(tok))
}

function blockWord(n: number): string {
  if (n % 10 === 1 && n % 100 !== 11) return 'блок'
  if ([2, 3, 4].includes(n % 10) && ![12, 13, 14].includes(n % 100)) return 'блока'
  return 'блоков'
}

export default function VariantMaster({ blocks, selectedId, onSelect, query }: VariantProps) {
  const rowRefs = useRef(new Map<string, HTMLButtonElement>())

  const filtered = blocks.filter((b) => matchesQuery(b, query)).sort((a, b) => a.startMin - b.startMin)
  const selected = filtered.find((b) => b.id === selectedId) ?? filtered[0] ?? null
  const tabbableId = filtered.some((b) => b.id === selected?.id) ? selected?.id : filtered[0]?.id

  const hourTotals = new Map<number, number>()
  for (const b of filtered) {
    const h = Math.floor(b.startMin / 60)
    hourTotals.set(h, (hourTotals.get(h) ?? 0) + b.minutes)
  }

  const focusRow = (id: string) => {
    const el = rowRefs.current.get(id)
    el?.focus()
    el?.scrollIntoView({ block: 'nearest' })
  }

  const move = (fromId: string, delta: number) => {
    const idx = filtered.findIndex((b) => b.id === fromId)
    if (idx < 0) return
    const next = filtered[Math.min(filtered.length - 1, Math.max(0, idx + delta))]
    if (!next) return
    onSelect(next.id)
    focusRow(next.id)
  }

  const jump = (toEnd: boolean) => {
    const target = toEnd ? filtered[filtered.length - 1] : filtered[0]
    if (!target) return
    onSelect(target.id)
    focusRow(target.id)
  }

  const onRowKeyDown = (e: KeyboardEvent<HTMLButtonElement>, id: string) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      move(id, 1)
    } else if (e.key === 'ArrowUp') {
      e.preventDefault()
      move(id, -1)
    } else if (e.key === 'Home') {
      e.preventDefault()
      jump(false)
    } else if (e.key === 'End') {
      e.preventDefault()
      jump(true)
    }
  }

  return (
    <div className="grid grid-cols-1 items-start gap-4 lg:grid-cols-[minmax(0,1fr)_360px]">
      <section aria-label="Блоки дня" className="bg-card min-w-0 overflow-hidden rounded-xl border">
        <div className="flex items-center justify-between gap-3 border-b px-3 py-2">
          <p className="text-muted-foreground text-xs tabular-nums">
            {filtered.length} {blockWord(filtered.length)}
          </p>
        </div>

        {filtered.length === 0 ? (
          <p className="text-muted-foreground px-4 py-10 text-center text-sm">
            Ничего не найдено{query.trim() ? <> по запросу «{query.trim()}»</> : ''}.
          </p>
        ) : (
          <div>
            {filtered.map((b, i) => {
              const hour = Math.floor(b.startMin / 60)
              const showDivider = i === 0 || hour !== Math.floor(filtered[i - 1].startMin / 60)
              const isSelected = b.id === selected?.id

              return (
                <Fragment key={b.id}>
                  {showDivider && (
                    <div className="flex items-center gap-3 px-3 pt-3 pb-1.5">
                      <span className="text-muted-foreground text-[11px] font-medium tracking-wide tabular-nums">
                        {String(hour).padStart(2, '0')}:00
                      </span>
                      <span className="text-muted-foreground/70 text-[11px] tabular-nums">
                        {fmtDur(hourTotals.get(hour) ?? 0)}
                      </span>
                      <Separator className="flex-1" />
                    </div>
                  )}

                  <button
                    ref={(el) => {
                      if (el) rowRefs.current.set(b.id, el)
                      else rowRefs.current.delete(b.id)
                    }}
                    type="button"
                    tabIndex={b.id === tabbableId ? 0 : -1}
                    aria-pressed={isSelected}
                    aria-label={`${b.start}–${b.end}, ${b.title}, ${b.app}, ${fmtDur(b.minutes)}`}
                    onClick={() => onSelect(b.id)}
                    onKeyDown={(e) => onRowKeyDown(e, b.id)}
                    className={cn(
                      'flex w-full items-center gap-2.5 border-b border-border/60 px-3 py-[7px] text-left outline-none last:border-b-0 focus-visible:bg-accent focus-visible:ring-2 focus-visible:ring-ring/60 focus-visible:ring-inset',
                      isSelected ? 'bg-accent' : 'hover:bg-muted/50',
                    )}
                    style={isSelected ? { boxShadow: `inset 3px 0 0 ${CATEGORIES[b.category].color}` } : undefined}
                  >
                    <span className="w-11 shrink-0 text-xs tabular-nums sm:w-[6.75rem]">
                      <span className={isSelected ? 'font-medium' : 'text-muted-foreground'}>{b.start}</span>
                      <span className="text-muted-foreground/70 hidden sm:inline"> – {b.end}</span>
                    </span>

                    <CategoryDot id={b.category} />

                    <span className="flex min-w-0 flex-1 items-center gap-1.5">
                      <span className={cn('truncate text-[13px]', isSelected && 'font-medium')}>{b.title}</span>
                      {b.state === 'provisional' && (
                        <span
                          aria-hidden
                          title="Предварительный блок"
                          className="size-1.5 shrink-0 rounded-full bg-amber-400"
                        />
                      )}
                      {b.locked && <Lock className="text-muted-foreground size-3 shrink-0" aria-label="Закреплено" />}
                    </span>

                    <span className="text-muted-foreground hidden max-w-36 truncate text-xs md:block">{b.app}</span>

                    <span className="text-muted-foreground w-16 shrink-0 text-right text-xs tabular-nums">
                      {fmtDur(b.minutes)}
                    </span>
                  </button>
                </Fragment>
              )
            })}
          </div>
        )}
      </section>

      <aside aria-label="Детали выбранного блока" className="min-w-0 lg:sticky lg:top-4">
        <div className="bg-card rounded-xl border p-4 lg:max-h-[calc(100dvh-2rem)] lg:overflow-y-auto">
          <Inspector block={selected} />
        </div>
      </aside>
    </div>
  )
}
