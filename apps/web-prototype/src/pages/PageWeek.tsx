import { useState } from 'react'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { CATEGORIES, fmtDur, type CategoryId } from '@/lib/data'
import { cn } from '@/lib/utils'
import fixture from '../../../desktop/fixtures/demo-snapshot.json'

const dash: any = (fixture as any).dashboard ?? {}

interface WeekDay {
  day: string
  activeMinutes: number
  distractionMinutes: number
  cards: number
}

interface CategoryTotal {
  id: string
  name: string
  color: string
  minutes: number
}

interface AppTotal {
  app: string
  minutes: number
}

const days: WeekDay[] = (dash.days ?? []).map((d: any) => ({
  day: d.day as string,
  activeMinutes: (d.activeMinutes ?? 0) as number,
  distractionMinutes: (d.distractionMinutes ?? 0) as number,
  cards: (d.cards ?? 0) as number,
}))

const categories: CategoryTotal[] = (dash.byCategory ?? [])
  .map((c: any) => {
    const known = CATEGORIES[c.id as CategoryId]
    return {
      id: c.id as string,
      name: known?.name ?? (c.name as string),
      color: known?.color ?? (c.color as string) ?? CATEGORIES.work.color,
      minutes: (c.minutes ?? 0) as number,
    }
  })
  .sort((a: CategoryTotal, b: CategoryTotal) => b.minutes - a.minutes)

const apps: AppTotal[] = (dash.byApp ?? []).map((a: any) => ({
  app: a.app as string,
  minutes: (a.minutes ?? 0) as number,
}))

const heatmap: number[][] = dash.heatmap ?? []

const WEEKDAYS = ['Вс', 'Пн', 'Вт', 'Ср', 'Чт', 'Пт', 'Сб']

function weekdayShort(day: string): string {
  const d = new Date(`${day}T00:00:00Z`)
  return Number.isNaN(d.getTime()) ? day : WEEKDAYS[d.getUTCDay()]
}

function dayShort(day: string): string {
  return day.length >= 10 ? `${weekdayShort(day)} ${day.slice(8, 10)}.${day.slice(5, 7)}` : weekdayShort(day)
}

const HEAT_COLOR = CATEGORIES.work.color
const HEAT_COLUMNS = '3.5rem repeat(24, minmax(0, 1fr))'

