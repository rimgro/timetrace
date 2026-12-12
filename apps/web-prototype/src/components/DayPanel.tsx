import { useState } from 'react'
import { ArrowUpRight, Check, ChevronLeft, ChevronRight, Crosshair, Lock, LockOpen, Pencil, Pin, PinOff, Video, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { CATEGORIES, fmtDur, fmtMin, type Block, type CategoryId } from '@/lib/data'
import { dayEvents, durationStats, slots, type Edit } from '@/lib/calendar-data'
import { cn } from '@/lib/utils'

export function DaySummary({ blocks, today, range, jump, category, onFilter }: {
  blocks: Block[]
  today: boolean
  range: string
  jump: (min: number) => void
  category: CategoryId | null
  onFilter: (id: CategoryId) => void
}) {
  const { active, idle, locked, categories, gap } = durationStats(blocks, today)
  if (!blocks.length) return <p className="text-muted-foreground text-sm">За этот день нет записей.</p>
  return (
    <div className="grid gap-5 text-[13px] tabular-nums">
      <section>
        <p className="text-muted-foreground text-[13px]">Активное время</p>
        <p className="mt-1 mb-4 text-2xl font-semibold tracking-tight">{fmtDur(active)}</p>
        {categories.length > 0 && (
          <div className="mb-3 flex h-1.5 gap-0.5 overflow-hidden rounded-sm" aria-hidden>
            {categories.map(cat => <span key={cat.id} style={{ flex: cat.minutes, background: cat.color }} />)}
          </div>
        )}
        <div className="-mx-2">
          {categories.map(cat => (
            <button type="button" key={cat.id} onClick={() => onFilter(cat.id)} aria-pressed={category === cat.id}
              title={category === cat.id ? 'Снять выделение' : 'Выделить в календаре'}
              className={cn('flex w-full cursor-pointer items-center gap-2.5 rounded-md px-2 py-2 text-left hover:bg-accent/70', category === cat.id && 'bg-accent')}>
              <span className="size-2 rounded-full" style={{ background: cat.color }} />
              {cat.name}
              {category === cat.id && <Check className="size-3.5" />}
              <span className="ml-auto font-medium">{fmtDur(cat.minutes)}</span>
            </button>
          ))}
        </div>
        <div className="text-muted-foreground mt-2 grid gap-2.5 border-t pt-4">
          {[['Без активности', idle], ['Экран заблокирован', locked], ['Без данных', gap]].map(([label, minutes]) =>
            Number(minutes) > 0 && (
              <div key={label} className="flex items-center justify-between gap-2">
                <span>{label}</span><span>{fmtDur(Number(minutes))}</span>
              </div>
            ))}
        </div>
      </section>
      {today && (
        <section className="border-t pt-5">
          <h3 className="mb-2 text-sm font-semibold">События</h3>
          <div className="-mx-2">
            {dayEvents.map(({ min, kind, label }) => {
              const Icon = kind === 'lock' ? Lock : kind === 'unlock' ? LockOpen : Video
              return (
                <button key={min} type="button" onClick={() => jump(min)} title="Показать на шкале времени"
                  className="group flex w-full cursor-pointer items-center gap-2.5 rounded-md px-2 py-2 text-left hover:bg-accent/70">
                  <span className="text-muted-foreground">{fmtMin(min)}</span>
                  <Icon className="text-muted-foreground size-3.5 shrink-0" />
                  <span>{label}</span>
                  <ArrowUpRight className="text-muted-foreground ml-auto size-3.5 shrink-0 opacity-0 group-hover:opacity-100" />
                </button>
              )
            })}
          </div>
        </section>
      )}
      <div className="text-muted-foreground flex justify-between gap-2 border-t pt-4 text-xs">
        <span>На экране</span><span>{range}</span>
      </div>
    </div>
  )
}

export function DayInspector({ block, update, stored, onFocus, previous, next }: {
  block: Block
  update: (edit: Edit) => void
  stored: boolean | null
  onFocus: () => void
  previous?: () => void
  next?: () => void
}) {
  const [draft, setDraft] = useState<string | null>(null)
  const category = CATEGORIES[block.category]
  return (
    <div className="grid min-w-0 gap-5 text-[13px]">
      <section className="min-w-0">
        <div className="mb-2 flex items-center justify-between gap-1">
          <p className="text-muted-foreground tabular-nums">{block.start}–{block.end} · {fmtDur(block.minutes)}</p>
          <div className="flex shrink-0">
            <Button variant="ghost" size="icon-sm" aria-label="Предыдущий блок" onClick={previous} disabled={!previous}><ChevronLeft /></Button>
            <Button variant="ghost" size="icon-sm" aria-label="Следующий блок" onClick={next} disabled={!next}><ChevronRight /></Button>
          </div>
        </div>
        {draft === null ? (
          <button type="button" onClick={() => setDraft(block.title)} title="Изменить название" aria-label={'Изменить название: ' + block.title}
            className="group flex w-full cursor-pointer items-start justify-between gap-3 text-left">
            <span className="text-base leading-snug font-semibold [overflow-wrap:anywhere]">{block.title}</span>
            <Pencil className="text-muted-foreground mt-1 size-3.5 shrink-0 group-hover:text-foreground" />
          </button>
        ) : (
          <form onSubmit={event => {
            event.preventDefault()
            if (!draft.trim()) return
            update({ title: draft.trim() })
            setDraft(null)
          }} className="flex gap-1" onKeyDown={(e) => {
            if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); setDraft(null) }
          }}>
            <Input autoFocus maxLength={180} className="min-w-0" value={draft} aria-label="Название" onChange={e => setDraft(e.target.value)} />
            <Button size="icon-sm" type="submit" disabled={!draft.trim()} aria-label="Сохранить название"><Check /></Button>
            <Button size="icon-sm" variant="ghost" type="button" aria-label="Отменить" onClick={() => setDraft(null)}><X /></Button>
          </form>
        )}
        <div className="text-muted-foreground mt-2 flex flex-wrap items-center gap-1.5 text-xs">
          {block.app !== '—' && <span>{block.app}</span>}
          {block.state === 'provisional' && <span>· Предварительно</span>}
          {block.isMeeting && <span>· Созвон</span>}
        </div>
        <p className="mt-3 leading-relaxed">{block.summary}</p>
        {block.distractionNote && <p className="mt-3 border-l-2 border-red-400 pl-2.5 leading-relaxed">{block.distractionNote}</p>}
      </section>
      <section className="grid gap-2.5 border-y py-4">
        <label className="flex items-center justify-between gap-1">
          Категория
          <span className="bg-background relative flex items-center rounded-md border">
            <span aria-hidden className="pointer-events-none absolute left-2.5 size-2 rounded-full" style={{ background: category.color }} />
            <select className="cursor-pointer rounded-md bg-transparent py-1.5 pr-1 pl-6" value={block.category}
              aria-label="Категория" onChange={e => update({ category: e.target.value as CategoryId })}>
              {Object.values(CATEGORIES).map(cat => <option key={cat.id} value={cat.id}>{cat.name}</option>)}
            </select>
          </span>
        </label>
        <button type="button" aria-pressed={!!block.locked} onClick={() => update({ locked: !block.locked })}
          className="flex cursor-pointer items-center justify-between gap-2 py-1 text-left">
          {block.locked ? 'Открепить блок' : 'Закрепить блок'}
          {block.locked ? <PinOff className="size-4" /> : <Pin className="text-muted-foreground size-4" />}
        </button>
        <button type="button" onClick={onFocus}
          className="flex cursor-pointer items-center justify-between gap-2 py-1 text-left">
          Показать на шкале времени
          <Crosshair className="text-muted-foreground size-4" />
        </button>
        {stored !== null && <p role="status" className="text-muted-foreground text-xs">{stored ? 'Сохранено в этом браузере' : 'Только до перезагрузки: хранилище недоступно'}</p>}
      </section>
      <section>
        <h3 className="mb-3 text-sm font-semibold">По времени</h3>
        <ol className="grid gap-3.5">
          {slots(block).map(card => (
            <li key={card.id} className="grid gap-1">
              <p className="text-muted-foreground text-xs tabular-nums">{card.start}–{card.end}</p>
              {card.facts.map((fact, i) => <p key={i} className="[overflow-wrap:anywhere]">{fact}</p>)}
            </li>
          ))}
        </ol>
      </section>
    </div>
  )
}
