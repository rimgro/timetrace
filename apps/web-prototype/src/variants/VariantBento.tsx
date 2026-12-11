import { useMemo, type ReactNode } from 'react'
import { ArrowRight, Check, Crosshair, EyeOff } from 'lucide-react'
import { CategoryDot, Inspector } from '@/components/shared'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import {
  CATEGORIES,
  DAY_END,
  DAY_START,
  fmtDur,
  NOW_MIN,
  RECAP,
  statsFor,
  type Block,
  type CategoryId,
  type VariantProps,
} from '@/lib/data'
import { cn } from '@/lib/utils'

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

function BlockRow({
  block,
  selected,
  onSelect,
}: {
  block: Block
  selected: boolean
  onSelect: (id: string) => void
}) {
  return (
    <button
      type="button"
      onClick={() => onSelect(block.id)}
      aria-pressed={selected}
      title={`${block.start}–${block.end} · ${block.title}`}
      className={cn(
        'flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-left transition-colors',
        selected ? 'bg-accent ring-1 ring-primary/60' : 'hover:bg-accent/70',
      )}
    >
      <CategoryDot id={block.category} />
      <span className="w-[92px] shrink-0 text-xs text-muted-foreground tabular-nums">
        {block.start}–{block.end}
      </span>
      <span className="min-w-0 flex-1 truncate text-[13px]">{block.title}</span>
      <span className="hidden w-20 shrink-0 truncate text-right text-xs text-muted-foreground xl:block">
        {block.app}
      </span>
      <span className="w-16 shrink-0 text-right text-xs text-muted-foreground tabular-nums">
        {fmtDur(block.minutes)}
      </span>
    </button>
  )
}

function EmptyNote({ children }: { children: ReactNode }) {
  return <p className="px-2.5 py-3 text-[13px] text-muted-foreground">{children}</p>
}

