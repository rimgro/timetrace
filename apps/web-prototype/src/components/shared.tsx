import { useEffect, useState } from 'react'
import { Lock, LockOpen, RefreshCw } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Separator } from '@/components/ui/separator'
import { CATEGORIES, fmtDur, type Block, type CategoryId } from '@/lib/data'
import { cn } from '@/lib/utils'

export function CategoryDot({ id, className }: { id: CategoryId; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn('inline-block size-2 shrink-0 rounded-full', className)}
      style={{ background: CATEGORIES[id].color }}
    />
  )
}

export function CategoryBadge({ id }: { id: CategoryId }) {
  const cat = CATEGORIES[id]
  return (
    <Badge variant="outline" className="font-normal">
      <span className="size-1.5 rounded-full" style={{ background: cat.color }} />
      {cat.name}
    </Badge>
  )
}

/** Shared inspector: evidence, facts, inline title edit, category override, lock.
 *  Mirrors the native card inspector (docs/design-brief §5). */
export function Inspector({ block }: { block: Block | null }) {
  const [title, setTitle] = useState('')
  const [category, setCategory] = useState<CategoryId | null>(null)
  const [locked, setLocked] = useState(false)
  const [saved, setSaved] = useState(false)

  useEffect(() => {
    setTitle(block?.title ?? '')
    setCategory(block?.category ?? null)
    setLocked(Boolean(block?.locked))
    setSaved(false)
  }, [block?.id])

  if (!block) {
    return (
      <div className="text-muted-foreground flex h-full min-h-40 items-center justify-center rounded-xl border border-dashed p-6 text-center text-sm">
        Блок не выбран
      </div>
    )
  }

  const frames = block.cards.slice(0, 3)

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="text-muted-foreground text-xs tabular-nums">
            {block.start}–{block.end} · {fmtDur(block.minutes)} · {block.app}
          </p>
          <p className="mt-1 text-sm leading-snug font-medium">{block.title}</p>
        </div>
        <div className="flex shrink-0 gap-1">
          <Button
            variant="ghost"
            size="icon-sm"
            title={locked ? 'Снять закрепление' : 'Закрепить карточку'}
            onClick={() => setLocked((v) => !v)}
          >
            {locked ? <Lock /> : <LockOpen />}
          </Button>
          <Button variant="ghost" size="icon-sm" title="Перегенерировать (locked не трогает)">
            <RefreshCw />
          </Button>
        </div>
      </div>

      <div className="flex flex-wrap gap-1.5">
        <CategoryBadge id={block.category} />
        {block.state === 'provisional' && <Badge variant="secondary">предварительно</Badge>}
        {block.isMeeting && <Badge variant="secondary">созвон</Badge>}
        {locked && <Badge variant="secondary">закреплено</Badge>}
        {saved && <Badge variant="secondary">сохранено</Badge>}
      </div>

      <p className="text-sm leading-relaxed text-pretty">{block.summary}</p>

      {block.distractionNote && (
        <p className="rounded-md bg-red-500/10 px-3 py-2 text-[13px] leading-snug text-red-600 dark:text-red-300">
          {block.distractionNote}
        </p>
      )}

      <div className="grid gap-2">
        <label className="text-muted-foreground text-xs font-medium" htmlFor={`insp-title-${block.id}`}>
          Название
        </label>
        <Input
          id={`insp-title-${block.id}`}
          value={title}
          onChange={(e) => {
            setTitle(e.target.value)
            setSaved(false)
          }}
          onBlur={() => setSaved(true)}
        />
        <div className="flex flex-wrap gap-1.5 pt-1">
          {(Object.values(CATEGORIES) as { id: CategoryId; name: string; color: string }[]).map((cat) => (
            <Button
              key={cat.id}
              size="sm"
              variant={category === cat.id ? 'secondary' : 'ghost'}
              className="font-normal"
              onClick={() => {
                setCategory(cat.id)
                setSaved(true)
              }}
            >
              <span className="size-1.5 rounded-full" style={{ background: cat.color }} />
              {cat.name}
            </Button>
          ))}
        </div>
      </div>

      <Separator />

      <div>
        <p className="text-muted-foreground mb-2 flex items-center gap-1.5 text-xs font-medium">
          Доказательства · {block.cards.length} кадр{block.cards.length === 1 ? '' : block.cards.length < 5 ? 'а' : 'ов'}
        </p>
        <div className="grid grid-cols-3 gap-2">
          {frames.map((f) => (
            <div key={f.id} className="overflow-hidden rounded-md border">
              <div className="bg-muted/70 flex aspect-video items-end p-1.5">
                <span className="text-muted-foreground text-[10px] tabular-nums">{f.start}</span>
              </div>
              <p className="truncate px-1.5 py-1 text-[10px]">{f.app}</p>
            </div>
          ))}
        </div>
      </div>

      <div>
        <p className="text-muted-foreground mb-1.5 text-xs font-medium">Факты</p>
        <ul className="grid gap-1 text-[13px] leading-snug">
          {block.facts.slice(0, 5).map((f) => (
            <li key={f} className="flex gap-2">
              <span aria-hidden className="bg-muted-foreground/40 mt-1.5 size-1 shrink-0 rounded-full" />
              <span className="text-pretty">{f}</span>
            </li>
          ))}
        </ul>
      </div>
    </div>
  )
}
