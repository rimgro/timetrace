import { useState } from 'react'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { MONTHS, TODAY, dayAt, offsetOf } from '@/lib/dates'
import { cn } from '@/lib/utils'

export function DayCalendar({ offset, onPick, hasData }: {
  offset: number
  onPick: (offset: number) => void
  hasData: (offset: number) => boolean
}) {
  const [cursor, setCursor] = useState(() => dayAt(offset))
  const year = cursor.getFullYear(), month = cursor.getMonth()
  const lead = (new Date(year, month, 1).getDay() + 6) % 7
  const length = new Date(year, month + 1, 0).getDate()
  const shift = (by: number) => setCursor(new Date(year, month + by, 1))

  return (
    <div className="grid w-64 gap-2">
      <div className="flex items-center justify-between">
        <Button variant="ghost" size="icon-sm" aria-label="Предыдущий месяц" onClick={() => shift(-1)}>
          <ChevronLeft />
        </Button>
        <p aria-live="polite" className="text-sm font-semibold">{MONTHS[month]} {year}</p>
        <Button variant="ghost" size="icon-sm" aria-label="Следующий месяц" onClick={() => shift(1)}
          disabled={new Date(year, month + 1, 1) > TODAY}>
          <ChevronRight />
        </Button>
      </div>
      <div className="grid grid-cols-7 gap-1">
        {['Пн', 'Вт', 'Ср', 'Чт', 'Пт', 'Сб', 'Вс'].map((day) => (
          <span key={day} className="text-muted-foreground text-center text-xs">{day}</span>
        ))}
        {Array.from({ length: lead }, (_, i) => <span key={-i - 1} />)}
        {Array.from({ length }, (_, i) => {
          const date = new Date(year, month, i + 1)
          const off = offsetOf(date)
          const selected = off === offset
          return (
            <button type="button" key={i} disabled={off > 0}
              aria-pressed={selected} aria-current={off === 0 ? 'date' : undefined}
              aria-label={date.toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', year: 'numeric' })}
              onClick={() => onPick(off)}
              className={cn(
                'relative h-8 cursor-pointer rounded-md text-[13px] tabular-nums disabled:cursor-default disabled:opacity-35',
                selected ? 'bg-primary text-primary-foreground' : 'enabled:hover:bg-accent',
              )}
            >
              {i + 1}
              {hasData(off) && <span aria-hidden className="absolute bottom-0.5 left-1/2 size-[3px] -translate-x-1/2 rounded-full bg-current" />}
            </button>
          )
        })}
      </div>
      <Button variant="ghost" size="sm" onClick={() => onPick(0)}>Сегодня</Button>
    </div>
  )
}
