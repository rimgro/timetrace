import { Fragment } from 'react'
import { Lock } from 'lucide-react'
import { CategoryBadge, CategoryDot, Inspector } from '@/components/shared'
import { Badge } from '@/components/ui/badge'
import { Card } from '@/components/ui/card'
import { CATEGORIES, INTENTION, NOW_MIN, STATUS, fmtDur, type Block, type VariantProps } from '@/lib/data'
import { cn } from '@/lib/utils'

function matchesQuery(b: Block, raw: string): boolean {
  const q = raw.trim().toLowerCase()
  if (!q) return true
  const hay = [b.title, b.summary, b.app, b.start, b.end, CATEGORIES[b.category].name, ...b.facts]
    .join(' ')
    .toLowerCase()
  return q.split(/\s+/).every((tok) => hay.includes(tok))
}

const RELATION_LABEL: Record<string, string> = {
  supports: 'поддерживает цель',
  obstructs: 'мешает цели',
  neutral: 'нейтрально к цели',
  unclear: 'связь с целью неясна',
}

export default function VariantNow({ blocks, selectedId, onSelect, query }: VariantProps) {
  const sortedAll = [...blocks].sort((a, b) => a.startMin - b.startMin)
  const filtered = sortedAll.filter((b) => matchesQuery(b, query))

  const currentRaw =
    sortedAll.find((b) => NOW_MIN >= b.startMin && NOW_MIN < b.endMin) ??
    [...sortedAll].filter((b) => b.startMin <= NOW_MIN).pop() ??
    sortedAll[0] ??
    null
  // Query hides the now-card too when the current block doesn't match.
  const current = currentRaw && matchesQuery(currentRaw, query) ? currentRaw : null

  const rest = current ? filtered.filter((b) => b.id !== current.id) : filtered
  const focusBlocks = filtered.filter((b) => b.minutes >= 45 && b.category === 'work')
  const focusTotal = focusBlocks.reduce((s, b) => s + b.minutes, 0)

  const selectedBlock = filtered.find((b) => b.id === selectedId) ?? null

  const elapsed = current ? Math.max(0, Math.min(current.minutes, NOW_MIN - current.startMin)) : 0
  const pct = current && current.minutes > 0 ? Math.round((elapsed / current.minutes) * 100) : 0
  const confidence = Math.round(INTENTION.confidence * 100)
  const isLive = Boolean(current && current.state === 'provisional' && STATUS.recording)

  return (
    <div
      className={cn(
        'mx-auto grid w-full max-w-5xl grid-cols-1 items-start gap-4',
        selectedBlock ? 'lg:grid-cols-[minmax(0,1fr)_340px]' : 'lg:grid-cols-[minmax(0,1fr)]',
      )}
    >
      <div className="min-w-0 lg:col-start-1 lg:row-start-1">
        {current && (
          <Card
            className={cn(
              'overflow-hidden p-0',
              current.id === selectedId && 'border-foreground/25 bg-accent/30 ring-1 ring-foreground/10',
            )}
          >
            <button
              type="button"
              onClick={() => onSelect(current.id)}
              aria-pressed={current.id === selectedId}
              aria-label={`Сейчас: ${current.title}, ${current.start}–${current.end}`}
              className="flex w-full flex-col gap-3 p-5 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring/60 focus-visible:ring-inset sm:p-6"
            >
              <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
                <span className="flex items-center gap-2 text-xs font-medium">
                  <span className="relative flex size-2" aria-hidden>
                    {isLive && (
                      <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-60" />
                    )}
                    <span
                      className={cn(
                        'relative inline-flex size-2 rounded-full',
                        isLive ? 'bg-emerald-500' : 'bg-muted-foreground/60',
                      )}
                    />
                  </span>
                  {STATUS.recording ? 'Идёт запись' : 'Сейчас'}
                  {STATUS.recording && (
                    <span className="text-muted-foreground font-normal">кадр {STATUS.lastFrameAgo}</span>
                  )}
                </span>
                <span className="text-muted-foreground ml-auto text-xs tabular-nums">
                  {current.start}–{current.end} · {fmtDur(current.minutes)}
                </span>
              </span>

              <span className="text-xl leading-tight font-semibold tracking-tight text-balance sm:text-2xl">
                {current.title}
              </span>

              <span className="text-muted-foreground max-w-prose text-sm leading-relaxed text-pretty">
                {current.summary}
              </span>

              <span className="flex flex-wrap items-center gap-1.5">
                <CategoryBadge id={current.category} />
                {current.state === 'provisional' && <Badge variant="secondary">предварительно</Badge>}
                {current.isMeeting && <Badge variant="secondary">созвон</Badge>}
                {current.locked && (
                  <Badge variant="secondary">
                    <Lock /> закреплено
                  </Badge>
                )}
                <span className="text-muted-foreground text-xs">{current.app}</span>
              </span>

              {elapsed > 0 && elapsed < current.minutes && (
                <span className="flex items-center gap-3">
                  <span className="bg-muted h-1 flex-1 overflow-hidden rounded-full" aria-hidden>
                    <span
                      className="block h-full rounded-full"
                      style={{ width: `${pct}%`, background: CATEGORIES[current.category].color }}
                    />
                  </span>
                  <span className="text-muted-foreground text-[11px] tabular-nums">
                    прошло {fmtDur(elapsed)} из {fmtDur(current.minutes)}
                  </span>
                </span>
              )}
            </button>

            <div className="border-t px-5 py-4 sm:px-6">
              <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                <p className="text-muted-foreground text-xs">
                  {RELATION_LABEL[INTENTION.relation] ?? INTENTION.relation} · уверенность{' '}
                  <span className="tabular-nums">{confidence}%</span>
                </p>
              </div>
              <p className="mt-1.5 text-[15px] font-medium">{INTENTION.text}</p>
              <p className="text-muted-foreground mt-1 max-w-prose text-[13px] leading-snug">{INTENTION.reason}</p>
              <div className="bg-muted mt-3 h-1 max-w-xs overflow-hidden rounded-full" aria-hidden>
                <div className="bg-foreground/70 h-full rounded-full" style={{ width: `${confidence}%` }} />
              </div>
            </div>
          </Card>
        )}

        {focusBlocks.length > 0 && (
          <div className="mt-4">
            <div className="flex items-baseline justify-between gap-3 px-1">
              <p className="text-muted-foreground text-[11px] tabular-nums">
                {focusBlocks.length} · {fmtDur(focusTotal)}
              </p>
            </div>
            <div className="mt-2 flex flex-wrap gap-1.5">
              {focusBlocks.map((b) => {
                const isSelected = b.id === selectedId
                return (
                  <button
                    key={b.id}
                    type="button"
                    onClick={() => onSelect(b.id)}
                    aria-pressed={isSelected}
                    className={cn(
                      'flex max-w-full items-center gap-2 rounded-full border px-3 py-1.5 text-xs outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring/60',
                      isSelected
                        ? 'border-foreground/30 bg-accent font-medium'
                        : 'bg-card hover:bg-muted/60',
                    )}
                  >
                    <CategoryDot id={b.category} />
                    <span className="max-w-44 truncate">{b.title}</span>
                    <span className="text-muted-foreground shrink-0 tabular-nums">
                      {b.start} · {fmtDur(b.minutes)}
                    </span>
                  </button>
                )
              })}
            </div>
          </div>
        )}
      </div>

      {selectedBlock && (
        <aside
          aria-label="Детали выбранного блока"
          className="min-w-0 lg:col-start-2 lg:row-start-1 lg:row-span-2 lg:sticky lg:top-4"
        >
          <div className="bg-card rounded-xl border p-4 lg:max-h-[calc(100dvh-2rem)] lg:overflow-y-auto">
            <Inspector block={selectedBlock} />
          </div>
        </aside>
      )}

      <section aria-label="Остаток дня" className="min-w-0 lg:col-start-1 lg:row-start-2">
        <div className="flex items-baseline justify-between gap-3 px-1">
          <p className="text-sm font-medium">Остаток дня</p>
          <p className="text-muted-foreground text-[11px] tabular-nums">
            {rest.length} блоков
          </p>
        </div>

        {rest.length === 0 ? (
          <p className="text-muted-foreground bg-card mt-2 rounded-xl border px-4 py-10 text-center text-sm">
            Ничего не найдено{query.trim() ? <> по запросу «{query.trim()}»</> : ', день пуст'}.
          </p>
        ) : (
          <div className="bg-card mt-2 overflow-hidden rounded-xl border">
            {rest.map((b) => {
              const isFuture = b.startMin > NOW_MIN
              const isSelected = b.id === selectedId

              return (
                <Fragment key={b.id}>
                  <button
                    type="button"
                    onClick={() => onSelect(b.id)}
                    aria-pressed={isSelected}
                    aria-label={`${b.start}–${b.end}, ${b.title}, ${b.app}, ${fmtDur(b.minutes)}`}
                    className={cn(
                      'flex w-full items-center gap-2.5 border-b border-border/60 px-3 py-2.5 text-left outline-none transition-opacity last:border-b-0 focus-visible:bg-accent focus-visible:ring-2 focus-visible:ring-ring/60 focus-visible:ring-inset',
                      isSelected ? 'bg-accent' : 'hover:bg-muted/50',
                      isFuture && !isSelected && 'opacity-55 hover:opacity-100',
                    )}
                    style={
                      isSelected ? { boxShadow: `inset 3px 0 0 ${CATEGORIES[b.category].color}` } : undefined
                    }
                  >
                    <span className="w-11 shrink-0 text-xs tabular-nums sm:w-[6.75rem]">
                      <span className={cn(isSelected ? 'font-medium' : 'text-muted-foreground')}>{b.start}</span>
                      <span className="text-muted-foreground/70 hidden sm:inline"> – {b.end}</span>
                    </span>
                    <CategoryDot id={b.category} />
                    <span className="flex min-w-0 flex-1 items-center gap-1.5">
                      <span className={cn('truncate text-sm', isSelected && 'font-medium')}>{b.title}</span>
                      {b.state === 'provisional' && (
                        <span
                          aria-hidden
                          title="Предварительный блок"
                          className="size-1.5 shrink-0 rounded-full bg-amber-400"
                        />
                      )}
                    </span>
                    <span className="text-muted-foreground hidden max-w-32 truncate text-xs sm:block">
                      {b.app}
                    </span>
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
    </div>
  )
}
