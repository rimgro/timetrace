import { useState } from 'react'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { MONTHS, TODAY, dayAt, offsetOf } from '@/lib/dates'
import { cn } from '@/lib/utils'

export function DayCalendar({ offset, onPick }: { offset: number; onPick: (offset: number) => void }) {
  const selected = dayAt(offset)
  const [cursor, setCursor] = useState({ year: selected.getFullYear(), month: selected.getMonth() })

  const daysInMonth = new Date(cursor.year, cursor.month + 1, 0).getDate()
  const lead = (new Date(cursor.year, cursor.month, 1).getDay() + 6) % 7
  const cells: (number | null)[] = [
    ...Array.from({ length: lead }, () => null),
    ...Array.from({ length: daysInMonth }, (_, i) => i + 1),
  ]

  const canGoForward =
    cursor.year < TODAY.getFullYear() || (cursor.year === TODAY.getFullYear() && cursor.month < TODAY.getMonth())

  const shiftMonth = (by: number) =>
    setCursor((c) => {
      const next = new Date(c.year, c.month + by, 1)
      return { year: next.getFullYear(), month: next.getMonth() }
    })

  return (
    <div className="grid w-64 gap-3">
      <div className="flex items-center justify-between">
        <Button variant="ghost" size="icon-sm" aria-label="Предыдущий месяц" onClick={() => shiftMonth(-1)}>
          <ChevronLeft />
        </Button>
        <p className="text-sm font-medium">
          {MONTHS[cursor.month]} {cursor.year}
        </p>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Следующий месяц"
          onClick={() => shiftMonth(1)}
          disabled={!canGoForward}
        >
          <ChevronRight />
        </Button>
      </div>

      <div className="grid grid-cols-7 gap-1">
        {cells.map((day, i) => {
          if (day === null) return <span key={`pad-${i}`} />
          const date = new Date(cursor.year, cursor.month, day)
          const off = offsetOf(date)
          const future = off > 0
          const isSelected = off === offset
          return (
            <button
              key={day}
              type="button"
              disabled={future}
              aria-pressed={isSelected}
              aria-label={date.toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', year: 'numeric' })}
              onClick={() => onPick(off)}
              className={cn(
                'flex h-8 cursor-pointer items-center justify-center rounded-md text-xs tabular-nums transition-colors',
                isSelected
                  ? 'bg-primary text-primary-foreground'
                  : 'hover:bg-accent',
                off === 0 && !isSelected && 'font-semibold',
                future && 'cursor-default opacity-35 hover:bg-transparent',
              )}
            >
              {day}
            </button>
          )
        })}
      </div>
    </div>
  )
}
