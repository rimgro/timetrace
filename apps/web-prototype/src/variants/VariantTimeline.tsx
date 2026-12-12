import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { ChevronDown, ChevronLeft, ChevronRight, Crosshair, Lock, Maximize, Minus, PanelRight, Pin, Plus, Video, X } from 'lucide-react'
import { DayCalendar } from '@/components/DayCalendar'
import { DayInspector, DaySummary } from '@/components/DayPanel'
import { Sheet } from '@/components/Sheet'
import { Button } from '@/components/ui/button'
import { CATEGORIES, NOW_MIN, fmtDur, fmtMin, type Block, type CategoryId, type VariantProps } from '@/lib/data'
import { dayBlocks, editKey, hasData, locks, readEdits, slots, type Edit } from '@/lib/calendar-data'
import { clamp, dayLayout, EDGE, fitDay, MAX_SCALE, rowHeightFor } from '@/lib/day-layout'
import { dayAt, dayLabel } from '@/lib/dates'
import { useMedia } from '@/lib/use-media'
import { cn } from '@/lib/utils'
import './calendar.css'

type Props = VariantProps & { onClear?: () => void }

export default function VariantTimeline({ selectedId, onSelect, query, onClear }: Props) {
  const viewport = useRef<HTMLDivElement>(null)
  const picker = useRef<HTMLDivElement>(null)
  const dateButton = useRef<HTMLButtonElement>(null)
  const panelButton = useRef<HTMLButtonElement>(null)
  const drag = useRef<{ id: number; y: number; start: number } | null>(null)
  const suppressClick = useRef(false)
  const pointerType = useRef('mouse')
  const [height, setHeight] = useState(800)
  const [view, setView] = useState<{ scale: number; pan: number } | null>(null)
  const [dayOff, setDayOff] = useState(0)
  const [calendarOpen, setCalendarOpen] = useState(false)
  const [dragging, setDragging] = useState(false)
  const [category, setCategory] = useState<CategoryId | null>(null)
  const [edits, setEdits] = useState(readEdits)
  const [stored, setStored] = useState<boolean | null>(null)
  const compact = useMedia('(max-width: 1039px)')
  const [panelOpen, setPanelOpen] = useState(true)
  const [sheetOpen, setSheetOpen] = useState(false)
  const today = dayOff === 0
  const blocks = useMemo(() => dayBlocks(dayOff).map(block => ({
    ...block, ...edits[dayOff + ':' + block.id],
  })), [dayOff, edits])
  const index = blocks.findIndex(b => b.id === selectedId || b.cards.some(c => c.id === selectedId))
  const selected = blocks[index]
  // Compact layout shows the inspector as a modal sheet: opening it on a mouse
  // click makes the background inert and double-click zoom unreachable, so a
  // mouse click only selects. Touch taps, keyboard Enter and the panel button
  // open the sheet.
  const showPanel = compact ? sheetOpen : (!!selected || panelOpen)
  const rowMin = rowHeightFor(blocks, height)
  const minScale = useMemo(() => fitDay(blocks, height, rowMin), [blocks, height, rowMin])
  const scale = Math.max(view?.scale ?? 0, minScale)
  const layout = useMemo(() => dayLayout(blocks, scale, rowMin), [blocks, scale, rowMin])
  const maxPan = Math.max(0, layout.height + 2 * EDGE - height)
  const pan = clamp(view?.pan ?? 0, 0, maxPan)
  const range = [pan - EDGE, pan + height - EDGE].map(y => fmtMin(Math.round(layout.minuteAt(y)))).join('–')
  const tokens = query.trim().toLowerCase().split(/\s+/).filter(Boolean)
  const lockedScreen = (b: Block) => today && locks.some(l => l.from <= b.startMin && l.to >= b.endMin)
  const matches = (b: Block) => (!category || (category === b.category && !lockedScreen(b))) && tokens.every(t =>
    [b.title, b.app, b.summary, b.start, b.end, CATEGORIES[b.category].name, ...b.facts].join(' ').toLowerCase().includes(t))
  const found = blocks.filter(matches)
  const filtered = !!category || tokens.length > 0
  const date = dayAt(dayOff)
  const longDate = date.toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' })
  const title = dayOff >= -1 ? dayLabel(dayOff) + ', ' + longDate : dayLabel(dayOff)
  const hours: number[] = []
  for (let m = Math.ceil(layout.start / 60) * 60; m < layout.end; m += 60) hours.push(m)

  useLayoutEffect(() => {
    const el = viewport.current!
    const resize = () => setHeight(el.clientHeight)
    resize()
    const observer = new ResizeObserver(resize)
    observer.observe(el)
    return () => observer.disconnect()
  }, [])

  const fit = () => setView(null)
  const panTo = (offset: number) => {
    if (maxPan > 0) setView({ scale, pan: clamp(offset, 0, maxPan) })
  }
  const focusAt = (minute: number, target = Math.max(2.6, scale)) => {
    const next = dayLayout(blocks, target, rowMin)
    setView({ scale: target, pan: clamp(next.yAt(minute) + EDGE - height / 2, 0, Math.max(0, next.height + 2 * EDGE - height)) })
    setSheetOpen(false)
  }
  const focusBlock = (b: Block) => focusAt((b.startMin + b.endMin) / 2, clamp(height / (2 * b.minutes), minScale, MAX_SCALE))
  const focusCurrent = () => selected ? focusBlock(selected) : today ? focusAt(NOW_MIN) : fit()
  const zoom = (factor: number, anchor = height / 2) => {
    // Preserve the actual minute under the pointer, not the percentage of canvas height.
    setView(previous => {
      const currentScale = Math.max(previous?.scale ?? 0, minScale)
      const nextScale = clamp(currentScale * factor, minScale, MAX_SCALE)
      if (nextScale === minScale) return null
      const old = dayLayout(blocks, currentScale, rowMin)
      const offset = clamp(previous?.pan ?? 0, 0, Math.max(0, old.height + 2 * EDGE - height))
      const minute = old.minuteAt(anchor + offset - EDGE)
      const next = dayLayout(blocks, nextScale, rowMin)
      return { scale: nextScale, pan: clamp(next.yAt(minute) + EDGE - anchor, 0, Math.max(0, next.height + 2 * EDGE - height)) }
    })
  }
  const wheel = useRef(zoom)
  useEffect(() => { wheel.current = zoom })
  useEffect(() => {
    const el = viewport.current!
    const handle = (event: WheelEvent) => {
      if (!event.deltaY) return
      event.preventDefault()
      const delta = event.deltaY * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? el.clientHeight : 1)
      wheel.current(Math.exp(-delta * 0.0015), event.clientY - el.getBoundingClientRect().top)
    }
    el.addEventListener('wheel', handle, { passive: false })
    return () => el.removeEventListener('wheel', handle)
  }, [])

  // On narrow screens the exact start of a one-line event replaces its inline
  // time. Omit a nearby hourly tick instead of obscuring the true start.
  const minorTicks = layout.laid.filter(row => row.height < 50 && row.block.startMin % 60 !== 0)

  const changeDay = (offset: number) => {
    setDayOff(offset)
    setCategory(null)
    onSelect(null)
    setCalendarOpen(false)
    setSheetOpen(false)
    fit()
    dateButton.current?.focus()
  }
  useEffect(() => {
    if (!calendarOpen) return
    const down = (e: PointerEvent) => { if (!picker.current?.contains(e.target as Node)) setCalendarOpen(false) }
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { setCalendarOpen(false); dateButton.current?.focus() }
    }
    document.addEventListener('pointerdown', down)
    document.addEventListener('keydown', key)
    return () => { document.removeEventListener('pointerdown', down); document.removeEventListener('keydown', key) }
  }, [calendarOpen])

  const reveal = (id: string) => {
    const row = layout.laid.find(l => l.block.id === id)
    if (!row) return
    if (row.top < pan || row.top + row.height + 2 * EDGE > pan + height) {
      panTo(row.top + row.height / 2 + EDGE - height / 2)
    }
  }
  const select = (block: Block) => {
    setStored(null)
    onSelect(block.id)
    reveal(block.id)
  }
  const closePanel = () => {
    if (selected) {
      onSelect(null)
      requestAnimationFrame(() => viewport.current?.querySelector<HTMLButtonElement>('[data-block="' + selected.id + '"]')?.focus({ preventScroll: true }))
    } else panelButton.current?.focus()
    setSheetOpen(false)
  }
  const togglePanel = () => {
    if (showPanel) {
      closePanel()
      if (!compact) setPanelOpen(false)
    } else if (compact) setSheetOpen(true)
    else setPanelOpen(true)
  }
  const update = (patch: Edit) => {
    const id = dayOff + ':' + selected.id
    const next = { ...edits, [id]: { ...edits[id], ...patch } }
    setEdits(next)
    if (patch.category) setCategory(null)
    try { localStorage.setItem(editKey, JSON.stringify(next)); setStored(true) } catch { setStored(false) }
  }
  const changeCategory = (id: CategoryId) => {
    setCategory(id === category ? null : id)
    setSheetOpen(false)
    fit()
  }
  const clearFilters = () => { setCategory(null); onClear?.() }
  const onKey = (e: React.KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey || calendarOpen || (e.target as HTMLElement).closest('input, textarea, select')) return
    switch (e.key.toLowerCase()) {
      case 'f': case 'а': focusCurrent(); break
      case '0': fit(); break
      case '+': case '=': zoom(1.25); break
      case '-': case '_': zoom(0.8); break
      case 'pageup': panTo(pan - height * 0.8); break
      case 'pagedown': panTo(pan + height * 0.8); break
      case 'arrowup': case 'arrowdown': {
        const dir = e.key === 'ArrowUp' ? -1 : 1
        const button = e.target as HTMLElement
        if (!button.dataset.block) { panTo(pan + dir * 80); break }
        const target = blocks[blocks.findIndex(b => b.id === button.dataset.block) + dir]
        if (target) viewport.current?.querySelector<HTMLButtonElement>('[data-block="' + target.id + '"]')?.focus({ preventScroll: true })
        break
      }
      case 'escape': if (selected) closePanel(); else if (filtered) clearFilters(); else return; break
      default: return
    }
    e.preventDefault()
  }
  const endDrag = () => { drag.current = null; setDragging(false) }
  const panelLabel = selected ? 'Детали блока' : 'Сводка дня'
  const panel = showPanel && (
    <aside aria-label={panelLabel} key={selected?.id ?? dayOff} className="tt-panel">
      <div className="tt-panel-title">
        <h2>{panelLabel}</h2>
        {(compact || !!selected) ? (
          <Button size="icon-sm" variant="ghost" aria-label="Закрыть" onClick={closePanel}><X /></Button>
        ) : <span>{blocks.length} {blocks.length === 1 ? 'блок' : blocks.length > 1 && blocks.length < 5 ? 'блока' : 'блоков'}</span>}
      </div>
      {selected ? (
        <DayInspector block={selected} update={update} stored={stored} onFocus={() => focusBlock(selected)}
          previous={index > 0 ? () => select(blocks[index - 1]) : undefined}
          next={index < blocks.length - 1 ? () => select(blocks[index + 1]) : undefined} />
      ) : (
        <DaySummary blocks={blocks} today={today} range={range} jump={(min) => { clearFilters(); focusAt(min) }}
          category={category} onFilter={changeCategory} />
      )}
    </aside>
  )

  return (
    <div className="tt-day" onKeyDown={onKey}>
      <section className="tt-column" aria-label="День">
        <h1 className="sr-only">Календарь дня: {title}</h1>
        <div className="tt-tools">
          <div className="relative" ref={picker} onBlur={event => {
            if (event.relatedTarget && !event.currentTarget.contains(event.relatedTarget)) setCalendarOpen(false)
          }}>
            <div className="tt-control">
              <Button variant="ghost" size="icon-sm" aria-label="Предыдущий день" onClick={() => changeDay(dayOff - 1)}><ChevronLeft /></Button>
              <Button ref={dateButton} variant="ghost" size="sm" className="tt-date" aria-label={title} aria-haspopup="dialog"
                aria-expanded={calendarOpen} onClick={() => setCalendarOpen(!calendarOpen)}>
                <span className="tt-full-date">{title}</span><span className="tt-short-date">{dayLabel(dayOff)}</span>
                <ChevronDown className="text-muted-foreground size-3.5" />
              </Button>
              <Button variant="ghost" size="icon-sm" aria-label="Следующий день" onClick={() => changeDay(dayOff + 1)} disabled={today}><ChevronRight /></Button>
            </div>
            {calendarOpen && (
              <div role="dialog" aria-label="Выбор дня" className="tt-picker">
                <DayCalendar offset={dayOff} onPick={changeDay} hasData={hasData} />
              </div>
            )}
          </div>
          <div className="tt-control">
            <Button variant="ghost" size="icon-sm" aria-label="Уменьшить" title="Уменьшить (−)" disabled={scale === minScale} onClick={() => zoom(1 / 1.3)}><Minus /></Button>
            <span className="tt-percent">{Math.round(scale / minScale * 100)}%</span>
            <Button variant="ghost" size="icon-sm" aria-label="Увеличить" title="Увеличить (+)" disabled={scale >= MAX_SCALE || !blocks.length} onClick={() => zoom(1.3)}><Plus /></Button>
            <Button variant="ghost" size="icon-sm" aria-label="Весь день" title="Весь день (0)" onClick={fit}><Maximize /></Button>
            <Button variant="ghost" size="icon-sm" className="tt-target" aria-label="К событию" title="К событию (F)" onClick={focusCurrent}><Crosshair /></Button>
            <span aria-hidden className="tt-divider" />
            <Button ref={panelButton} variant="ghost" size="icon-sm" aria-label="Панель справа" aria-pressed={showPanel}
              title={showPanel ? 'Скрыть панель' : 'Сводка дня'} onClick={togglePanel}><PanelRight /></Button>
          </div>
        </div>
        {filtered && (
          <div className="tt-results" role="status">
            <span>{category ? CATEGORIES[category].name + ' · ' : ''}{found.length} из {blocks.length}</span>
            {found.length > 0 && <button type="button" onClick={() => {
              const next = found.find(b => b.startMin > (selected?.startMin ?? -1)) ?? found[0]
              select(next)
            }}>К совпадению <ChevronRight className="size-3.5" /></button>}
            <button type="button" aria-label="Сбросить фильтры" onClick={clearFilters}><X className="size-3.5" /></button>
          </div>
        )}
        <div ref={viewport} tabIndex={0} role="region" aria-label="Календарь дня"
          className={cn('tt-viewport', dragging && 'is-dragging', maxPan > 0 && 'can-pan')}
          onPointerDown={(e) => {
            if (e.button !== 0 || !e.isPrimary) return
            suppressClick.current = false
            drag.current = { id: e.pointerId, y: e.clientY, start: pan }
          }}
          onPointerMove={(e) => {
            const d = drag.current
            if (!d || d.id !== e.pointerId || !maxPan) return
            const dy = e.clientY - d.y
            if (!suppressClick.current) {
              if (Math.abs(dy) < 4) return
              suppressClick.current = true
              e.currentTarget.setPointerCapture(e.pointerId)
              setDragging(true)
            }
            panTo(d.start - dy)
          }}
          onPointerUp={endDrag} onPointerCancel={endDrag}
          onPointerLeave={e => { if (!e.currentTarget.hasPointerCapture(e.pointerId)) endDrag() }}
          onClickCapture={e => {
            if (!suppressClick.current || !e.detail) return
            suppressClick.current = false
            e.stopPropagation()
            e.preventDefault()
          }}
          onClick={e => { if (!(e.target as HTMLElement).closest('button')) onSelect(null) }}>
          {!found.length ? (
            <div className="tt-empty">
              <p>{blocks.length ? 'Ничего не найдено' : 'Записей нет'}</p>
              <Button variant="outline" size="sm" onClick={blocks.length ? clearFilters : () => changeDay(0)}>
                {blocks.length ? 'Сбросить фильтры' : 'К сегодняшнему дню'}
              </Button>
            </div>
          ) : (
            <div className="tt-canvas" style={{ height: layout.height, transform: 'translateY(' + (EDGE - pan) + 'px)' }}>
              {hours.map(m => (
                <div key={m} className={cn('tt-hour', minorTicks.some(row =>
                  Math.abs(row.top - layout.yAt(m)) < 17) && 'tt-crowded')} style={{ top: layout.yAt(m) }} aria-hidden>
                  <span>{fmtMin(m)}</span>
                </div>
              ))}
              {minorTicks.map(({ block, top }) => (
                <div key={'minute' + block.id} className="tt-hour tt-minor" style={{ top }} aria-hidden>
                  <span>{block.start}</span>
                </div>
              ))}
              {layout.laid.map(({ block, top, gapTop }) => {
                if (top - gapTop < 18) return null
                const lock = today && locks.find(l => l.to === block.startMin)
                return (
                  <div key={'gap' + block.id} className="tt-gap" style={{ top: gapTop, height: top - gapTop }}>
                    {lock ? <><Lock className="size-3" />{fmtMin(lock.from)}–{fmtMin(lock.to)}</> : 'Без данных'}
                  </div>
                )
              })}
              {layout.laid.map(({ block: b, top, height: h }) => {
                const details = h >= 50, large = h >= 78
                const isLocked = lockedScreen(b)
                const showSlots = scale > minScale * 1.25 && h >= 94 + b.cards.length * 22 + (b.distractionNote ? 25 : 0)
                const times = b.start + '–' + b.end
                const label = [times, b.title, b.app === '—' ? null : b.app, CATEGORIES[b.category].name, fmtDur(b.minutes),
                  isLocked ? 'Экран заблокирован' : null, b.locked ? 'Закреплено' : null].filter(Boolean).join(', ')
                return (
                  <button type="button" key={b.id} data-block={b.id} aria-description={label} title={label}
                    aria-pressed={selected?.id === b.id}
                    className={cn('tt-block', !matches(b) && 'tt-muted', b.state === 'provisional' && 'tt-draft')}
                    style={{ top, height: Math.max(0, h - 4), '--category': CATEGORIES[b.category].color } as React.CSSProperties}
                    onPointerDown={e => { pointerType.current = e.pointerType }}
                    onClick={e => {
                      select(b)
                      if (compact && (e.detail === 0 || pointerType.current === 'touch')) setSheetOpen(true)
                    }} onFocus={e => {
                      if (e.currentTarget.matches(':focus-visible')) reveal(b.id)
                    }}
                    onDoubleClick={() => focusBlock(b)}>
                    <span className="tt-row">
                      {b.isMeeting && <Video className="size-3.5 shrink-0" />}
                      <span className="tt-title">{b.title}</span>
                      {b.locked && <Pin className="size-3 shrink-0 opacity-70" aria-label="Закреплено" />}
                      {isLocked && <Lock className="size-3 shrink-0 opacity-70" aria-label="Экран заблокирован" />}
                      {!details && <span className="tt-short-time">{times}</span>}
                      <span className="tt-duration">{fmtDur(b.minutes)}</span>
                    </span>
                    {details && <span className="tt-meta">{times}{b.app !== '—' ? ' · ' + b.app : ''}{isLocked && ' · Экран заблокирован'}</span>}
                    {large && <span className="tt-summary">{b.summary}</span>}
                    {showSlots && (
                      <span className="tt-slots">
                        {slots(b).map(c => (
                          <span key={c.id}>
                            <span>{c.start}–{c.end}</span>
                            <span className="truncate">{c.facts[0]}</span>
                          </span>
                        ))}
                      </span>
                    )}
                    {h >= 150 && b.distractionNote && <span className="tt-note">{b.distractionNote}</span>}
                  </button>
                )
              })}
              {today && <div className="tt-now" style={{ top: layout.yAt(NOW_MIN) }}><span>{fmtMin(NOW_MIN)}</span></div>}
            </div>
          )}
        </div>
      </section>
      {compact ? showPanel && <Sheet side="right" label={panelLabel} close={closePanel}>{panel}</Sheet> : panel}
    </div>
  )
}
