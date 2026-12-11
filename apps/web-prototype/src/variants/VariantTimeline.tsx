import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import {
  ChevronLeft,
  ChevronRight,
  Crosshair,
  Lock,
  LockOpen,
  Maximize,
  Minus,
  PanelRight,
  Plus,
  Video,
  X,
} from 'lucide-react'
import { DayCalendar } from '@/components/DayCalendar'
import { Inspector } from '@/components/shared'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  BLOCKS,
  CATEGORIES,
  DAY_END,
  DAY_START,
  NOW_MIN,
  fmtDur,
  type Block,
  type VariantProps,
} from '@/lib/data'
import { dayLabel } from '@/lib/dates'
import { cn } from '@/lib/utils'

// Day calendar on a free canvas instead of a native scroll column: drag to pan,
// wheel to zoom around the cursor, arrows and PageUp/PageDown to pan from the
// keyboard. Width always fits; zoom changes the vertical scale only. Below
// 0.75 px/min neighbouring same-category blocks merge; above 1.7 the 15-minute
// cards inside blocks are visible.

const GUTTER = 56
const PAD = 72
const NOW_COLOR = '#e5484d'
const MIN_SCALE = 0.35
const MAX_SCALE = 4.5
const PAN_STEP = 80
const DRAG_THRESHOLD = 4

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v))
const fmtClock = (min: number) => `${String(Math.floor(min / 60)).padStart(2, '0')}:${String(min % 60).padStart(2, '0')}`

interface InstantEvent {
  min: number
  kind: 'lock' | 'unlock' | 'meeting'
  label: string
}

const INSTANT_EVENTS: InstantEvent[] = [
  { min: 9 * 60, kind: 'unlock', label: 'Разблокировка экрана' },
  { min: 10 * 60 + 5, kind: 'lock', label: 'Экран заблокирован' },
  { min: 10 * 60 + 15, kind: 'unlock', label: 'Разблокировка экрана' },
  { min: 13 * 60, kind: 'lock', label: 'Экран заблокирован' },
  { min: 13 * 60 + 30, kind: 'unlock', label: 'Разблокировка экрана' },
  { min: 13 * 60 + 45, kind: 'meeting', label: 'Созвон начался' },
]

const LOCK_INTERVALS = [{ from: 10 * 60 + 5, to: 10 * 60 + 15 }]

function dayBlocks(offset: number): Block[] {
  if (offset === 0) return BLOCKS
  if (offset === -1) return BLOCKS.filter((b) => b.id !== 'c20').slice(0, -1)
  if (offset === -2) return BLOCKS.slice(0, 6)
  return []
}

function groupForOverview(blocks: Block[]): Block[] {
  const out: Block[] = []
  for (const b of blocks) {
    const last = out[out.length - 1]
    if (last && last.category === b.category && b.category !== 'idle' && b.startMin - last.endMin <= 15) {
      if (b.minutes > (last.endMin - last.startMin) / 2) last.title = b.title
      last.cards = [...last.cards, ...b.cards]
      last.facts = [...last.facts, ...b.facts.filter((f) => !last.facts.includes(f))]
      last.end = b.end
      last.endMin = b.endMin
      last.minutes = last.endMin - last.startMin
      if (b.state === 'provisional') last.state = 'provisional'
    } else {
      out.push({ ...b, cards: [...b.cards], facts: [...b.facts] })
    }
  }
  return out
}

interface Laid {
  block: Block
  y: number
  h: number
}

interface Layout {
  laid: Laid[]
  totalH: number
  yAt: (min: number) => number
}

