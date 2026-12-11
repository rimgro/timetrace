import { useMemo, useState } from 'react'
import { ArrowRight, RotateCcw } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { Slider } from '@/components/ui/slider'
import { Switch } from '@/components/ui/switch'
import { WINDOW_VISITS, fmtDur, type WindowVisit } from '@/lib/data'
import { cn } from '@/lib/utils'

/**
 * «Отвлечения»: скачки между окнами/приложениями. В бою считается из кадров
 * (app+window соседних frame'ов), здесь — демо-визиты из lib/data.ts.
 * Пороги ниже — то, что в проде ляжет в конфиг (attention.*) и будет
 * пересчитывать классификацию на лету.
 */

const ALL_APPS = [...new Set(WINDOW_VISITS.map((v) => v.app))]

function fmtTime(min: number): string {
  const h = Math.floor(min / 60)
  const m = Math.floor(min % 60)
  const s = Math.floor((min % 1) * 60)
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}

function fmtDwell(sec: number): string {
  if (sec < 60) return `${sec} с`
  return fmtDur(Math.round(sec / 60))
}

/** Merge consecutive visits to the same app (frames can flicker). */
function merged(visits: WindowVisit[]): WindowVisit[] {
  const out: WindowVisit[] = []
  for (const v of visits) {
    const last = out[out.length - 1]
    if (last && last.app === v.app) last.dwellSec += v.dwellSec
    else out.push({ ...v })
  }
  return out
}

interface Chain {
  from: WindowVisit
  via: WindowVisit
  back: WindowVisit
}

