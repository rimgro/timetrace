import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import type { FocusSession } from '@/lib/data'
import { cn } from '@/lib/utils'

const DURATIONS = [25, 50, 90]

function fmtClock(sec: number): string {
  const m = Math.floor(sec / 60)
  const s = sec % 60
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}

/** Focus session and screen recording, pinned to the bottom of the sidebar. */
export default function SidebarFocus({
  session,
  intention,
  onIntentionChange,
  onStart,
  onStop,
  onToggleSession,
  recordingPaused,
  onToggleRecording,
}: {
  session: FocusSession | null
  intention: string
  onIntentionChange: (v: string) => void
  onStart: (plannedMin: number) => void
  onStop: () => void
  onToggleSession: () => void
  recordingPaused: boolean
  onToggleRecording: () => void
}) {
  const [plannedMin, setPlannedMin] = useState(50)
  const plannedSec = (session?.plannedMin ?? plannedMin) * 60
  const pct = session ? Math.min(100, Math.round((session.elapsedSec / plannedSec) * 100)) : 0
  const over = session ? session.elapsedSec > plannedSec : false

  return (
    <section aria-label="Фокус и запись" className="grid gap-4">
      <div className="grid gap-3">
        <p className="text-sm font-medium">Фокус</p>

        {session ? (
          <>
            <p className="truncate text-sm" title={session.intention}>
              {session.intention}
            </p>
            <div className="flex items-baseline justify-between gap-2 tabular-nums">
              <span className="text-sm font-medium" aria-label="Прошло времени фокуса">
                {over ? '+' : ''}
                {fmtClock(session.elapsedSec)}
              </span>
              <span className="text-muted-foreground text-xs">
                из {fmtClock(plannedSec)}
                {!session.running && ' · пауза'}
              </span>
            </div>
            <div
              className="bg-muted h-1 overflow-hidden rounded-full"
              role="progressbar"
              aria-valuenow={pct}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-label="Прогресс фокус-сессии"
            >
              <div
                className={cn('h-full rounded-full', over ? 'bg-red-500' : 'bg-foreground/70')}
                style={{ width: `${pct}%` }}
              />
            </div>
            <div className="grid grid-cols-2 gap-2">
              <Button variant="outline" size="sm" onClick={onToggleSession}>
                {session.running ? 'Пауза' : 'Продолжить'}
              </Button>
              <Button variant="ghost" size="sm" onClick={onStop}>
                Завершить
              </Button>
            </div>
          </>
        ) : (
          <>
            <Textarea
              rows={2}
              className="min-h-12 resize-none bg-background px-2.5 py-1.5 text-[13px] leading-[18px] shadow-none"
              value={intention}
              onChange={(e) => onIntentionChange(e.target.value)}
              placeholder="Цель сессии"
              aria-label="Цель фокус-сессии"
            />
            <div className="flex gap-1" role="group" aria-label="Длительность сессии">
              {DURATIONS.map((m) => (
                <button
                  key={m}
                  type="button"
                  aria-pressed={plannedMin === m}
                  onClick={() => setPlannedMin(m)}
                  className={cn(
                    'flex-1 cursor-pointer rounded-md py-1.5 text-xs tabular-nums transition-colors',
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
              Начать фокус
            </Button>
          </>
        )}
      </div>

      <div className="grid gap-3 border-t pt-4">
        <span className="text-muted-foreground flex items-center gap-2 text-sm">
          <span
            className={cn('size-2 rounded-full', recordingPaused ? 'bg-zinc-400' : 'bg-emerald-500')}
            aria-hidden
          />
          {recordingPaused ? 'Запись на паузе' : 'Запись идёт'}
        </span>
        <Button variant="outline" size="sm" onClick={onToggleRecording}>
          {recordingPaused ? 'Продолжить запись' : 'Пауза записи'}
        </Button>
      </div>
    </section>
  )
}