function computeLayout(blocks: Block[], scale: number): Layout {
  const minH = clamp(38 * Math.sqrt(scale / 1.15), 26, 110)
  const laid: Laid[] = []
  let offset = 0
  for (const block of blocks) {
    const propH = Math.max(0, block.endMin - block.startMin) * scale
    const h = Math.max(propH, minH)
    laid.push({ block, y: (block.startMin - DAY_START) * scale + offset, h })
    offset += h - propH
  }
  const offsetAt = (min: number) => {
    let acc = 0
    for (const l of laid) {
      const b = l.block
      const extra = l.h - Math.max(0, b.endMin - b.startMin) * scale
      if (min <= b.startMin) return acc
      if (min < b.endMin) return acc + (extra * (min - b.startMin)) / Math.max(1, b.endMin - b.startMin)
      acc += extra
    }
    return acc
  }
  const yAt = (min: number) => (min - DAY_START) * scale + offsetAt(min)
  const last = laid[laid.length - 1]
  return { laid, totalH: Math.max((DAY_END - DAY_START) * scale + offset, last ? last.y + last.h : 0) + 24, yAt }
}

interface View {
  scale: number
  offsetY: number
}

const fitScale = (viewH: number) => clamp((viewH - 2 * PAD) / (DAY_END - DAY_START), MIN_SCALE, 2.2)
const blocksFor = (dayOff: number, scale: number) =>
  scale < 0.75 ? groupForOverview(dayBlocks(dayOff)) : dayBlocks(dayOff)
const maxOffsetFor = (totalH: number, viewH: number) => Math.max(0, totalH + PAD - viewH)

/** View that puts the given minute in the middle of the viewport. */
function viewAt(min: number, scale: number, dayOff: number, viewH: number): View {
  const l = computeLayout(blocksFor(dayOff, scale), scale)
  return { scale, offsetY: clamp(l.yAt(min) + PAD - viewH / 2, 0, maxOffsetFor(l.totalH, viewH)) }
}

/** Zoom keeping the content under `anchorY` (px from the viewport top) in place. */
function zoomed(v: View, factor: number, anchorY: number, dayOff: number, viewH: number): View {
  const scale = clamp(v.scale * factor, MIN_SCALE, MAX_SCALE)
  if (scale === v.scale) return v
  const oldTotal = computeLayout(blocksFor(dayOff, v.scale), v.scale).totalH
  const next = computeLayout(blocksFor(dayOff, scale), scale)
  const ratio = oldTotal > 0 ? (v.offsetY + anchorY - PAD) / oldTotal : 0
  return {
    scale,
    offsetY: clamp(ratio * next.totalH + PAD - anchorY, 0, maxOffsetFor(next.totalH, viewH)),
  }
}