export default function VariantBento({ blocks, selectedId, onSelect, query }: VariantProps) {
  const filtered = useMemo(() => filterBlocks(blocks, query), [blocks, query])
  const stats = useMemo(() => statsFor(filtered), [filtered])
  const selectedBlock = filtered.find((b) => b.id === selectedId) ?? null

  const focusBlocks = filtered.filter((b) => b.category === 'work' && b.minutes >= 45)
  const distractionBlocks = filtered.filter((b) => b.category === 'distraction' || b.distractionNote)

  const appRows = useMemo(() => {
    const byApp = new Map<string, { minutes: number; byCategory: Map<CategoryId, number> }>()
    for (const b of filtered) {
      const row = byApp.get(b.app) ?? { minutes: 0, byCategory: new Map<CategoryId, number>() }
      row.minutes += b.minutes
      row.byCategory.set(b.category, (row.byCategory.get(b.category) ?? 0) + b.minutes)
      byApp.set(b.app, row)
    }
    return [...byApp.entries()]
      .map(([app, row]) => {
        const top = [...row.byCategory.entries()].sort((a, b) => b[1] - a[1])[0]
        return {
          app,
          minutes: row.minutes,
          color: top ? CATEGORIES[top[0]].color : 'var(--muted-foreground)',
        }
      })
      .sort((a, b) => b.minutes - a.minutes)
  }, [filtered])
  const appTotal = appRows.reduce((s, r) => s + r.minutes, 0)

  const axisEnd = Math.max(DAY_END, 18 * 60)
  const axisSpan = axisEnd - DAY_START
  const nowPct = ((NOW_MIN - DAY_START) / axisSpan) * 100
  const hourMarks = [9, 10, 11, 12, 13, 14, 15, 16, 17, 18]

  const kpis = [
    { label: 'Активно', value: fmtDur(stats.active) },
    { label: 'Фокус-блок', value: fmtDur(stats.longest) },
    { label: 'Отвлечения', value: fmtDur(stats.distraction) },
    { label: 'Блоков', value: String(filtered.length) },
  ]

  return (
    <div className="mx-auto grid w-full grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-12 lg:grid-flow-dense">
      {/* RECAP */}
      <Card className="md:col-span-2 lg:col-span-5">
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="text-sm">Итог дня</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col gap-4 px-4 pb-4">
          <p className="text-sm leading-relaxed text-pretty">{RECAP.summary}</p>

          <div className="grid gap-4 sm:grid-cols-2">
            <div>
              <p className="mb-1.5 text-xs font-medium text-muted-foreground">Сделано</p>
              <ul className="space-y-1.5 text-[13px] leading-snug">
                {RECAP.done.map((item) => (
                  <li key={item} className="flex gap-2">
                    <Check className="mt-0.5 size-3.5 shrink-0" />
                    <span className="text-pretty">{item}</span>
                  </li>
                ))}
              </ul>
            </div>
            <div>
              <p className="mb-1.5 text-xs font-medium text-muted-foreground">Дальше</p>
              <ul className="space-y-1.5 text-[13px] leading-snug">
                {RECAP.next.map((item) => (
                  <li key={item} className="flex gap-2">
                    <ArrowRight className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
                    <span className="text-pretty">{item}</span>
                  </li>
                ))}
              </ul>
            </div>
          </div>

          <p className="border-t pt-3 text-[13px] leading-snug text-muted-foreground text-pretty">
            {RECAP.focusNote}
          </p>

          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {kpis.map((kpi) => (
              <div key={kpi.label} className="rounded-lg bg-muted/60 px-3 py-2">
                <p className="text-muted-foreground text-[11px]">{kpi.label}</p>
                <p className="mt-0.5 text-sm font-semibold tabular-nums">{kpi.value}</p>
              </div>
            ))}
          </div>
        </CardContent>
      </Card>

      {/* Inspector */}
      <Card className="md:col-span-2 lg:col-span-4 lg:row-span-2">
        <CardContent className="px-4 pt-4 pb-4">
          <Inspector block={selectedBlock} />
        </CardContent>
      </Card>

      {/* Apps breakdown */}
      <Card className="lg:col-span-3">
        <CardContent className="space-y-2.5 px-4 pt-4 pb-4">
          {appRows.length === 0 ? (
            <EmptyNote>Ничего не найдено по текущему запросу.</EmptyNote>
          ) : (
            appRows.map((row) => (
              <div key={row.app}>
                <div className="mb-1 flex items-baseline justify-between gap-2 text-xs">
                  <span className="min-w-0 truncate">{row.app}</span>
                  <span className="shrink-0 text-muted-foreground tabular-nums">
                    {fmtDur(row.minutes)}
                    {appTotal > 0 && `, ${Math.round((row.minutes / appTotal) * 100)}%`}
                  </span>
                </div>
                <div className="h-1.5 overflow-hidden rounded-full bg-muted">
                  <div
                    className="h-full rounded-full"
                    style={{
                      width: appTotal > 0 ? `${(row.minutes / appTotal) * 100}%` : '0%',
                      background: row.color,
                    }}
                  />
                </div>
              </div>
            ))
          )}
        </CardContent>
      </Card>

      {/* Mini day strip */}
      <Card className="md:col-span-2 lg:col-span-5">
        <CardContent className="px-4 pt-4 pb-4">
          <div className="relative h-9 overflow-hidden rounded-lg bg-muted">
            {filtered.map((b) => {
              const selected = b.id === selectedId
              return (
                <button
                  key={b.id}
                  type="button"
                  onClick={() => onSelect(b.id)}
                  aria-pressed={selected}
                  title={`${b.start}–${b.end} · ${b.title} · ${fmtDur(b.minutes)}`}
                  className={cn(
                    'absolute inset-y-0 min-w-[3px] transition-opacity hover:brightness-110',
                    selected ? 'z-10 ring-2 ring-foreground/80 ring-inset' : selectedBlock ? 'opacity-55' : 'opacity-90',
                  )}
                  style={{
                    left: `${((b.startMin - DAY_START) / axisSpan) * 100}%`,
                    width: `${(b.minutes / axisSpan) * 100}%`,
                    background: CATEGORIES[b.category].color,
                  }}
                />
              )
            })}
            {nowPct >= 0 && nowPct <= 100 && (
              <span
                aria-hidden
                className="absolute inset-y-0 z-20 w-px bg-foreground/70"
                style={{ left: `${nowPct}%` }}
              />
            )}
          </div>
          <div className="relative mt-1.5 h-4 text-[10px] text-muted-foreground tabular-nums">
            {hourMarks.map((h, i) => (
              <span
                key={h}
                className={cn(
                  'absolute top-0',
                  i === 0 ? '' : i === hourMarks.length - 1 ? '-translate-x-full' : '-translate-x-1/2',
                )}
                style={{ left: `${((h * 60 - DAY_START) / axisSpan) * 100}%` }}
              >
                {String(h).padStart(2, '0')}
              </span>
            ))}
          </div>
        </CardContent>
      </Card>

      {/* Focus blocks */}
      <Card className="lg:col-span-3">
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="flex items-center gap-2 text-sm">
            <Crosshair className="size-4 text-muted-foreground" />
            Фокус-блоки
          </CardTitle>
        </CardHeader>
        <CardContent className="px-2 pb-3">
          {focusBlocks.length === 0 ? (
            <EmptyNote>Длинных рабочих блоков в выборке нет.</EmptyNote>
          ) : (
            focusBlocks.map((b) => (
              <BlockRow key={b.id} block={b} selected={b.id === selectedId} onSelect={onSelect} />
            ))
          )}
        </CardContent>
      </Card>

      {/* Distractions */}
      <Card className="lg:col-span-4">
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="flex items-center gap-2 text-sm">
            <EyeOff className="size-4 text-muted-foreground" />
            Отвлечения
            <span className="ml-auto text-xs font-normal text-muted-foreground tabular-nums">
              {fmtDur(stats.distraction)}
            </span>
          </CardTitle>
        </CardHeader>
        <CardContent className="px-2 pb-3">
          {distractionBlocks.length === 0 ? (
            <EmptyNote>Отвлечений в выборке нет.</EmptyNote>
          ) : (
            distractionBlocks.map((b) => (
              <div key={b.id}>
                <BlockRow block={b} selected={b.id === selectedId} onSelect={onSelect} />
                {b.distractionNote && (
                  <p className="px-2.5 pb-1.5 pl-9 text-xs leading-snug text-pretty text-red-600 dark:text-red-300">
                    {b.distractionNote}
                  </p>
                )}
              </div>
            ))
          )}
        </CardContent>
      </Card>

      {/* Blocks ribbon */}
      <Card className="md:col-span-2 lg:col-span-8">
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="text-sm">
            Лента дня
            <span className="ml-2 text-xs font-normal text-muted-foreground tabular-nums">
              {filtered.length} из {blocks.length}
            </span>
          </CardTitle>
        </CardHeader>
        <CardContent className="px-2 pb-3">
          {filtered.length === 0 ? (
            <EmptyNote>Ничего не найдено по текущему запросу.</EmptyNote>
          ) : (
            filtered.map((b) => (
              <BlockRow key={b.id} block={b} selected={b.id === selectedId} onSelect={onSelect} />
            ))
          )}
        </CardContent>
      </Card>
    </div>
  )
}
