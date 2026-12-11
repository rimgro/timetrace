import { useState } from 'react'
import { Check, Pause, Play } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { Separator } from '@/components/ui/separator'
import { BLOCKS, CATEGORIES, INTENTION, NOW_MIN, fmtDur, type Block, type FocusSession } from '@/lib/data'
import { cn } from '@/lib/utils'

function fmtClock(sec: number): string {
  const m = Math.floor(sec / 60)
  const s = sec % 60
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}

const DURATIONS = [25, 50, 90]

const RELATION_LABEL: Record<string, string> = {
  supports: 'поддерживает цель',
  supporting: 'поддерживает цель',
  aligned: 'поддерживает цель',
  neutral: 'другая работа',
  other: 'другая работа',
  unrelated: 'другая работа',
  idle: 'перерыв',
  break: 'перерыв',
  rest: 'перерыв',
  pause: 'перерыв',
  obstructs: 'возможно, отвлечение',
  distraction: 'возможно, отвлечение',
  distracts: 'возможно, отвлечение',
}

function matchesQuery(b: Block, raw: string): boolean {
  const q = raw.trim().toLowerCase()
  if (!q) return true
  const hay = [b.title, b.summary, b.app].join(' ').toLowerCase()
  return q.split(/\s+/).every((tok) => hay.includes(tok))
}