export default function VariantTimeline({ selectedId, onSelect, query }: VariantProps) {
  const viewportRef = useRef<HTMLDivElement>(null)
  const pillRef = useRef<HTMLDivElement>(null)
  const drag = useRef<{ id: number; y: number; start: number } | null>(null)
  const suppressClick = useRef(false)
  const [viewH, setViewH] = useState(800)
  const [view, setView] = useState<View>({ scale: 1.15, offsetY: 0 })
  const [dayOff, setDayOff] = useState(0)
  const [sidebarOpen, setSidebarOpen] = useState(true)
  const [calendarOpen, setCalendarOpen] = useState(false)
  const [dragging, setDragging] = useState(false)

  const { scale } = view
  const isToday = dayOff === 0

  const tokens = query.trim().toLowerCase().split(/\s+/).filter(Boolean)
  const matches = (b: Block) =>
    tokens.length === 0 ||
    tokens.every((t) => `${b.title} ${b.app} ${b.summary} ${CATEGORIES[b.category].name}`.toLowerCase().includes(t))

  const rawBlocks = useMemo(() => dayBlocks(dayOff), [dayOff])
  const blocks = useMemo(() => (scale < 0.75 ? groupForOverview(rawBlocks) : rawBlocks), [rawBlocks, scale])
  const layout = useMemo(() => computeLayout(blocks, scale), [blocks, scale])
  const { laid, totalH, yAt } = layout

  const maxOffset = maxOffsetFor(totalH, viewH)
  const pan = clamp(view.offsetY, 0, maxOffset)

  const eventsToday = isToday ? INSTANT_EVENTS : []
  const canvasEvents = eventsToday.filter(
    (e) => !LOCK_INTERVALS.some((iv) => e.min === iv.from || e.min === iv.to),
  )
  const selected = blocks.find((b) => b.id === selectedId || b.cards.some((c) => c.id === selectedId)) ?? null
  const anyMatch = blocks.some(matches)
  const showSidebar = sidebarOpen || selected !== null

  const viewRange = useMemo(() => {
    const top = pan - PAD
    const bottom = top + viewH
    const hit = laid.filter((l) => l.y + l.h > top && l.y < bottom)
    if (!hit.length) return null
    return { from: hit[0].block.start, to: hit[hit.length - 1].block.end }
  }, [laid, pan, viewH])

  useLayoutEffect(() => {
    const el = viewportRef.current
    if (!el) return
    const h = el.clientHeight
    setViewH(h)
    setView({ scale: fitScale(h), offsetY: 0 })
    const ro = new ResizeObserver(() => setViewH(el.clientHeight))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  const onWheel = (e: WheelEvent) => {
    e.preventDefault()
    const el = viewportRef.current
    if (!el) return
    const dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY
    const anchor = e.clientY - el.getBoundingClientRect().top
    setView((v) => zoomed(v, Math.exp(-dy * 0.0012), anchor, dayOff, viewH))
  }
  const wheelRef = useRef(onWheel)
  wheelRef.current = onWheel

  useEffect(() => {
    const el = viewportRef.current
    if (!el) return
    const handler = (e: WheelEvent) => wheelRef.current(e)
    el.addEventListener('wheel', handler, { passive: false })
    return () => el.removeEventListener('wheel', handler)
  }, [])

  useEffect(() => {
    if (!calendarOpen) return
    const onDown = (e: PointerEvent) => {
      if (!pillRef.current?.contains(e.target as Node)) setCalendarOpen(false)
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setCalendarOpen(false)
    }
    document.addEventListener('pointerdown', onDown)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('pointerdown', onDown)
      document.removeEventListener('keydown', onKey)
    }
  }, [calendarOpen])

  const panBy = (dy: number) => setView((v) => ({ ...v, offsetY: clamp(v.offsetY + dy, 0, maxOffset) }))
  const zoomAtCenter = (factor: number) => setView((v) => zoomed(v, factor, viewH / 2, dayOff, viewH))
  const fit = () => setView({ scale: fitScale(viewH), offsetY: 0 })

  const focusRange = (from: number, to: number) => {
    const target = clamp((viewH * 0.5) / Math.max(5, to - from), 0.7, MAX_SCALE)
    setView(viewAt((from + to) / 2, target, dayOff, viewH))
  }

  const focusSelectedOrNow = () => {
    if (selected) return focusRange(selected.startMin, selected.endMin)
    if (isToday) return setView(viewAt(NOW_MIN, clamp(scale, 1.15, MAX_SCALE), 0, viewH))
    fit()
  }

  const changeDay = (off: number) => {
    setDayOff(off)
    onSelect(null)
    setCalendarOpen(false)
    setView({ scale: fitScale(viewH), offsetY: 0 })
  }

  const onPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return
    suppressClick.current = false
    drag.current = { id: e.pointerId, y: e.clientY, start: pan }
  }

  const onPointerMove = (e: React.PointerEvent) => {
    const d = drag.current
    if (!d || d.id !== e.pointerId) return
    const dy = e.clientY - d.y
    if (!suppressClick.current) {
      if (Math.abs(dy) < DRAG_THRESHOLD) return
      suppressClick.current = true
      e.currentTarget.setPointerCapture(e.pointerId)
      setDragging(true)
    }
    setView((v) => ({ ...v, offsetY: clamp(d.start - dy, 0, maxOffset) }))
  }

  const endDrag = () => {
    drag.current = null
    setDragging(false)
  }

  const onClickCapture = (e: React.MouseEvent) => {
    if (!suppressClick.current) return
    suppressClick.current = false
    e.stopPropagation()
    e.preventDefault()
  }

  const onKeyDown = (e: React.KeyboardEvent) => {
    const target = e.target as HTMLElement | null
    if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return
    switch (e.key) {
      case 'f':
      case 'F':
      case 'а':
      case 'А':
        e.preventDefault()
        focusSelectedOrNow()
        break
      case '0':
        e.preventDefault()
        fit()
        break
      case '+':
      case '=':
        e.preventDefault()
        zoomAtCenter(1.25)
        break
      case '-':
      case '_':
        e.preventDefault()
        zoomAtCenter(0.8)
        break
      case 'ArrowUp':
        e.preventDefault()
        panBy(-PAN_STEP)
        break
      case 'ArrowDown':
        e.preventDefault()
        panBy(PAN_STEP)
        break
      case 'PageUp':
        e.preventDefault()
        panBy(-viewH * 0.8)
        break
      case 'PageDown':
        e.preventDefault()
        panBy(viewH * 0.8)
        break
    }
  }

  const dayStats = useMemo(() => {
    const active = rawBlocks.filter((b) => b.category !== 'idle').reduce((s, b) => s + (b.endMin - b.startMin), 0)
    const distraction = rawBlocks.filter((b) => b.category === 'distraction').reduce((s, b) => s + (b.endMin - b.startMin), 0)
    const lockedMin = isToday ? LOCK_INTERVALS.reduce((s, i) => s + (i.to - i.from), 0) : 0
    return { active, distraction, lockedMin }
  }, [rawBlocks, isToday])

  const neighborEvents = selected
    ? eventsToday.filter((e) => Math.abs(e.min - selected.startMin) <= 90 || Math.abs(e.min - selected.endMin) <= 90)
    : []

  const showCards = scale >= 1.7
  const showLabels = scale >= 1.5

  const hours = useMemo(() => {
    const list: number[] = []
    for (let h = Math.ceil(DAY_START / 60); h * 60 <= DAY_END; h++) list.push(h)
    return list
  }, [])

  const hasBlocks = blocks.length > 0

  return (
    <div className="flex h-full min-h-0">
      <div className="relative min-w-0 flex-1">
        <div
          ref={viewportRef}
          tabIndex={0}
          role="application"
          aria-label="Календарь дня"
          onKeyDown={onKeyDown}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={endDrag}
          onPointerCancel={endDrag}
          onClickCapture={onClickCapture}
          onClick={(e) => {
            if (!(e.target as HTMLElement).closest('button')) onSelect(null)
          }}
          className={cn(
            'absolute inset-0 touch-none overflow-hidden outline-none select-none',
            dragging ? 'cursor-grabbing' : 'cursor-grab',
          )}
        >
          {!hasBlocks || (query.trim() && !anyMatch) ? (
            <p className="text-muted-foreground absolute inset-x-0 top-1/2 -translate-y-1/2 text-center text-sm">
              {hasBlocks ? 'Ничего не найдено' : 'Записей нет'}
            </p>
          ) : (
            <div className="absolute inset-0 flex justify-center">
              <div
                className="relative w-full max-w-[880px] px-4"
                style={{ height: totalH, transform: `translate3d(0, ${PAD - pan}px, 0)` }}
              >
                {hours.map((h) => {
                  const y = yAt(h * 60)
                  return (
                    <div key={h} aria-hidden>
                      <span
                        className="text-muted-foreground absolute left-0 w-11 text-right text-xs tabular-nums"
                        style={{ top: y, transform: 'translateY(-50%)' }}
                      >
                        {String(h).padStart(2, '0')}:00
                      </span>
                      <span className="border-border/70 absolute right-0 border-t" style={{ left: GUTTER, top: y }} />
                    </div>
                  )
                })}

                {isToday &&
                  LOCK_INTERVALS.map((iv, i) => {
                    const top = yAt(iv.from)
                    const height = Math.max(6, yAt(iv.to) - top)
                    return (
                      <div
                        key={i}
                        aria-hidden
                        className="absolute right-4"
                        style={{ left: GUTTER + 12, top, height }}
                        title="Экран заблокирован"
                      >
                        <div
                          className="absolute inset-0 rounded"
                          style={{ backgroundImage: 'repeating-linear-gradient(45deg, rgb(229 72 77 / 0.16) 0 1px, transparent 1px 7px)' }}
                        />
                        {scale >= 0.9 && height >= 12 && (
                          <span className="text-muted-foreground relative flex h-full items-center justify-center gap-1 text-[11px] tabular-nums">
                            <Lock className="size-3" /> {fmtClock(iv.from)}–{fmtClock(iv.to)}
                          </span>
                        )}
                      </div>
                    )
                  })}

                {laid.map((l, i) => {
                  const gap = l.block.gapBeforeMin
                  if (i === 0 || gap < 3) return null
                  const inLock = isToday && LOCK_INTERVALS.some((iv) => l.block.startMin - gap >= iv.from && l.block.startMin <= iv.to)
                  if (inLock) return null
                  const gapTop = yAt(l.block.startMin - gap)
                  const gapH = l.y - gapTop
                  if (gapH < 10) return null
                  return (
                    <div
                      key={`gap-${l.block.id}`}
                      aria-hidden
                      className="absolute right-4"
                      style={{ left: GUTTER + 12, top: gapTop, height: gapH }}
                    >
                      <div
                        className="absolute inset-0 rounded opacity-60"
                        style={{ backgroundImage: 'repeating-linear-gradient(45deg, rgb(120 120 130 / 0.13) 0 1px, transparent 1px 7px)' }}
                      />
                      {showCards && gap >= 8 && (
                        <span className="text-muted-foreground relative flex h-full items-center justify-center text-[11px] tabular-nums">
                          пауза {gap} мин
                        </span>
                      )}
                    </div>
                  )
                })}

                {laid.map((l) => {
                  const b = l.block
                  const color = CATEGORIES[b.category].color
                  const isSelected = selected?.id === b.id
                  const dimmed = !matches(b)
                  const dur = b.endMin - b.startMin
                  return (
                    <button
                      key={b.id}
                      type="button"
                      onClick={() => onSelect(b.id)}
                      onDoubleClick={(e) => {
                        e.stopPropagation()
                        onSelect(b.id)
                        focusRange(b.startMin, b.endMin)
                      }}
                      aria-pressed={isSelected}
                      className={cn(
                        'absolute right-4 flex cursor-pointer flex-col justify-center overflow-hidden rounded-md px-3 text-left transition-opacity',
                        dimmed && 'opacity-30',
                      )}
                      style={{
                        left: GUTTER + 12,
                        top: l.y,
                        height: l.h,
                        background: `linear-gradient(${color}1f, ${color}1f), var(--background)`,
                        border: `1px ${b.state === 'provisional' ? 'dashed' : 'solid'} ${color}55`,
                        borderLeft: `3px solid ${color}`,
                        boxShadow: isSelected ? '0 0 0 2px var(--foreground)' : undefined,
                      }}
                    >
                      <span className="flex items-baseline gap-2">
                        <span className="truncate text-sm leading-tight font-medium">{b.title}</span>
                        {b.locked && <Lock className="text-muted-foreground size-3.5 shrink-0 self-center" aria-label="закреплено" />}
                        <span className="text-muted-foreground ml-auto shrink-0 text-xs tabular-nums">{fmtDur(dur)}</span>
                      </span>
                      {l.h >= 54 && scale >= 0.95 && (
                        <span className="text-muted-foreground truncate text-xs tabular-nums">
                          {b.start}–{b.end} · {b.app}
                          {b.isMeeting ? ' · созвон' : ''}
                        </span>
                      )}
                      {l.h >= 88 && scale >= 0.95 && scale < 1.7 && (
                        <span className="text-foreground/70 line-clamp-2 pt-0.5 text-[13px] leading-snug">{b.summary}</span>
                      )}
                      {showCards && l.h >= 54 && (
                        <span className="flex flex-wrap gap-1 pt-1">
                          {b.cards.map((c) => (
                            <Badge key={c.id} variant="outline" className="bg-background/60 font-normal tabular-nums">
                              {c.start}–{c.end}
                            </Badge>
                          ))}
                        </span>
                      )}
                      {showCards && l.h >= 130 && b.distractionNote && (
                        <span className="truncate pt-0.5 text-xs text-red-600 dark:text-red-300">{b.distractionNote}</span>
                      )}
                    </button>
                  )
                })}

                {canvasEvents
                  .filter((e) => e.kind !== 'meeting' || scale >= 1.0)
                  .map((e) => {
                    const y = yAt(e.min)
                    const Icon = e.kind === 'lock' ? Lock : e.kind === 'unlock' ? LockOpen : Video
                    return (
                      <div
                        key={`${e.min}-${e.kind}`}
                        aria-hidden
                        className="absolute right-4"
                        style={{ left: GUTTER + 12, top: y, transform: 'translateY(-50%)' }}
                        title={`${fmtClock(e.min)} · ${e.label}`}
                      >
                        <span className="bg-foreground/50 absolute top-1/2 left-0 h-px w-4 -translate-y-1/2" />
                        <span className="bg-background text-muted-foreground absolute top-1/2 right-0 flex -translate-y-1/2 items-center gap-1 rounded px-1 text-[11px] whitespace-nowrap">
                          <Icon className="size-3" />
                          {showLabels ? `${fmtClock(e.min)} ${e.label}` : fmtClock(e.min)}
                        </span>
                      </div>
                    )
                  })}

                {isToday && (
                  <div aria-hidden className="absolute right-4" style={{ left: GUTTER, top: yAt(NOW_MIN) }}>
                    <span className="absolute right-0 left-0 border-t-2" style={{ borderColor: NOW_COLOR }} />
                    <span
                      className="absolute -top-2.5 right-1 rounded px-1.5 py-px text-[11px] font-medium text-white tabular-nums"
                      style={{ background: NOW_COLOR }}
                    >
                      {fmtClock(NOW_MIN)}
                    </span>
                  </div>
                )}
              </div>
            </div>
          )}
        </div>

        <div aria-hidden className="pointer-events-none absolute inset-x-0 top-0 z-10 h-20 bg-gradient-to-b from-background via-background/80 to-transparent" />

        <div className="pointer-events-none absolute inset-x-3 top-3 z-20 flex items-start justify-between gap-3">
          <div ref={pillRef} className="pointer-events-auto relative">
            <div className="bg-background/90 flex items-center gap-0.5 rounded-full border p-1 shadow-sm backdrop-blur">
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label="Предыдущий день"
                onClick={() => changeDay(dayOff - 1)}
              >
                <ChevronLeft />
              </Button>
              <Button
                variant="ghost"
                size="sm"
                className="min-w-24 tabular-nums"
                aria-haspopup="dialog"
                aria-expanded={calendarOpen}
                onClick={() => setCalendarOpen((o) => !o)}
              >
                {dayLabel(dayOff)}
              </Button>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label="Следующий день"
                onClick={() => changeDay(dayOff + 1)}
                disabled={isToday}
              >
                <ChevronRight />
              </Button>
            </div>
            {calendarOpen && (
              <div
                role="dialog"
                aria-label="Выбор дня"
                className="bg-popover absolute top-full left-0 mt-2 rounded-xl border p-3 shadow-lg"
              >
                <DayCalendar offset={dayOff} onPick={changeDay} />
              </div>
            )}
          </div>

          <div className="pointer-events-auto bg-background/90 flex items-center gap-0.5 rounded-full border p-1 shadow-sm backdrop-blur">
            <Button variant="ghost" size="icon-sm" aria-label="Уменьшить" title="Уменьшить" onClick={() => zoomAtCenter(1 / 1.3)}>
              <Minus />
            </Button>
            <span className="text-muted-foreground w-11 text-center text-xs tabular-nums">
              {Math.round((scale / 1.15) * 100)}%
            </span>
            <Button variant="ghost" size="icon-sm" aria-label="Увеличить" title="Увеличить" onClick={() => zoomAtCenter(1.3)}>
              <Plus />
            </Button>
            <Button variant="ghost" size="icon-sm" aria-label="Весь день" title="Весь день (0)" onClick={fit}>
              <Maximize />
            </Button>
            <Button variant="ghost" size="icon-sm" aria-label="К событию" title="К событию (F)" onClick={focusSelectedOrNow}>
              <Crosshair />
            </Button>
            <span aria-hidden className="bg-border mx-1 h-4 w-px" />
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="Панель справа"
              title="Панель справа"
              aria-pressed={sidebarOpen}
              onClick={() => setSidebarOpen((s) => !s)}
            >
              <PanelRight />
            </Button>
          </div>
        </div>
      </div>

      {showSidebar && (
        <aside className="hidden w-[340px] shrink-0 overflow-y-auto border-l p-5 lg:block">
          {selected ? (
            <div className="flex flex-col gap-3">
              <div className="flex justify-end">
                <Button variant="ghost" size="icon-sm" aria-label="Закрыть" onClick={() => onSelect(null)}>
                  <X />
                </Button>
              </div>
              <Inspector block={selected} />
              {neighborEvents.length > 0 && (
                <div className="grid gap-1.5 border-t pt-3">
                  {neighborEvents.map((e) => {
                    const Icon = e.kind === 'lock' ? Lock : e.kind === 'unlock' ? LockOpen : Video
                    return (
                      <p key={`${e.min}-${e.kind}`} className="text-muted-foreground flex items-center gap-2 text-[13px]">
                        <Icon className="size-3.5 shrink-0" />
                        <span className="tabular-nums">{fmtClock(e.min)}</span>
                        <span>{e.label}</span>
                      </p>
                    )
                  })}
                </div>
              )}
            </div>
          ) : (
            <div className="flex flex-col gap-6">
              <div className="grid grid-cols-2 gap-x-4 gap-y-4">
                <div>
                  <p className="text-muted-foreground text-xs">Активно</p>
                  <p className="text-sm font-medium tabular-nums">{fmtDur(dayStats.active)}</p>
                </div>
                <div>
                  <p className="text-muted-foreground text-xs">Отвлечений</p>
                  <p className="text-sm font-medium tabular-nums">{fmtDur(dayStats.distraction)}</p>
                </div>
                <div>
                  <p className="text-muted-foreground text-xs">Экран заблокирован</p>
                  <p className="text-sm font-medium tabular-nums">{fmtDur(dayStats.lockedMin)}</p>
                </div>
                <div>
                  <p className="text-muted-foreground text-xs">Блоков</p>
                  <p className="text-sm font-medium tabular-nums">{rawBlocks.length}</p>
                </div>
              </div>
              {viewRange && (
                <div>
                  <p className="text-muted-foreground text-xs">На экране</p>
                  <p className="text-sm font-medium tabular-nums">
                    {viewRange.from}–{viewRange.to}
                  </p>
                </div>
              )}
              {eventsToday.length > 0 && (
                <div className="grid gap-1.5 border-t pt-4">
                  {eventsToday.map((e) => {
                    const Icon = e.kind === 'lock' ? Lock : e.kind === 'unlock' ? LockOpen : Video
                    return (
                      <p key={`${e.min}-${e.kind}`} className="text-muted-foreground flex items-center gap-2 text-[13px]">
                        <Icon className="size-3.5 shrink-0" />
                        <span className="tabular-nums">{fmtClock(e.min)}</span>
                        <span>{e.label}</span>
                      </p>
                    )
                  })}
                </div>
              )}
            </div>
          )}
        </aside>
      )}
    </div>
  )
}