export default function PageWeek({ query }: { query: string }) {
  const q = query.trim().toLowerCase()
  const [selectedDay, setSelectedDay] = useState<string | null>(() => days[days.length - 1]?.day ?? null)
  const selected = days.find((d) => d.day === selectedDay) ?? null
  // Глобальный поиск подсвечивает совпадения вместо того, чтобы молча игнорироваться.
  const matches = (s: string) => !q || s.toLowerCase().includes(q)
  const anyMatch = q !== '' && (categories.some((c) => matches(c.name)) || apps.some((a) => matches(a.app)))

  const maxDay = Math.max(1, ...days.map((d) => d.activeMinutes))
  const maxCategory = Math.max(1, ...categories.map((c) => c.minutes))
  const categoryTotal = categories.reduce((s, c) => s + c.minutes, 0)
  const maxApp = Math.max(1, ...apps.map((a) => a.minutes))
  const heatMax = Math.max(1, ...heatmap.flatMap((row) => row))

  return (
    <div className="flex flex-col gap-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Неделя</h1>
        <p className="text-muted-foreground mt-1 text-sm">
          {selected
            ? `${dayShort(selected.day)} · активно ${fmtDur(selected.activeMinutes)} · отвлечений ${fmtDur(selected.distractionMinutes)} · ${selected.cards} карточек`
            : null}
          {q && !anyMatch ? ' · по запросу «' + query.trim() + '» в категориях и приложениях пусто' : ''}
        </p>
      </div>
    <div className="grid gap-4 lg:grid-cols-12">
      <Card className="lg:col-span-7">
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="text-sm">Дни</CardTitle>
        </CardHeader>
        <CardContent className="px-3 pb-4">
          <div className="flex items-start gap-1 sm:gap-2">
            {days.map((day) => {
              const selected = day.day === selectedDay
              const ratio = day.activeMinutes / maxDay
              return (
                <button
                  key={day.day}
                  type="button"
                  onClick={() => setSelectedDay(day.day)}
                  aria-pressed={selected}
                  className={cn(
                    'flex flex-1 flex-col items-center gap-2 rounded-lg px-1 py-2 transition-colors',
                    selected ? 'bg-accent ring-1 ring-primary/70' : 'hover:bg-accent/70',
                  )}
                >
                  <span className="text-xs text-muted-foreground tabular-nums">{fmtDur(day.activeMinutes)}</span>
                  <span className="flex h-28 w-7 items-end overflow-hidden rounded-md bg-muted sm:w-9">
                    <span
                      className={cn('block w-full rounded-md', selected ? 'bg-primary' : 'bg-muted-foreground/40')}
                      style={{ height: `${Math.max(ratio * 100, day.activeMinutes > 0 ? 4 : 2)}%` }}
                    />
                  </span>
                  <span className={cn('text-xs', selected ? 'font-medium text-foreground' : 'text-muted-foreground')}>
                    {weekdayShort(day.day)}
                  </span>
                </button>
              )
            })}
          </div>
        </CardContent>
      </Card>

      <Card className="lg:col-span-5">
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="text-sm">Категории</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3 px-4 pb-4">
          {categories.map((cat) => (
            <div key={cat.id} className={cn('flex items-center gap-3', q && !matches(cat.name) && 'opacity-35')}>
              <span className="size-2 shrink-0 rounded-full" style={{ background: cat.color }} />
              <span className="w-24 shrink-0 truncate text-[13px]">{cat.name}</span>
              <span className="h-1.5 min-w-0 flex-1 overflow-hidden rounded-full bg-muted">
                <span
                  className="block h-full rounded-full"
                  style={{ width: `${(cat.minutes / maxCategory) * 100}%`, background: cat.color }}
                />
              </span>
              <span className="w-24 shrink-0 text-right text-xs text-muted-foreground tabular-nums">
                {fmtDur(cat.minutes)}
              </span>
              <span className="w-9 shrink-0 text-right text-xs text-muted-foreground tabular-nums">
                {categoryTotal > 0 ? Math.round((cat.minutes / categoryTotal) * 100) : 0}%
              </span>
            </div>
          ))}
        </CardContent>
      </Card>

      <Card className="lg:col-span-5">
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="text-sm">Приложения</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3 px-4 pb-4">
          {apps.map((app) => (
            <div key={app.app} className={cn('flex items-center gap-3', q && !matches(app.app) && 'opacity-35')}>
              <span className="w-24 shrink-0 truncate text-[13px]">{app.app}</span>
              <span className="h-1.5 min-w-0 flex-1 overflow-hidden rounded-full bg-muted">
                <span
                  className="block h-full rounded-full bg-foreground/60"
                  style={{ width: `${(app.minutes / maxApp) * 100}%` }}
                />
              </span>
              <span className="w-24 shrink-0 text-right text-xs text-muted-foreground tabular-nums">
                {fmtDur(app.minutes)}
              </span>
            </div>
          ))}
        </CardContent>
      </Card>

      <Card className="lg:col-span-7">
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="text-sm">Часы недели</CardTitle>
        </CardHeader>
        <CardContent className="px-4 pb-4">
          <div className="overflow-x-auto">
            <div className="min-w-[560px]">
              <div className="grid items-center gap-1 pb-1.5" style={{ gridTemplateColumns: HEAT_COLUMNS }}>
                <span />
                {Array.from({ length: 24 }, (_, h) => (
                  <span key={h} className="text-center text-[10px] text-muted-foreground tabular-nums">
                    {h % 3 === 0 ? String(h).padStart(2, '0') : ''}
                  </span>
                ))}
              </div>
              <div className="space-y-1">
                {heatmap.map((row, i) => {
                  const day = days[i]
                  return (
                    <div key={day?.day ?? i} className="grid items-center gap-1" style={{ gridTemplateColumns: HEAT_COLUMNS }}>
                      <span className="text-[11px] text-muted-foreground tabular-nums">
                        {day ? dayShort(day.day) : ''}
                      </span>
                      {Array.from({ length: 24 }, (_, h) => {
                        const value = row[h] ?? 0
                        return (
                          <span
                            key={h}
                            title={day ? `${dayShort(day.day)} ${String(h).padStart(2, '0')}:00, ${fmtDur(value)}` : undefined}
                            className={cn('h-3.5 rounded-[3px]', value === 0 && 'bg-muted')}
                            style={
                              value > 0
                                ? {
                                    background: `color-mix(in srgb, ${HEAT_COLOR} ${Math.round(12 + (value / heatMax) * 78)}%, transparent)`,
                                  }
                                : undefined
                            }
                          />
                        )
                      })}
                    </div>
                  )
                })}
              </div>
            </div>
          </div>
          <div className="flex items-center justify-end gap-2 pt-3 text-[11px] text-muted-foreground tabular-nums">
            <span>{fmtDur(0)}</span>
            <span
              className="h-1.5 w-24 rounded-full"
              style={{ background: `linear-gradient(90deg, var(--muted), ${HEAT_COLOR})` }}
            />
            <span>{fmtDur(heatMax)}</span>
          </div>
        </CardContent>
      </Card>
    </div>
    </div>
  )
}