export function PageFocus({
  query,
  session,
  intention,
  onIntentionChange,
  onStart,
  onStop,
  onToggleSession,
}: {
  query: string
  session: FocusSession | null
  intention: string
  onIntentionChange: (v: string) => void
  onStart: (plannedMin: number) => void
  onStop: () => void
  onToggleSession: () => void
}) {
  const [plannedMin, setPlannedMin] = useState(50)

  const sorted = [...BLOCKS].sort((a, b) => a.startMin - b.startMin)
  const current =
    sorted.find((b) => NOW_MIN >= b.startMin && NOW_MIN < b.endMin) ??
    [...sorted].filter((b) => b.startMin <= NOW_MIN).pop() ??
    sorted[0] ??
    null

  const recent = sorted
    .filter((b) => b.id !== current?.id && b.startMin < (current?.startMin ?? Number.POSITIVE_INFINITY))
    .filter((b) => matchesQuery(b, query))
    .slice(-5)
    .reverse()

  const confidence = Math.round(INTENTION.confidence * 100)
  const relationLabel = RELATION_LABEL[INTENTION.relation] ?? 'другая работа'

  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
      <h1 className="text-2xl font-semibold tracking-tight">Фокус</h1>

      <Card>
        <CardHeader>
          <CardTitle>Сессия фокуса</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col gap-3">
          {session ? (
            <>
              <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                <span className="text-3xl font-semibold tabular-nums">
                  {fmtClock(session.elapsedSec)}
                  <span className="text-muted-foreground text-base font-normal"> / {fmtClock(session.plannedMin * 60)}</span>
                </span>
                {!session.running && <Badge variant="secondary">на паузе</Badge>}
              </div>
              <Progress value={Math.min(100, (session.elapsedSec / (session.plannedMin * 60)) * 100)} aria-label="Прогресс сессии" />
              <p className="text-sm font-medium">{session.intention}</p>
              <div className="flex gap-2">
                <Button variant="outline" size="sm" onClick={onToggleSession}>
                  {session.running ? <Pause /> : <Play />}
                  {session.running ? 'Пауза' : 'Продолжить'}
                </Button>
                <Button size="sm" onClick={onStop}>
                  <Check />
                  Завершить сессию
                </Button>
              </div>
              <p className="text-muted-foreground text-xs leading-snug">
                Сессия видна в боковой панели на любом экране. Пауза записи её не останавливает.
              </p>
            </>
          ) : (
            <>
              <div className="flex flex-wrap items-center gap-2">
                <div className="flex gap-1" role="group" aria-label="Длительность сессии">
                  {DURATIONS.map((m) => (
                    <button
                      key={m}
                      type="button"
                      aria-pressed={plannedMin === m}
                      onClick={() => setPlannedMin(m)}
                      className={cn(
                        'cursor-pointer rounded-md px-2.5 py-1.5 text-xs tabular-nums transition-colors',
                        plannedMin === m
                          ? 'bg-primary text-primary-foreground'
                          : 'text-muted-foreground hover:bg-accent hover:text-foreground',
                      )}
                    >
                      {m} мин
                    </button>
                  ))}
                </div>
                <Button size="sm" onClick={() => onStart(plannedMin)} disabled={!intention.trim()}>
                  <Play />
                  Запустить фокус
                </Button>
              </div>
              <p className="text-muted-foreground text-xs leading-snug">
                Сессия: цель с таймером. Журнал пишется как обычно.
              </p>
            </>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardContent className="pt-5">
          <div className="flex flex-col gap-2">
            <Label htmlFor="focus-goal">Цель дня</Label>
            <Input id="focus-goal" value={intention} onChange={(e) => onIntentionChange(e.target.value)} />
            <p className="text-muted-foreground text-xs leading-snug">
              Та же цель, что в боковой панели: сессия стартует с неё.
            </p>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Отношение к цели</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col gap-4">
          <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
            <p className="text-base font-medium">{relationLabel}</p>
            <p className="text-muted-foreground text-sm">
              Уверенность{' '}
              <span className="text-foreground font-medium tabular-nums">{confidence}%</span>
            </p>
          </div>
          <Progress value={confidence} aria-label="Уверенность" />
          <p className="text-muted-foreground text-sm leading-relaxed">{INTENTION.reason}</p>

          {current && (
            <>
              <Separator />
              <div className="flex flex-col gap-2">
                <h3 className="text-sm font-medium">Текущий блок</h3>
                <p className="leading-snug font-medium">{current.title}</p>
                <div className="text-muted-foreground flex flex-wrap items-center gap-x-3 gap-y-1.5 text-sm">
                  <span className="tabular-nums">
                    {current.start}–{current.end}
                  </span>
                  <span className="tabular-nums">{fmtDur(current.minutes)}</span>
                  <span className="inline-flex items-center gap-1.5">
                    <span
                      aria-hidden
                      className="size-2 shrink-0 rounded-full"
                      style={{ backgroundColor: CATEGORIES[current.category].color }}
                    />
                    {CATEGORIES[current.category].name}
                  </span>
                  <span>{current.app}</span>
                  {current.state === 'provisional' && (
                    <Badge variant="secondary">предварительно</Badge>
                  )}
                  {current.isMeeting && <Badge variant="secondary">созвон</Badge>}
                </div>
                <p className="text-muted-foreground text-sm leading-relaxed">{current.summary}</p>
              </div>
            </>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Недавние блоки</CardTitle>
        </CardHeader>
        <CardContent>
          {recent.length === 0 ? (
            <p className="text-muted-foreground text-sm">Ничего не найдено</p>
          ) : (
            <ul className="divide-y">
              {recent.map((b) => (
                <li key={b.id} className="flex items-center gap-3 py-2.5 first:pt-0 last:pb-0">
                  <span className="text-muted-foreground w-[6.5rem] shrink-0 text-xs tabular-nums">
                    {b.start}–{b.end}
                  </span>
                  <span
                    aria-hidden
                    className="size-2 shrink-0 rounded-full"
                    style={{ backgroundColor: CATEGORIES[b.category].color }}
                  />
                  <span className="min-w-0 flex-1 truncate text-sm">{b.title}</span>
                  <span className="text-muted-foreground hidden max-w-28 truncate text-xs sm:block">
                    {b.app}
                  </span>
                  <span className="text-muted-foreground w-16 shrink-0 text-right text-xs tabular-nums">
                    {fmtDur(b.minutes)}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </CardContent>
      </Card>
    </div>
  )
}

export default PageFocus
