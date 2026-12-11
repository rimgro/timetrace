import { ChevronUp, Lock } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Separator } from '@/components/ui/separator'
import { CategoryBadge, CategoryDot } from '@/components/shared'
import { RECAP, fmtDur, type Block, type VariantProps } from '@/lib/data'
import { cn } from '@/lib/utils'

function filterBlocks(blocks: Block[], query: string): Block[] {
  const q = query.trim().toLowerCase()
  if (!q) return blocks
  return blocks.filter(
    (b) => b.title.toLowerCase().includes(q) || b.app.toLowerCase().includes(q),
  )
}

function framesWord(n: number): string {
  const mod10 = n % 10
  const mod100 = n % 100
  if (mod10 === 1 && mod100 !== 11) return 'кадр'
  if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) return 'кадра'
  return 'кадров'
}

interface Chapter {
  id: string
  title: string
  range: string
  from: number
  to: number
}

const CHAPTERS: Chapter[] = [
  { id: 'morning', title: 'Утро', range: 'до 12:00', from: 0, to: 12 * 60 },
  { id: 'day', title: 'День', range: '12:00–15:00', from: 12 * 60, to: 15 * 60 },
  { id: 'evening', title: 'Вечер', range: 'после 15:00', from: 15 * 60, to: Number.POSITIVE_INFINITY },
]

