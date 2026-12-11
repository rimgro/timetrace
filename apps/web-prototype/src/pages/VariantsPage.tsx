import { useEffect, useState } from 'react'
import type { VariantProps } from '@/lib/data'
import { cn } from '@/lib/utils'
import VariantTimeline from '@/variants/VariantTimeline'
import VariantStory from '@/variants/VariantStory'
import VariantStrip from '@/variants/VariantStrip'
import VariantGrid from '@/variants/VariantGrid'
import VariantMaster from '@/variants/VariantMaster'
import VariantNow from '@/variants/VariantNow'
import VariantBento from '@/variants/VariantBento'
import VariantClock from '@/variants/VariantClock'

const VARIANTS = [
  { id: 'timeline', name: 'Лента', Component: VariantTimeline },
  { id: 'story', name: 'Рассказ дня', Component: VariantStory },
  { id: 'strip', name: 'Полоса дня', Component: VariantStrip },
  { id: 'grid', name: 'Сетка 15-минуток', Component: VariantGrid },
  { id: 'master', name: 'Список + детали', Component: VariantMaster },
  { id: 'now', name: 'Сейчас', Component: VariantNow },
  { id: 'bento', name: 'Bento-итог', Component: VariantBento },
  { id: 'clock', name: 'Циферблат', Component: VariantClock },
] as const

type VariantId = (typeof VARIANTS)[number]['id']

export default function VariantsPage(props: VariantProps) {
  const [variant, setVariant] = useState<VariantId>('timeline')
  const active = VARIANTS.find((v) => v.id === variant) ?? VARIANTS[0]
  const ActiveComponent = active.Component

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)) return
      const idx = Number(e.key) - 1
      if (idx >= 0 && idx < VARIANTS.length) setVariant(VARIANTS[idx].id)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  return (
    <div className="flex h-full flex-col">
      <div className="flex flex-wrap gap-1 p-4 pb-0">
        {VARIANTS.map((v) => (
          <button
            key={v.id}
            type="button"
            onClick={() => setVariant(v.id)}
            aria-pressed={variant === v.id}
            className={cn(
              'shrink-0 cursor-pointer rounded-md px-3 py-1.5 text-sm font-medium whitespace-nowrap transition-colors',
              variant === v.id ? 'bg-primary text-primary-foreground' : 'text-muted-foreground hover:bg-accent hover:text-foreground',
            )}
          >
            {v.name}
          </button>
        ))}
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto p-4">
        <h1 className="sr-only">{active.name}</h1>
        <ActiveComponent {...props} />
      </div>
    </div>
  )
}
