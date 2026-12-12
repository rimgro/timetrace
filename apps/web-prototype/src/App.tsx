import { useEffect, useState } from 'react'
import {
  CalendarDays,
  CalendarRange,
  Film,
  LayoutGrid,
  Menu,
  Moon,
  Palette,
  Search,
  Settings,
  Sun,
  Target,
  Video,
  X,
  Zap,
} from 'lucide-react'
import { Sheet } from '@/components/Sheet'
import { useMedia } from '@/lib/use-media'
import SidebarFocus from '@/components/SidebarFocus'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { BLOCKS, CARDS, INTENTION, type FocusSession } from '@/lib/data'
import { cn } from '@/lib/utils'
import VariantTimeline from '@/variants/VariantTimeline'
import VariantsPage from '@/pages/VariantsPage'
import PageWeek from '@/pages/PageWeek'
import PageTimeline from '@/pages/PageTimeline'
import PageFocus from '@/pages/PageFocus'
import PageAttention from '@/pages/PageAttention'
import PageMeetings from '@/pages/PageMeetings'
import PageSettings from '@/pages/PageSettings'

type PageId = 'day' | 'week' | 'attention' | 'focus' | 'frames' | 'meetings' | 'settings' | 'variants'

/**
 * IA после аудита (apps/web-prototype/AUDIT.md):
 * первичные — Сегодня / Неделя / Отвлечения / Фокус;
 * вторичные — Кадры / Созвоны / Настройки;
 * «Варианты» и дизайн-система — служебные кнопки внизу сайдбара.
 */
const NAV_MAIN: { id: PageId; label: string; icon: typeof CalendarDays }[] = [
  { id: 'day', label: 'Сегодня', icon: CalendarDays },
  { id: 'week', label: 'Неделя', icon: CalendarRange },
  { id: 'attention', label: 'Отвлечения', icon: Zap },
  { id: 'focus', label: 'Фокус', icon: Target },
]

const NAV_MORE: { id: PageId; label: string; icon: typeof CalendarDays }[] = [
  { id: 'frames', label: 'Кадры', icon: Film },
  { id: 'meetings', label: 'Созвоны', icon: Video },
  { id: 'settings', label: 'Настройки', icon: Settings },
]

function NavButton({
  item,
  active,
  onClick,
}: {
  item: { id: PageId; label: string; icon: typeof CalendarDays }
  active: boolean
  onClick: () => void
}) {
  const Icon = item.icon
  return (
    <button
      type="button"
      onClick={onClick}
      aria-current={active ? 'page' : undefined}
      className={cn(
        'flex cursor-pointer items-center gap-2.5 rounded-md px-2.5 py-2 text-left text-sm whitespace-nowrap transition-colors',
        active ? 'bg-accent font-medium text-foreground' : 'text-muted-foreground hover:bg-accent/60 hover:text-foreground',
      )}
    >
      <Icon className="size-4 shrink-0" />
      {item.label}
    </button>
  )
}