export default function PageAttention({ query }: { query: string }) {
  const [shortSec, setShortSec] = useState(45)
  const [returnSec, setReturnSec] = useState(180)
  const [alertPerHour, setAlertPerHour] = useState(20)
  const [ignored, setIgnored] = useState<Set<string>>(new Set())
  const [showOnlyJumps, setShowOnlyJumps] = useState(false)

  const data = useMemo(() => {
    const q = query.trim().toLowerCase()
    const filtered = q
      ? WINDOW_VISITS.filter((v) => `${v.app} ${v.window}`.toLowerCase().includes(q))
      : WINDOW_VISITS
    const seq = merged(filtered.filter((v) => !ignored.has(v.app)))
    const switches = Math.max(0, seq.length - 1)

    const isShort = (v: WindowVisit, i: number) => i < seq.length - 1 && v.dwellSec <= shortSec
    const shortVisits = seq.filter((v, i) => isShort(v, i))
    const shortMinutes = seq.filter((v, i) => isShort(v, i)).reduce((s, v) => s + v.dwellSec, 0) / 60

    const chains: Chain[] = []
    for (let i = 0; i + 2 < seq.length; i++) {
      if (seq[i + 2].app === seq[i].app && seq[i + 1].dwellSec <= returnSec) {
        chains.push({ from: seq[i], via: seq[i + 1], back: seq[i + 2] })
      }
    }

    const perHour = new Map<number, number>()
    for (let i = 1; i < seq.length; i++) {
      const h = Math.floor(seq[i].min / 60)
      perHour.set(h, (perHour.get(h) ?? 0) + 1)
    }
    const hours = [...perHour.keys()].sort((a, b) => a - b)
    const peakPerHour = Math.max(0, ...perHour.values())
    const hoursOver = hours.filter((h) => (perHour.get(h) ?? 0) > alertPerHour).length

    // Кластеры скачков: >=4 переключений в окне 10 минут.
    const clusters: { start: WindowVisit; end: WindowVisit; count: number }[] = []
    let i = 0
    while (i < seq.length) {
      let j = i
      while (j + 1 < seq.length && seq[j + 1].min - seq[i].min <= 10) j++
      if (j - i >= 4) {
        clusters.push({ start: seq[i], end: seq[j], count: j - i })
        i = j + 1
      } else i++
    }

    const dwells = seq.slice(0, -1).map((v) => v.dwellSec).sort((a, b) => a - b)
    const medianDwell = dwells.length ? dwells[Math.floor(dwells.length / 2)] : 0

    const buckets: { label: string; test: (s: number) => boolean }[] = [
      { label: '< 15 с', test: (s) => s < 15 },
      { label: '15–45 с', test: (s) => s >= 15 && s <= 45 },
      { label: '45 с – 2 мин', test: (s) => s > 45 && s <= 120 },
      { label: '2–5 мин', test: (s) => s > 120 && s <= 300 },
      { label: '5–15 мин', test: (s) => s > 300 && s <= 900 },
      { label: '> 15 мин', test: (s) => s > 900 },
    ]
    const bucketCounts = buckets.map((b) => ({ label: b.label, n: dwells.filter((s) => b.test(s)).length }))
    const bucketMax = Math.max(1, ...bucketCounts.map((b) => b.n))

    return { seq, switches, shortVisits, shortMinutes, chains, perHour, hours, peakPerHour, hoursOver, clusters, medianDwell, bucketCounts, bucketMax }
  }, [query, shortSec, returnSec, alertPerHour, ignored])

  const dayStart = Math.floor((data.seq[0]?.min ?? 9 * 60) / 60) * 60
  const dayEnd = Math.ceil((data.seq[data.seq.length - 1]?.min ?? 18 * 60) / 60) * 60
  const span = Math.max(1, dayEnd - dayStart)
  const hourMax = Math.max(alertPerHour, data.peakPerHour, 1)
  const jumpSet = new Set(data.chains.map((c) => c.via))
  const listedVisits = showOnlyJumps ? data.seq.filter((v, i) => data.shortVisits.includes(v) || jumpSet.has(v)) : data.seq

  const toggleIgnored = (app: string) =>
    setIgnored((prev) => {
      const next = new Set(prev)
      if (next.has(app)) next.delete(app)
      else next.add(app)
      return next
    })

  const kpis = [
    { label: 'Переключений окон', value: String(data.switches) },
    { label: 'Пик за час', value: `${data.peakPerHour}` },
    { label: 'Часов выше порога', value: `${data.hoursOver}` },
    { label: 'Коротких визитов', value: String(data.shortVisits.length) },
    { label: 'Возвратов A→B→A', value: String(data.chains.length) },
    { label: 'Медианная длительность визита', value: fmtDwell(data.medianDwell) },
  ]

  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Отвлечения</h1>
        <p className="text-muted-foreground mt-1 max-w-prose text-sm leading-relaxed">
          Переключения между окнами и приложениями по кадрам экрана. Карточки журнала здесь не считаются.
        </p>
      </div>

      <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
        {kpis.map((k) => (
          <Card key={k.label}>
            <CardContent className="px-3 pt-3 pb-3">
              <p className="text-muted-foreground text-[11px] leading-tight">{k.label}</p>
              <p className="mt-1 text-lg font-semibold tabular-nums">{k.value}</p>
            </CardContent>
          </Card>
        ))}
      </div>

      <Card>
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="text-sm">
            Переключения по часам
            <span className="text-muted-foreground ml-2 text-xs font-normal">
              порог тревоги {alertPerHour}/ч
            </span>
          </CardTitle>
        </CardHeader>
        <CardContent className="px-4 pb-4">
          <div className="relative">
            <div className="flex h-36 items-end gap-1.5" role="img" aria-label="Столбцы переключений по часам">
              {data.hours.map((h) => {
                const n = data.perHour.get(h) ?? 0
                return (
                  <div key={h} className="flex min-w-0 flex-1 flex-col items-center gap-1" title={`${String(h).padStart(2, '0')}:00, ${n} переключений`}>
                    <span className="text-[11px] tabular-nums">{n}</span>
                    <span
                      className={cn('w-full rounded-t-sm', n > alertPerHour ? 'bg-red-500/70' : 'bg-foreground/50')}
                      style={{ height: `${Math.max(3, (n / hourMax) * 110)}px` }}
                    />
                  </div>
                )
              })}
            </div>
            <div
              aria-hidden
              className="border-t-2 border-dashed border-red-500/70"
              style={{ position: 'absolute', left: 0, right: 0, bottom: `${(alertPerHour / hourMax) * 128 + 18}px` }}
            />
          </div>
          <div className="mt-1 flex gap-1.5">
            {data.hours.map((h) => (
              <span key={h} className="text-muted-foreground flex-1 text-center text-[10px] tabular-nums">
                {String(h).padStart(2, '0')}
              </span>
            ))}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="text-sm">
            Лента скачков
          </CardTitle>
        </CardHeader>
        <CardContent className="px-4 pb-4">
          <div className="relative h-16" role="img" aria-label="Точки визитов по времени дня">
            <span aria-hidden className="bg-border absolute inset-x-0 top-1/2 h-px" />
            {data.seq.map((v, i) => {
              const hot = data.shortVisits.includes(v) || jumpSet.has(v)
              return (
                <span
                  key={`${v.min}-${i}`}
                  title={`${fmtTime(v.min)} · ${v.app} «${v.window}», ${fmtDwell(v.dwellSec)}`}
                  className={cn(
                    'absolute top-1/2 size-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full ring-2 ring-background',
                    hot ? 'bg-red-500' : 'bg-foreground/40',
                  )}
                  style={{ left: `${((v.min - dayStart) / span) * 100}%` }}
                />
              )
            })}
          </div>
          <div className="text-muted-foreground relative h-4 text-[10px] tabular-nums" aria-hidden>
            {data.hours.map((h) => (
              <span key={h} className="absolute -translate-x-1/2" style={{ left: `${((h * 60 - dayStart) / span) * 100}%` }}>
                {String(h).padStart(2, '0')}
              </span>
            ))}
          </div>

          <h3 className="mt-4 mb-2 text-sm font-medium">Распределение длительности визитов</h3>
          <div className="space-y-1.5">
            {data.bucketCounts.map((b) => (
              <div key={b.label} className="flex items-center gap-3">
                <span className="text-muted-foreground w-24 shrink-0 text-right text-xs tabular-nums">{b.label}</span>
                <span className="bg-muted h-2 min-w-0 flex-1 overflow-hidden rounded-full">
                  <span className="bg-foreground/60 block h-full rounded-full" style={{ width: `${(b.n / data.bucketMax) * 100}%` }} />
                </span>
                <span className="w-8 shrink-0 text-xs tabular-nums">{b.n}</span>
              </div>
            ))}
          </div>
        </CardContent>
      </Card>

      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader className="px-4 pt-4 pb-2">
            <CardTitle className="flex items-center gap-2 text-sm">
              <RotateCcw className="size-4 text-muted-foreground" aria-hidden />
              Цепочки A → B → A
              <span className="text-muted-foreground ml-auto text-xs font-normal tabular-nums">{data.chains.length}</span>
            </CardTitle>
          </CardHeader>
          <CardContent className="px-4 pb-4">
            {data.chains.length === 0 ? (
              <p className="text-muted-foreground text-sm">Возвратов в пределах порога не найдено.</p>
            ) : (
              <ul className="space-y-2">
                {data.chains.map((c, i) => (
                  <li key={i} className="text-sm">
                    <span className="text-muted-foreground text-xs tabular-nums">{fmtTime(c.via.min)}</span>{' '}
                    <span className="font-medium">{c.from.app}</span>{' '}
                    <ArrowRight className="text-muted-foreground inline size-3.5" aria-hidden />{' '}
                    <span className="text-red-600 dark:text-red-300">{c.via.app}</span>{' '}
                    <span className="text-muted-foreground tabular-nums">({fmtDwell(c.via.dwellSec)})</span>{' '}
                    <ArrowRight className="text-muted-foreground inline size-3.5" aria-hidden />{' '}
                    <span className="font-medium">{c.back.app}</span>
                    <span className="text-muted-foreground block truncate text-xs">
                      {c.via.window}
                    </span>
                  </li>
                ))}
              </ul>
            )}
            {data.clusters.length > 0 && (
              <div className="mt-4 border-t pt-3">
                <p className="mb-1.5 text-sm font-medium">Кластеры скачков (≥4 за 10 мин)</p>
                {data.clusters.map((cl, i) => (
                  <p key={i} className="text-muted-foreground text-[13px] tabular-nums">
                    {fmtTime(cl.start.min)}–{fmtTime(cl.end.min)} · {cl.count} переключений · {cl.start.app} → … → {cl.end.app}
                  </p>
                ))}
              </div>
            )}
            <p className="text-muted-foreground mt-3 border-t pt-3 text-[13px]">
              Коротких визитов (≤ {shortSec} с): {data.shortVisits.length} · суммарно {fmtDur(Math.round(data.shortMinutes))} за день.
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="px-4 pt-4 pb-2">
            <CardTitle className="text-sm">Что считать отвлечением</CardTitle>
          </CardHeader>
          <CardContent className="space-y-5 px-4 pb-4">
            <div className="space-y-2">
              <div className="flex items-baseline justify-between gap-3">
                <Label htmlFor="att-short">Короткий визит короче</Label>
                <span className="text-sm font-medium tabular-nums">{fmtDwell(shortSec)}</span>
              </div>
              <Slider id="att-short" min={15} max={300} step={15} value={shortSec} onChange={(e) => setShortSec(Number(e.target.value))} />
              <p className="text-muted-foreground text-xs leading-snug">Заскочил глянуть и ушёл: визит не стал работой.</p>
            </div>

            <div className="space-y-2">
              <div className="flex items-baseline justify-between gap-3">
                <Label htmlFor="att-return">Возврат в то же окно в пределах</Label>
                <span className="text-sm font-medium tabular-nums">{fmtDwell(returnSec)}</span>
              </div>
              <Slider id="att-return" min={30} max={600} step={30} value={returnSec} onChange={(e) => setReturnSec(Number(e.target.value))} />
              <p className="text-muted-foreground text-xs leading-snug">A → B → A: сходил и вернулся. B был скачком, а не задачей.</p>
            </div>

            <div className="space-y-2">
              <div className="flex items-baseline justify-between gap-3">
                <Label htmlFor="att-alert">Тревога при переключениях за час больше</Label>
                <span className="text-sm font-medium tabular-nums">{alertPerHour}</span>
              </div>
              <Slider id="att-alert" min={5} max={60} step={5} value={alertPerHour} onChange={(e) => setAlertPerHour(Number(e.target.value))} />
            </div>

            <div className="space-y-2">
              <p className="text-sm font-medium">Не считать скачками</p>
              <div className="flex flex-wrap gap-1.5">
                {ALL_APPS.map((app) => (
                  <button
                    key={app}
                    type="button"
                    aria-pressed={ignored.has(app)}
                    onClick={() => toggleIgnored(app)}
                    className={cn(
                      'cursor-pointer rounded-full border px-2.5 py-1 text-xs transition-colors',
                      ignored.has(app)
                        ? 'bg-primary text-primary-foreground border-transparent'
                        : 'text-muted-foreground hover:bg-accent hover:text-foreground',
                    )}
                  >
                    {app}
                  </button>
                ))}
              </div>
              <p className="text-muted-foreground text-xs leading-snug">
                Например, мессенджеры при работе с командой: это часть работы, а не отвлечение.
              </p>
            </div>

            <div className="flex items-center justify-between gap-4 border-t pt-3">
              <Label htmlFor="att-only-jumps">Показать только скачки в ленте ниже</Label>
              <Switch id="att-only-jumps" checked={showOnlyJumps} onCheckedChange={setShowOnlyJumps} />
            </div>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader className="px-4 pt-4 pb-2">
          <CardTitle className="text-sm">Визиты</CardTitle>
        </CardHeader>
        <CardContent className="px-4 pb-4">
          <ul className="divide-y">
            {listedVisits.map((v, i) => {
              const hot = data.shortVisits.includes(v) || jumpSet.has(v)
              return (
                <li key={`${v.min}-${i}`} className="flex items-center gap-3 py-2">
                  <span className="text-muted-foreground w-[4.5rem] shrink-0 text-xs tabular-nums">{fmtTime(v.min)}</span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-sm">
                      {v.app} <span className="text-muted-foreground">· {v.window}</span>
                    </span>
                  </span>
                  {hot && (
                    <Badge className="shrink-0 border-transparent bg-red-500/15 text-red-600 dark:text-red-300">скачок</Badge>
                  )}
                  <span className="text-muted-foreground w-16 shrink-0 text-right text-xs tabular-nums">{fmtDwell(v.dwellSec)}</span>
                </li>
              )
            })}
          </ul>
          <p className="text-muted-foreground mt-3 border-t pt-3 text-xs leading-relaxed">
            Визиты короче интервала между кадрами не видны: это граница метода.
          </p>
        </CardContent>
      </Card>
    </div>
  )
}