export default function VariantStory({ blocks, selectedId, onSelect, query }: VariantProps) {
  const filtered = filterBlocks(blocks, query)

  const renderEntry = (block: Block) => {
    const selected = block.id === selectedId
    const detailId = `story-detail-${block.id}`
    const evidence = block.cards.slice(0, 4)
    const extraCards = block.cards.length - evidence.length

    return (
      <article
        key={block.id}
        className={cn(
          'rounded-lg transition-colors',
          selected ? 'bg-accent/55 ring-1 ring-border' : 'hover:bg-accent/30',
        )}
      >
        <div className="grid gap-x-4 px-3 py-3 sm:grid-cols-[4.25rem_minmax(0,1fr)]">
          <div aria-hidden className="hidden pt-0.5 text-right sm:block">
            <span className="text-muted-foreground block text-xs font-medium tabular-nums">{block.start}</span>
            <span className="text-muted-foreground/60 mt-0.5 block text-[11px] tabular-nums">{block.end}</span>
          </div>

          <div className="min-w-0">
            <button
              type="button"
              aria-expanded={selected}
              aria-controls={detailId}
              onClick={() => onSelect(block.id)}
              className="block w-full rounded-md text-left focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
            >
              <span className="flex items-start gap-2">
                <CategoryDot id={block.category} className="mt-[7px]" />
                <span className="min-w-0 flex-1">
                  <span className="flex items-start gap-1.5">
                    <span className="min-w-0 flex-1 text-[15px] leading-snug font-medium text-pretty">
                      {block.title}
                    </span>
                    {block.locked && (
                      <Lock aria-hidden className="text-muted-foreground mt-1 size-3.5 shrink-0" />
                    )}
                  </span>
                  <span className="text-muted-foreground mt-1 block text-xs leading-relaxed">
                    <span className="tabular-nums sm:hidden">
                      {block.start}–{block.end}{' '}
                    </span>
                    <span className="tabular-nums">{fmtDur(block.minutes)}</span>
                  </span>
                  {!selected && (
                    <span className="text-muted-foreground mt-1.5 block text-sm leading-relaxed line-clamp-2">
                      {block.summary}
                    </span>
                  )}
                </span>
              </span>
            </button>

            {selected && (
              <div id={detailId} className="mt-3 grid gap-3 border-t border-border/70 pt-3">
                <p className="text-[15px] leading-relaxed text-pretty">{block.summary}</p>

                <div className="flex flex-wrap gap-1.5">
                  <CategoryBadge id={block.category} />
                  {block.state === 'provisional' && (
                    <Badge variant="secondary" className="font-normal">
                      предварительно
                    </Badge>
                  )}
                  {block.isMeeting && (
                    <Badge variant="secondary" className="font-normal">
                      созвон
                    </Badge>
                  )}
                  {block.locked && (
                    <Badge variant="secondary" className="font-normal">
                      закреплено
                    </Badge>
                  )}
                </div>

                {block.distractionNote && (
                  <p className="rounded-md bg-red-500/10 px-3 py-2 text-[13px] leading-snug text-red-600 dark:text-red-300">
                    {block.distractionNote}
                  </p>
                )}

                {block.gapBeforeMin > 0 && (
                  <p className="text-muted-foreground text-xs">Перед блоком пауза {block.gapBeforeMin} мин.</p>
                )}

                <div>
                  <p className="text-muted-foreground text-xs font-medium">Факты</p>
                  <ul className="mt-1.5 grid gap-1 text-sm leading-relaxed">
                    {block.facts.slice(0, 6).map((f) => (
                      <li key={f} className="flex gap-2">
                        <span className="text-pretty">{f}</span>
                      </li>
                    ))}
                  </ul>
                </div>

                <div className="bg-muted/30 rounded-md border px-3 py-2.5">
                  <p className="text-muted-foreground text-xs font-medium">
                    {block.cards.length} {framesWord(block.cards.length)}
                  </p>
                  <ul className="mt-2 grid gap-1.5 text-xs leading-relaxed">
                    {evidence.map((c) => (
                      <li key={c.id} className="flex gap-2">
                        <span className="text-muted-foreground shrink-0 tabular-nums">
                          {c.start}–{c.end}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="font-medium">{c.app}</span>
                          {c.window ? <span> · {c.window}</span> : null}
                          <span className="text-muted-foreground">, {c.facts[0] ?? c.title}</span>
                        </span>
                      </li>
                    ))}
                    {extraCards > 0 && (
                      <li className="text-muted-foreground pl-[4.75rem]">… и ещё {extraCards}</li>
                    )}
                  </ul>
                </div>

                <div className="flex justify-end">
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="text-muted-foreground font-normal"
                    onClick={() => onSelect(null)}
                  >
                    <ChevronUp aria-hidden />
                    Свернуть
                  </Button>
                </div>
              </div>
            )}
          </div>
        </div>
      </article>
    )
  }

  return (
    <div className="mx-auto w-full max-w-3xl pb-10">
      <header>
        <p className="text-lg leading-relaxed text-pretty sm:text-xl sm:leading-8">
          {RECAP.summary}
        </p>

        <div className="mt-6 grid gap-5 sm:grid-cols-2">
          <div>
            <p className="text-muted-foreground text-xs font-medium">Сделано</p>
            <ul className="mt-1.5 grid gap-1 text-sm leading-relaxed">
              {RECAP.done.map((item) => (
                <li key={item} className="flex gap-2">
                  <span className="text-pretty">{item}</span>
                </li>
              ))}
            </ul>
          </div>
          <div>
            <p className="text-muted-foreground text-xs font-medium">Дальше</p>
            <ul className="mt-1.5 grid gap-1 text-sm leading-relaxed">
              {RECAP.next.map((item) => (
                <li key={item} className="flex gap-2">
                  <span className="text-pretty">{item}</span>
                </li>
              ))}
            </ul>
          </div>
        </div>

        <p className="text-muted-foreground mt-5 border-l-2 pl-3 text-sm leading-relaxed">
          {RECAP.focusNote}
        </p>

        <Separator className="my-8" />
      </header>

      {filtered.length === 0 ? (
        <div className="text-muted-foreground flex min-h-40 items-center justify-center rounded-xl border border-dashed p-6 text-center text-sm">
          По запросу «{query.trim()}» ничего не нашлось.
        </div>
      ) : (
        <div className="grid gap-10">
          {CHAPTERS.map((chapter) => {
            const entries = filtered.filter(
              (b) => b.startMin >= chapter.from && b.startMin < chapter.to,
            )
            if (entries.length === 0) return null

            return (
              <section key={chapter.id} aria-label={chapter.title}>
                <div className="flex items-baseline gap-3">
                  <h2 className="text-base font-semibold">{chapter.title}</h2>
                  <span className="text-muted-foreground text-xs tabular-nums">{chapter.range}</span>
                  <Separator className="flex-1" />
                </div>
                <div className="mt-2 grid gap-1">{entries.map(renderEntry)}</div>
              </section>
            )
          })}
        </div>
      )}
    </div>
  )
}