export default function App() {
  const compact = useMedia('(max-width: 859px)')
  const [menu, setMenu] = useState(false)
  const [page, setPage] = useState<PageId>('day')
  const [dayVisit, setDayVisit] = useState(0)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [query, setQuery] = useState('')
  useEffect(() => { if (!compact) setMenu(false) }, [compact])
  const [recordingPaused, setRecordingPaused] = useState(false)
  const [dark, setDark] = useState(false)
  const [intention, setIntention] = useState(INTENTION.text)
  const [session, setSession] = useState<FocusSession | null>(null)

  useEffect(() => {
    document.documentElement.classList.toggle('dark', dark)
  }, [dark])

  useEffect(() => {
    if (!session?.running) return
    const t = window.setInterval(() => {
      setSession((s) => (s && s.running ? { ...s, elapsedSec: s.elapsedSec + 1 } : s))
    }, 1000)
    return () => window.clearInterval(t)
  }, [session?.running])

  const startSession = (plannedMin: number) => {
    if (!intention.trim()) return
    setSession({ intention: intention.trim(), plannedMin, elapsedSec: 0, running: true })
  }
  const stopSession = () => setSession(null)
  const toggleSession = () => setSession((s) => (s ? { ...s, running: !s.running } : s))

  const openInDay = (blockId: string) => {
    setSelectedId(blockId)
    setPage('day')
  }

  const variantProps = { blocks: BLOCKS, cards: CARDS, selectedId, onSelect: setSelectedId, query, onClear: () => setQuery('') }
  const isToday = page === 'day' || page === 'variants'

  const navigate = (id: PageId) => {
    setMenu(false)
    // The sample days reuse block ids: don't carry yesterday's selection into today.
    setSelectedId(null)
    if (id === 'day') setDayVisit(v => v + 1)
    setPage(id)
  }
  const search = (
    <div className="relative min-w-0 flex-1">
      <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
      <Input type="text" value={query} onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => { if (e.key === 'Escape') setQuery('') }}
        placeholder="Поиск" className="bg-background h-8 pr-8 pl-8 text-[13px] shadow-none" aria-label="Поиск" />
      {query && (
        <Button size="icon-sm" variant="ghost" aria-label="Очистить поиск" onClick={() => setQuery('')}
          className="absolute top-0 right-0"><X className="size-3.5" /></Button>
      )}
    </div>
  )
  const brand = (
    <span className="flex items-center gap-2 text-base font-semibold tracking-tight">
      <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor"
        strokeWidth="2.3" strokeLinecap="round" aria-hidden="true">
        <path d="M3 5v10M8 3v6m0 4v4M13 5v8M17 8v7" />
      </svg>
      Timetrace
    </span>
  )
  const navigation = (
      <aside aria-label="Навигация" className="tt-nav flex h-full w-full shrink-0 flex-col gap-5 overflow-y-auto border-r bg-muted/40 p-4 md:max-w-none">
        <div className="flex min-h-8 items-center justify-between pl-2.5">
          {brand}
          {compact && <Button variant="ghost" size="icon-sm" aria-label="Закрыть меню" onClick={() => setMenu(false)}><X /></Button>}
        </div>
        {!compact && <div>{search}</div>}
        <nav aria-label="Разделы" className="grid gap-0.5">
          {NAV_MAIN.map((item) => (
            <NavButton key={item.id} item={item} active={page === item.id} onClick={() => navigate(item.id)} />
          ))}
        </nav>

        <nav aria-label="Ещё разделы" className="grid gap-0.5 border-t pt-4">
          {NAV_MORE.map((item) => (
            <NavButton key={item.id} item={item} active={page === item.id} onClick={() => navigate(item.id)} />
          ))}
        </nav>

        <div className="mt-auto grid gap-5 border-t pt-5">
          <SidebarFocus
            session={session}
            intention={intention}
            onIntentionChange={setIntention}
            onStart={startSession}
            onStop={stopSession}
            onToggleSession={toggleSession}
            recordingPaused={recordingPaused}
            onToggleRecording={() => setRecordingPaused((v) => !v)}
          />

          <div className="flex items-center justify-end gap-0.5">
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => setDark((v) => !v)}
              aria-label={dark ? 'Светлая тема' : 'Тёмная тема'}
              title={dark ? 'Светлая тема' : 'Тёмная тема'}
            >
              {dark ? <Sun /> : <Moon />}
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => navigate('variants')}
              aria-label="Варианты экранов (прототип)"
              title="Варианты экранов (прототип)"
              aria-pressed={page === 'variants'}
            >
              <LayoutGrid />
            </Button>
            <a
              href="#/design"
              aria-label="Дизайн-система"
              title="Дизайн-система"
              className="text-muted-foreground hover:bg-accent hover:text-foreground inline-flex size-8 items-center justify-center rounded-md transition-colors"
            >
              <Palette className="size-4" />
            </a>
          </div>
        </div>
      </aside>
  )

  return (
    <div className="bg-background text-foreground flex h-dvh overflow-hidden">
      {compact ? (
        menu && <Sheet side="left" label="Меню" close={() => setMenu(false)}>{navigation}</Sheet>
      ) : <div className="w-[208px] shrink-0 xl:w-56">{navigation}</div>}
      <main className="flex min-w-0 flex-1 flex-col">
        {compact && (
          <header className="flex shrink-0 items-center gap-3 border-b px-2 py-2">
            <Button variant="ghost" size="icon-sm" aria-label="Открыть меню" onClick={() => setMenu(true)}><Menu /></Button>
            {brand}
            <div className="ml-auto w-full max-w-56">{search}</div>
          </header>
        )}
        <div className={isToday ? 'min-h-0 flex-1 overflow-hidden' : 'min-h-0 flex-1 overflow-y-auto'}>
          {page === 'day' && <VariantTimeline key={dayVisit} {...variantProps} />}
          {page === 'variants' && <VariantsPage {...variantProps} />}
          {page === 'week' && (
            <div className="px-8 py-7">
              <PageWeek query={query} />
            </div>
          )}
          {page === 'attention' && (
            <div className="px-8 py-7">
              <PageAttention query={query} />
            </div>
          )}
          {page === 'frames' && (
            <div className="px-8 py-7">
              <PageTimeline query={query} />
            </div>
          )}
          {page === 'focus' && (
            <div className="px-8 py-7">
              <PageFocus
                query={query}
                session={session}
                intention={intention}
                onIntentionChange={setIntention}
                onStart={startSession}
                onStop={stopSession}
                onToggleSession={toggleSession}
              />
            </div>
          )}
          {page === 'meetings' && (
            <div className="px-8 py-7">
              <PageMeetings query={query} onOpenInDay={openInDay} />
            </div>
          )}
          {page === 'settings' && (
            <div className="px-8 py-7">
              <PageSettings />
            </div>
          )}
        </div>
      </main>
    </div>
  )
}
