import { useMemo, useState } from 'react'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Separator } from '@/components/ui/separator'
import { cn } from '@/lib/utils'
import fixture from '../../../desktop/fixtures/demo-snapshot.json'

interface Frame {
  id: string
  capturedAt: string
  app: string
  window: string | null
  url: string | null
  text: string | null
  textSource: string
  focused: boolean
}

const snapshot = fixture as any
const allFrames: Frame[] = [...((snapshot.frames ?? []) as Frame[])].sort((a, b) =>
  (b.capturedAt ?? '').localeCompare(a.capturedAt ?? ''),
)

function fmtTime(iso: string): string {
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  return new Intl.DateTimeFormat('ru-RU', { hour: '2-digit', minute: '2-digit' }).format(d)
}

function frameWord(n: number): string {
  if (n % 10 === 1 && n % 100 !== 11) return 'кадр'
  if ([2, 3, 4].includes(n % 10) && ![12, 13, 14].includes(n % 100)) return 'кадра'
  return 'кадров'
}

function preview(f: Frame): string {
  return f.text?.split('\n').map((l) => l.trim()).find(Boolean) ?? ''
}

export default function PageTimeline({ query }: { query: string }) {
  const [localQuery, setLocalQuery] = useState('')
  const [selectedId, setSelectedId] = useState<string | null>(null)

  const tokens = useMemo(() => {
    const parts = [query, localQuery].map((s) => s.trim().toLowerCase()).filter(Boolean)
    return parts.flatMap((s) => s.split(/\s+/).filter(Boolean))
  }, [query, localQuery])

  const filtered = useMemo(
    () =>
      allFrames.filter((f) => {
        if (tokens.length === 0) return true
        const hay = [f.window, f.text, f.app, f.url].filter(Boolean).join(' ').toLowerCase()
        return tokens.every((t) => hay.includes(t))
      }),
    [tokens],
  )

  const selected = filtered.find((f) => f.id === selectedId) ?? filtered[0] ?? null

  const meta = selected
    ? [fmtTime(selected.capturedAt), selected.app, selected.textSource, selected.url]
        .filter(Boolean)
        .join(' · ')
    : ''

  return (
    <div className="flex flex-col gap-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Кадры экрана</h1>
        <p className="text-muted-foreground mt-1 text-sm">Сырые кадры и их текст: доказательная база карточек дня, а не лента событий.</p>
      </div>

      <div className="flex flex-wrap items-end gap-3">
        <div className="grid w-full max-w-sm gap-1.5">
          <Label htmlFor="timeline-screen-search">Поиск по экрану</Label>
          <Input
            id="timeline-screen-search"
            value={localQuery}
            onChange={(e) => setLocalQuery(e.target.value)}
          />
        </div>
        <p className="text-muted-foreground pb-2 text-xs tabular-nums">
          {filtered.length} {frameWord(filtered.length)}
        </p>
      </div>

      <div className="flex flex-col items-start gap-4 lg:flex-row lg:gap-6">
        <section
          aria-label="Кадры экрана"
          className="bg-card w-full min-w-0 flex-1 overflow-hidden rounded-xl border"
        >
          {filtered.length === 0 ? (
            <p className="text-muted-foreground px-4 py-10 text-center text-sm">
              {tokens.length > 0 ? 'Ничего не найдено' : 'Кадров нет'}
            </p>
          ) : (
            <div>
              {filtered.map((f) => {
                const isSelected = f.id === selected?.id
                const title = f.window?.trim() || f.app
                const line = preview(f)
                const time = fmtTime(f.capturedAt)
                return (
                  <button
                    key={f.id}
                    type="button"
                    aria-pressed={isSelected}
                    aria-label={`${time}, ${title}, ${f.app}`}
                    onClick={() => setSelectedId(f.id)}
                    className={cn(
                      'flex w-full items-center gap-3 border-b border-border/60 px-3 py-2.5 text-left outline-none transition-colors last:border-b-0 focus-visible:bg-accent focus-visible:ring-2 focus-visible:ring-ring/60 focus-visible:ring-inset',
                      isSelected ? 'bg-accent' : 'hover:bg-muted/50',
                    )}
                  >
                    <span
                      className={cn(
                        'w-11 shrink-0 text-xs tabular-nums',
                        isSelected ? 'font-medium' : 'text-muted-foreground',
                      )}
                    >
                      {time}
                    </span>
                    <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <span className={cn('truncate text-[13px]', isSelected && 'font-medium')}>
                        {title}
                      </span>
                      {line && line !== title && (
                        <span className="text-muted-foreground truncate text-xs">{line}</span>
                      )}
                    </span>
                    {f.window?.trim() && (
                      <span className="text-muted-foreground hidden max-w-32 shrink-0 truncate text-xs sm:block">
                        {f.app}
                      </span>
                    )}
                  </button>
                )
              })}
            </div>
          )}
        </section>

        {selected && (
          <aside aria-label="Детали кадра" className="w-full shrink-0 lg:sticky lg:top-4 lg:w-[380px]">
            <div className="bg-card flex max-h-[calc(100dvh-2rem)] flex-col gap-4 overflow-y-auto rounded-xl border p-4">
              <div className="bg-muted/60 flex aspect-video flex-col items-center justify-center gap-1 rounded-lg border">
                <span className="text-lg font-medium tabular-nums">{fmtTime(selected.capturedAt)}</span>
                <span className="text-muted-foreground text-xs">{selected.app}</span>
              </div>

              <div className="flex flex-col gap-1">
                {selected.window?.trim() && (
                  <h3 className="text-sm font-medium break-words">{selected.window}</h3>
                )}
                <p className="text-muted-foreground text-xs break-all tabular-nums">{meta}</p>
              </div>

              <Separator />

              {selected.text?.trim() ? (
                <p className="text-sm leading-relaxed break-words whitespace-pre-wrap">{selected.text}</p>
              ) : (
                <p className="text-muted-foreground text-sm">Текст не захвачен</p>
              )}
            </div>
          </aside>
        )}
      </div>
    </div>
  )
}
