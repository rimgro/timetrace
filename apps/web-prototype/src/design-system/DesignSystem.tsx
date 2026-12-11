import { useEffect, useMemo, useState, type ReactNode } from 'react'
import {
  ArrowLeft,
  Camera,
  Check,
  Copy,
  Info,
  Lock,
  Pause,
  Plus,
  RotateCcw,
  Save,
  Search,
  Trash2,
} from 'lucide-react'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Avatar, AvatarFallback } from '@/components/ui/avatar'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Select } from '@/components/ui/select'
import { Separator } from '@/components/ui/separator'
import { Skeleton } from '@/components/ui/skeleton'
import { Slider } from '@/components/ui/slider'
import { Switch } from '@/components/ui/switch'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { Textarea } from '@/components/ui/textarea'
import { cn } from '@/lib/utils'
import {
  ACCENT_SWATCHES,
  BACKGROUND_SWATCHES,
  CATEGORY_PALETTES,
  FONT_OPTIONS,
  GOOGLE_FONTS_URL,
  LS_CURRENT,
  LS_SAVED,
  MONO_OPTIONS,
  PRESETS,
  cssVariables,
  displayStack,
  exportCss,
  exportJson,
  fontStack,
  isLight,
  monoStack,
  normalizeHex,
  type CategoryKey,
  type DsTheme,
  type SavedTheme,
} from './tokens'

// ── Метаданные категорий блоков календаря ─────────────────────────────────────

const CATEGORY_META: Record<CategoryKey, { name: string }> = {
  work: { name: 'Работа' },
  personal: { name: 'Личное' },
  distraction: { name: 'Отвлечение' },
  idle: { name: 'Пауза' },
  system: { name: 'Система' },
  meeting: { name: 'Созвоны' },
}
const CATEGORY_KEYS = Object.keys(CATEGORY_META) as CategoryKey[]

// ── Демо-день для календаря ────────────────────────────────────────────────────

interface SampleBlock {
  id: string
  title: string
  cat: CategoryKey
  startMin: number
  endMin: number
  state?: 'provisional'
  locked?: boolean
  summary: string
}
const DAY_START = 9 * 60
const DAY_END = 18 * 60
const NOW_MIN = 17 * 60 + 52
const SAMPLE_BLOCKS: SampleBlock[] = [
  { id: 'b1', title: 'journal/worker.rs', cat: 'work', startMin: 9 * 60, endMin: 10 * 60, locked: true, summary: 'Разобрал, как worker обрабатывает окно за 15 минут.' },
  { id: 'b2', title: 'Рабочий чат', cat: 'personal', startMin: 10 * 60, endMin: 10 * 60 + 15, summary: 'Короткий обмен с командой про релиз.' },
  { id: 'b3', title: 'Day timeline: макет', cat: 'work', startMin: 10 * 60 + 30, endMin: 11 * 60, summary: 'Макет вертикальной ленты дня в Figma.' },
  { id: 'b4', title: 'Пауза у экрана', cat: 'idle', startMin: 11 * 60, endMin: 11 * 60 + 12, summary: 'Кадры идут, активности нет.' },
  { id: 'b5', title: 'evidence.rs', cat: 'work', startMin: 11 * 60 + 15, endMin: 12 * 60 + 30, summary: 'Собрал evidence pack: кадры, окно, URL и текст экрана.' },
  { id: 'b6', title: 'Обед', cat: 'personal', startMin: 13 * 60, endMin: 13 * 60 + 30, summary: 'Обед и короткая прогулка.' },
  { id: 'b7', title: 'Созвон: релиз 0.2', cat: 'meeting', startMin: 13 * 60 + 45, endMin: 14 * 60 + 30, summary: 'Обсудили, что уходит в релиз 0.2.' },
  { id: 'b8', title: 'YouTube: GUI frameworks', cat: 'distraction', startMin: 14 * 60 + 30, endMin: 15 * 60, summary: 'Видео вне запланированной работы.' },
  { id: 'b9', title: 'desktop: main.rs', cat: 'work', startMin: 15 * 60, endMin: 16 * 60 + 30, summary: 'Собрал сцены Rune-клиента по фикстуре.' },
  { id: 'b10', title: 'Ревью journal worker', cat: 'work', startMin: 16 * 60 + 45, endMin: 17 * 60 + 52, state: 'provisional', summary: 'Повторный проход по worker.rs, ещё не финализирован.' },
]
const WEEK_SAMPLE: { day: string; bars: { cat: CategoryKey; h: number; label: string }[] }[] = [
  { day: 'Пн', bars: [{ cat: 'work', h: 52, label: 'Код' }, { cat: 'meeting', h: 26, label: 'Созвон' }, { cat: 'personal', h: 30, label: 'Чат' }] },
  { day: 'Вт', bars: [{ cat: 'work', h: 70, label: 'Код' }, { cat: 'distraction', h: 22, label: 'Видео' }, { cat: 'idle', h: 18, label: 'Пауза' }] },
  { day: 'Ср', bars: [{ cat: 'work', h: 44, label: 'Дизайн' }, { cat: 'work', h: 58, label: 'Код' }, { cat: 'personal', h: 24, label: 'Обед' }] },
  { day: 'Чт', bars: [{ cat: 'meeting', h: 34, label: 'Созвон' }, { cat: 'work', h: 64, label: 'Код' }, { cat: 'system', h: 20, label: 'Фон' }] },
  { day: 'Пт', bars: [{ cat: 'work', h: 60, label: 'Релиз' }, { cat: 'distraction', h: 28, label: 'Отвлечение' }] },
]

function fmtTime(min: number): string {
  return `${String(Math.floor(min / 60)).padStart(2, '0')}:${String(min % 60).padStart(2, '0')}`
}

// ── Маленькие кирпичики доски ──────────────────────────────────────────────────

function Section({ title, children }: { title: ReactNode; children: ReactNode }) {
  return (
    <Card>
      <CardHeader className="pb-1">
        <CardTitle className="text-base">{title}</CardTitle>
      </CardHeader>
      <CardContent className="pl-5">{children}</CardContent>
    </Card>
  )
}

function GroupLabel({ children }: { children: ReactNode }) {
  return <p className="text-muted-foreground mb-2 text-sm font-medium">{children}</p>
}

function SwatchButton({
  color,
  active,
  title,
  onClick,
}: {
  color: string
  active?: boolean
  title: string
  onClick: () => void
}) {
  return (
    <button
      type="button"
      title={title}
      onClick={onClick}
      className={cn(
        'flex size-8 cursor-pointer items-center justify-center rounded-md border transition-transform hover:scale-105',
        active && 'ring-2 ring-white/80 ring-offset-2 ring-offset-black',
      )}
      style={{ background: color, color: isLight(color) ? '#000' : '#fff' }}
    >
      {active && <Check className="size-4" />}
    </button>
  )
}

function ColorInput({ value, onChange, label }: { value: string; onChange: (hex: string) => void; label: string }) {
  return (
    <label
      title={`${label}: ${value}`}
      className="relative h-9 w-11 shrink-0 cursor-pointer overflow-hidden rounded-md border"
      style={{ background: value }}
    >
      <input type="color" value={normalizeHex(value) ?? '#000000'} onChange={(e) => onChange(e.target.value.toUpperCase())} className="absolute inset-0 cursor-pointer opacity-0" />
    </label>
  )
}

// ── Загрузка состояния ─────────────────────────────────────────────────────────

function loadCurrent(): DsTheme {
  try {
    const raw = localStorage.getItem(LS_CURRENT)
    if (raw) {
      const parsed = JSON.parse(raw) as DsTheme
      if (parsed && typeof parsed.accent === 'string' && parsed.categories) return { ...PRESETS[0], ...parsed }
    }
  } catch {
    /* localStorage недоступен — дефолт */
  }
  return { ...PRESETS[0], presetId: PRESETS[0].id }
}

function loadSaved(): SavedTheme[] {
  try {
    const raw = localStorage.getItem(LS_SAVED)
    if (raw) {
      const parsed = JSON.parse(raw) as SavedTheme[]
      if (Array.isArray(parsed)) return parsed.filter((v) => v && typeof v.accent === 'string').map((v) => ({ ...PRESETS[0], ...v }))
    }
  } catch {
    /* пусто */
  }
  return []
}

// ── Страница ───────────────────────────────────────────────────────────────────

export default function DesignSystem() {
  const [theme, setTheme] = useState<DsTheme>(loadCurrent)
  const [saved, setSaved] = useState<SavedTheme[]>(loadSaved)
  const [variantName, setVariantName] = useState('')
  const [accentDraft, setAccentDraft] = useState(theme.accent)
  const [copied, setCopied] = useState<string | null>(null)

  // демо-состояния внутри доски
  const [recording, setRecording] = useState(true)
  const [lockBlock, setLockBlock] = useState(true)
  const [showDistraction, setShowDistraction] = useState(false)
  const [radioCat, setRadioCat] = useState('work')
  const [sliderVal, setSliderVal] = useState(68)
  const [selectCat, setSelectCat] = useState('work')
  const [selectedBlockId, setSelectedBlockId] = useState('b5')
  const [demoInput, setDemoInput] = useState('')

  useEffect(() => {
    localStorage.setItem(LS_CURRENT, JSON.stringify(theme))
  }, [theme])

  useEffect(() => {
    localStorage.setItem(LS_SAVED, JSON.stringify(saved))
  }, [saved])

  useEffect(() => {
    const id = 'timetrace-ds-fonts'
    if (!document.getElementById(id)) {
      const link = document.createElement('link')
      link.id = id
      link.rel = 'stylesheet'
      link.href = GOOGLE_FONTS_URL
      document.head.appendChild(link)
    }
    document.documentElement.classList.add('dark')
    return () => document.documentElement.classList.remove('dark')
  }, [])

  // Базовый размер текста: rem-шкала интерфейса едет за font-size на :root.
  useEffect(() => {
    const root = document.documentElement
    const prev = root.style.fontSize
    root.style.fontSize = `${theme.baseFontPx ?? 16}px`
    return () => {
      root.style.fontSize = prev
    }
  }, [theme.baseFontPx])

  useEffect(() => setAccentDraft(theme.accent), [theme.accent])

  const accent = normalizeHex(theme.accent) ?? '#A3E635'
  const onAccent = isLight(accent) ? '#000000' : '#FFFFFF'
  const disp = displayStack(theme)
  const mono = monoStack(theme.mono)
  const cssText = useMemo(() => exportCss(theme), [theme])
  const selectedBlock = SAMPLE_BLOCKS.find((b) => b.id === selectedBlockId) ?? SAMPLE_BLOCKS[0]

  function update(patch: Partial<DsTheme>) {
    setTheme((t) => ({ ...t, ...patch, presetId: undefined }))
  }

  function applyPreset(p: (typeof PRESETS)[number]) {
    setTheme({ ...p, presetId: p.id, categories: { ...p.categories } })
  }

  function saveVariant() {
    const name = variantName.trim() || `Вариант ${saved.length + 1}`
    setSaved((prev) => [{ ...theme, categories: { ...theme.categories }, id: `${Date.now()}`, name }, ...prev])
    setVariantName('')
  }

  async function copyText(text: string, key: string) {
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      const ta = document.createElement('textarea')
      ta.value = text
      document.body.appendChild(ta)
      ta.select()
      document.execCommand('copy')
      ta.remove()
    }
    setCopied(key)
    window.setTimeout(() => setCopied((k) => (k === key ? null : k)), 1600)
  }

  const vars = cssVariables(theme)
  const pct = (min: number) => ((min - DAY_START) / (DAY_END - DAY_START)) * 100

  const controlCard = 'space-y-5'

  return (
    <div
      className="ds-scope bg-background text-foreground min-h-screen"
      style={{ ...vars, fontFamily: fontStack(theme.sans) } as React.CSSProperties}
    >
      <style>{`
        .ds-scope [data-slot="card"] { border-radius: calc(var(--radius) + 4px); }
        .ds-scope [data-slot="tabs-list"] { border-radius: var(--radius); }
        .ds-scope ::selection { background: ${accent}; color: ${onAccent}; }
      `}</style>

      {/* ── Шапка ─────────────────────────────────────────────────────────── */}
      <header className="bg-background/80 sticky top-0 z-40 border-b backdrop-blur">
        <div className="mx-auto flex max-w-[1520px] flex-wrap items-center gap-3 px-4 py-3 sm:px-6">
          <div className="min-w-0">
            <p className="truncate text-base font-semibold tracking-tight" style={{ fontFamily: disp }}>
              Дизайн-система Timetrace
            </p>
          </div>
          <code className="text-muted-foreground border rounded-md px-2 py-1 text-[11px]" style={{ fontFamily: mono }}>
            #/design-system
          </code>
          <div className="ml-auto flex flex-wrap items-center gap-2">
            <Button variant="outline" size="sm" onClick={() => applyPreset(PRESETS[0])}>
              <RotateCcw /> Сбросить к пресету
            </Button>
            <Button size="sm" onClick={() => copyText(cssText, 'css')}>
              {copied === 'css' ? <Check /> : <Copy />}
              {copied === 'css' ? 'Скопировано' : 'Копировать CSS'}
            </Button>
            <a
              href="#/"
              className="hover:bg-accent inline-flex h-8 items-center gap-1.5 rounded-md border px-3 text-[13px] font-medium transition-colors"
            >
              <ArrowLeft className="size-4" /> К вариантам экрана
            </a>
          </div>
        </div>
      </header>

      <div className="mx-auto grid max-w-[1520px] items-start gap-6 px-4 py-6 sm:px-6 xl:grid-cols-[330px_minmax(0,1fr)]">
        {/* ── Панель управления ─────────────────────────────────────────────── */}
        <aside className="no-scrollbar space-y-4 xl:sticky xl:top-[76px] xl:max-h-[calc(100vh-92px)] xl:overflow-y-auto xl:pb-2">
          <Card>
            <CardHeader className="pb-1">
              <CardTitle className="text-sm">Пресеты темы</CardTitle>
            </CardHeader>
            <CardContent className="grid gap-2">
              {PRESETS.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => applyPreset(p)}
                  className={cn(
                    'flex cursor-pointer items-center gap-3 rounded-lg border px-3 py-2.5 text-left transition-colors',
                    theme.presetId === p.id ? 'border-white/40 bg-white/10' : 'hover:bg-accent',
                  )}
                >
                  <span className="flex -space-x-1.5">
                    <span className="size-5 rounded-full border border-black" style={{ background: p.background }} />
                    <span className="size-5 rounded-full border border-black" style={{ background: p.accent }} />
                    <span className="size-5 rounded-full border border-black" style={{ background: p.categories.work }} />
                  </span>
                  <span className="block min-w-0 truncate text-sm font-medium">{p.name}</span>
                </button>
              ))}
            </CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-1">
              <CardTitle className="text-sm">Акцент и фон</CardTitle>
            </CardHeader>
            <CardContent className={controlCard}>
              <div>
                <GroupLabel>Акцент интерфейса</GroupLabel>
                <div className="flex items-center gap-2">
                  <ColorInput label="Акцент" value={accent} onChange={(hex) => update({ accent: hex })} />
                  <Input
                    value={accentDraft}
                    onChange={(e) => {
                      setAccentDraft(e.target.value)
                      const n = normalizeHex(e.target.value)
                      if (n) update({ accent: n })
                    }}
                    className="uppercase"
                    style={{ fontFamily: mono }}
                    spellCheck={false}
                  />
                </div>
                <div className="mt-2.5 flex flex-wrap gap-2">
                  {ACCENT_SWATCHES.map((c) => (
                    <SwatchButton key={c} color={c} title={c} active={c.toUpperCase() === accent} onClick={() => update({ accent: c })} />
                  ))}
                </div>
              </div>

              <Separator />

              <div>
                <GroupLabel>Фон приложения</GroupLabel>
                <div className="flex flex-wrap gap-2">
                  {BACKGROUND_SWATCHES.map((c) => (
                    <SwatchButton
                      key={c}
                      color={c}
                      title={c}
                      active={c.toUpperCase() === (normalizeHex(theme.background) ?? '')}
                      onClick={() => update({ background: c })}
                    />
                  ))}
                </div>
                <p className="text-muted-foreground mt-2 text-xs tabular-nums" style={{ fontFamily: mono }}>
                  {normalizeHex(theme.background)}
                </p>
              </div>

              <div>
                <div className="flex items-baseline justify-between">
                  <GroupLabel>Линии</GroupLabel>
                  <span className="text-xs tabular-nums" style={{ fontFamily: mono }}>
                    белый {theme.borderOpacity}%
                  </span>
                </div>
                <Slider
                  min={4}
                  max={24}
                  step={1}
                  value={theme.borderOpacity}
                  onChange={(e) => update({ borderOpacity: Number(e.target.value) })}
                  aria-label="Непрозрачность границ"
                />
              </div>

              <div className="flex items-center justify-between gap-3">
                <Label htmlFor="ds-glow">Свечение акцента</Label>
                <Switch id="ds-glow" checked={theme.glow} onCheckedChange={(v) => update({ glow: v })} />
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-1">
              <CardTitle className="text-sm">Скругления</CardTitle>
            </CardHeader>
            <CardContent>
              <div className="flex items-baseline justify-between">
                <GroupLabel>Радиус</GroupLabel>
                <span className="text-xs tabular-nums" style={{ fontFamily: mono }}>
                  {theme.radiusPx}px
                </span>
              </div>
              <Slider
                min={0}
                max={24}
                step={1}
                value={theme.radiusPx}
                onChange={(e) => update({ radiusPx: Number(e.target.value) })}
                aria-label="Базовый радиус"
              />
              <div className="mt-3 flex items-end gap-3">
                {[0, 6, 12, 20].map((r) => (
                  <div key={r} className="flex flex-col items-center gap-1">
                    <div className="border bg-white/10" style={{ width: 36, height: 28, borderRadius: r }} />
                    <span className="text-muted-foreground text-[10px]" style={{ fontFamily: mono }}>
                      {r}px
                    </span>
                  </div>
                ))}
                <div className="border bg-white/10 ml-auto" style={{ width: 44, height: 28, borderRadius: theme.radiusPx }} />
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-1">
              <CardTitle className="text-sm">Шрифты</CardTitle>
            </CardHeader>
            <CardContent className="grid gap-4">
              <div>
                <GroupLabel>Основной</GroupLabel>
                <Select value={theme.sans} onChange={(e) => update({ sans: e.target.value as DsTheme['sans'] })} aria-label="Основной шрифт">
                  {FONT_OPTIONS.filter((f) => !f.displayOnly).map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.name}
                    </option>
                  ))}
                </Select>
              </div>
              <div>
                <GroupLabel>Заголовки</GroupLabel>
                <Select
                  value={theme.display}
                  onChange={(e) => update({ display: e.target.value as DsTheme['display'] })}
                  aria-label="Шрифт заголовков"
                >
                  <option value="sans">Как основной</option>
                  {FONT_OPTIONS.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.name}
                    </option>
                  ))}
                </Select>
              </div>
              <div>
                <GroupLabel>Моноширинный</GroupLabel>
                <Select value={theme.mono} onChange={(e) => update({ mono: e.target.value as DsTheme['mono'] })} aria-label="Моноширинный шрифт">
                  {MONO_OPTIONS.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.name}
                    </option>
                  ))}
                </Select>
                <p className="mt-1.5 text-sm tabular-nums" style={{ fontFamily: mono }}>
                  17:52 · 2 ч 15 мин · 1083 кадра
                </p>
              </div>
              <div>
                <div className="flex items-baseline justify-between">
                  <GroupLabel>Размер текста</GroupLabel>
                  <span className="text-xs tabular-nums" style={{ fontFamily: mono }}>
                    {theme.baseFontPx ?? 16}px
                  </span>
                </div>
                <Slider
                  min={14}
                  max={20}
                  step={1}
                  value={theme.baseFontPx ?? 16}
                  onChange={(e) => update({ baseFontPx: Number(e.target.value) })}
                  aria-label="Базовый размер текста"
                />
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-1">
              <CardTitle className="text-sm">Цвета блоков календаря</CardTitle>
            </CardHeader>
            <CardContent className="grid gap-4">
              <div className="flex flex-wrap gap-1.5">
                {CATEGORY_PALETTES.map((p) => (
                  <Button
                    key={p.id}
                    size="sm"
                    variant="outline"
                    onClick={() => update({ categories: { ...p.palette } })}
                  >
                    {p.name}
                  </Button>
                ))}
              </div>
              <div className="grid gap-2.5">
                {CATEGORY_KEYS.map((key) => (
                  <div key={key} className="flex items-center gap-2.5">
                    <ColorInput
                      label={CATEGORY_META[key].name}
                      value={theme.categories[key]}
                      onChange={(hex) => update({ categories: { ...theme.categories, [key]: hex } })}
                    />
                    <span className="text-sm">{CATEGORY_META[key].name}</span>
                    <button
                      type="button"
                      title="Скопировать HEX"
                      onClick={() => copyText(theme.categories[key].toUpperCase(), `hex-${key}`)}
                      className="text-muted-foreground hover:text-foreground ml-auto flex cursor-pointer items-center gap-1 text-xs tabular-nums transition-colors"
                      style={{ fontFamily: mono }}
                    >
                      {theme.categories[key].toUpperCase()}
                      {copied === `hex-${key}` ? <Check className="size-3.5" /> : <Copy className="size-3.5" />}
                    </button>
                  </div>
                ))}
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-1">
              <CardTitle className="text-sm">Мои варианты</CardTitle>
            </CardHeader>
            <CardContent className="grid gap-3">
              <div className="flex gap-2">
                <Input
                  value={variantName}
                  onChange={(e) => setVariantName(e.target.value)}
                  onKeyDown={(e) => e.key === 'Enter' && saveVariant()}
                  placeholder="Название варианта…"
                />
                <Button size="sm" className="h-9 shrink-0" onClick={saveVariant}>
                  <Save /> Сохранить
                </Button>
              </div>
              {saved.length === 0 ? null : (
                <div className="grid gap-1.5">
                  {saved.map((v) => (
                    <div
                      key={v.id}
                      className="hover:bg-accent group flex items-center gap-2.5 rounded-lg border px-2.5 py-2 transition-colors"
                    >
                      <button type="button" className="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5 text-left" onClick={() => setTheme({ ...v, categories: { ...v.categories } })}>
                        <span className="flex -space-x-1.5">
                          <span className="size-4.5 rounded-full border border-black" style={{ background: v.background }} />
                          <span className="size-4.5 rounded-full border border-black" style={{ background: v.accent }} />
                          <span className="size-4.5 rounded-full border border-black" style={{ background: v.categories.work }} />
                        </span>
                        <span className="truncate text-sm">{v.name}</span>
                      </button>
                      <button
                        type="button"
                        title="Удалить вариант"
                        aria-label={`Удалить ${v.name}`}
                        onClick={() => setSaved((prev) => prev.filter((x) => x.id !== v.id))}
                        className="text-muted-foreground hover:text-foreground cursor-pointer p-1 transition-colors"
                      >
                        <Trash2 className="size-4" />
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </CardContent>
          </Card>
        </aside>

        {/* ── Доска ─────────────────────────────────────────────────────────── */}
        <main className="min-w-0 space-y-5">
          {/* Тема */}
          <Section title="Тема">
            <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_300px]">
              <div className="grid gap-3.5">
                <div className="mt-1 flex flex-wrap gap-1.5">
                  {[
                    `фон ${normalizeHex(theme.background)}`,
                    `акцент ${accent}`,
                    `радиус ${theme.radiusPx}px`,
                    `линии ${theme.borderOpacity}%`,
                    `текст ${theme.baseFontPx ?? 16}px`,
                    FONT_OPTIONS.find((f) => f.id === theme.sans)?.name,
                    theme.glow ? 'свечение вкл' : 'без эффектов',
                  ].map((chip) => (
                    <span key={chip} className="bg-muted text-muted-foreground rounded-full px-2.5 py-1 text-[11px] tabular-nums" style={{ fontFamily: mono }}>
                      {chip}
                    </span>
                  ))}
                </div>
              </div>

              <div
                className="border bg-black/50 p-4 transition-shadow duration-300"
                style={{
                  borderRadius: theme.radiusPx + 4,
                  boxShadow: theme.glow ? `0 0 42px 2px ${accent}55, inset 0 0 24px ${accent}22` : undefined,
                }}
              >
                <p className="text-sm font-medium" style={{ fontFamily: disp }}>
                  Ревью journal worker
                </p>
                <p className="text-muted-foreground mt-1 text-xs tabular-nums" style={{ fontFamily: mono }}>
                  16:45–17:52
                </p>
                <Progress value={sliderVal} className="mt-3" />
                <div className="mt-3.5 flex flex-wrap gap-1.5">
                  <Button size="sm">Продолжить</Button>
                  <Button size="sm" variant="outline">
                    <Pause /> Пауза
                  </Button>
                </div>
                <div className="mt-3.5 flex items-center gap-1.5">
                  {CATEGORY_KEYS.map((k) => (
                    <span key={k} title={CATEGORY_META[k].name} className="size-2.5 rounded-full" style={{ background: theme.categories[k] }} />
                  ))}
                </div>
              </div>
            </div>
          </Section>

          {/* Типографика */}
          <Section title="Типографика">
            <div className="grid gap-6">
              <div>
                <p className="leading-none font-bold tracking-tight text-4xl text-pretty sm:text-5xl" style={{ fontFamily: disp }}>
                  Время в фокусе
                </p>
              </div>
              <Separator />
              <div className="grid gap-4 sm:grid-cols-2">
                <div className="grid gap-3">
                  <p className="text-2xl leading-tight font-semibold tracking-tight" style={{ fontFamily: disp }}>
                    evidence.rs: evidence pack
                  </p>
                  <p className="text-lg leading-snug font-medium">evidence pack за 15 минут</p>
                  <p className="text-base leading-relaxed text-pretty">
                    Собрал кадры, окно, URL и текст экрана в один JSON для LLM. Frames доступны через /v1/frames.
                  </p>
                  <p className="text-sm text-pretty">
                    Кадры идут, текст не меняется. Пятнадцатиминутные карточки собираются в блоки.
                  </p>
                  <p className="text-muted-foreground text-sm text-pretty">evidence pack собирается до вызова LLM</p>
                </div>
                <div className="grid content-start gap-3">
                  <p className="text-3xl font-semibold tracking-tight tabular-nums" style={{ fontFamily: disp }}>
                    2 ч 15 мин
                  </p>
                  <p className="text-xl tabular-nums" style={{ fontFamily: mono }}>
                    17:52 · 1083 кадра
                  </p>
                  <p className="text-sm tabular-nums" style={{ fontFamily: mono }}>
                    09:00–10:00 · 20 с назад
                  </p>
                  <p className="text-sm">
                    <a href="#/design-system" className="font-medium underline underline-offset-4" style={{ color: accent }}>
                      открыть инспектор блока
                    </a>
                  </p>
                </div>
              </div>
            </div>
          </Section>

          {/* Кнопки */}
          <Section title="Кнопки">
            <div className="grid gap-5 md:grid-cols-2">
              <div>
                <GroupLabel>Варианты</GroupLabel>
                <div className="flex flex-wrap items-center gap-2">
                  <Button>По умолчанию</Button>
                  <Button variant="secondary">Вторичная</Button>
                  <Button variant="outline">Контурная</Button>
                  <Button variant="ghost">Прозрачная</Button>
                </div>
              </div>
              <div>
                <GroupLabel>С иконками и размерами</GroupLabel>
                <div className="flex flex-wrap items-center gap-2">
                  <Button size="sm">
                    <Plus /> Создать блок
                  </Button>
                  <Button variant="outline" size="sm">
                    <Pause /> Пауза
                  </Button>
                  <Button variant="ghost" size="icon-sm" title="Поиск">
                    <Search />
                  </Button>
                  <Button variant="outline" size="icon" title="Камера">
                    <Camera />
                  </Button>
                  <Button disabled>Недоступна</Button>
                </div>
              </div>
            </div>
          </Section>

          {/* Формы */}
          <Section title="Формы и ввод">
            <div className="grid gap-6 md:grid-cols-2">
              <div className="grid content-start gap-4">
                <div>
                  <Label htmlFor="ds-name" className="mb-1.5">
                    Название блока
                  </Label>
                  <Input id="ds-name" value={demoInput} onChange={(e) => setDemoInput(e.target.value)} placeholder="Что это было?" />
                </div>
                <div>
                  <Label className="mb-1.5">Поиск по дню</Label>
                  <div className="relative">
                    <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
                    <Input className="pl-8" placeholder="код, созвон, YouTube…" />
                  </div>
                </div>
                <div>
                  <Label htmlFor="ds-note" className="mb-1.5">
                    Заметка к блоку
                  </Label>
                  <Textarea id="ds-note" placeholder="Пара слов для будущего себя…" defaultValue="locked-карточки не перезаписывать" />
                </div>
                <div>
                  <Label className="mb-1.5">Категория</Label>
                  <Select value={selectCat} onChange={(e) => setSelectCat(e.target.value)} aria-label="Категория блока">
                    {CATEGORY_KEYS.map((k) => (
                      <option key={k} value={k}>
                        {CATEGORY_META[k].name}
                      </option>
                    ))}
                  </Select>
                </div>
                <div>
                  <Label className="mb-1.5">Отключённое поле</Label>
                  <Input disabled placeholder="evidence pack собирается…" />
                </div>
              </div>

              <div className="grid content-start gap-5">
                <div className="flex items-center justify-between gap-3">
                  <div>
                    <Label htmlFor="ds-rec">Запись активна</Label>
                    <p className="text-muted-foreground mt-1 flex items-center gap-1.5 text-xs">
                      <span className={cn('size-1.5 rounded-full', recording ? 'animate-pulse' : 'bg-zinc-600')} style={recording ? { background: accent } : undefined} />
                      {recording ? '20 с назад' : 'Пауза'}
                    </p>
                  </div>
                  <Switch id="ds-rec" checked={recording} onCheckedChange={setRecording} />
                </div>

                <Separator />

                <div className="grid gap-2.5">
                  <label className="flex cursor-pointer items-center gap-2.5 text-sm">
                    <Checkbox checked={lockBlock} onCheckedChange={setLockBlock} /> Закрепить блок
                  </label>
                  <label className="flex cursor-pointer items-center gap-2.5 text-sm">
                    <Checkbox checked={showDistraction} onCheckedChange={setShowDistraction} /> Показывать отвлечения внутри рабочих
                    блоков
                  </label>
                </div>

                <Separator />

                <div>
                  <GroupLabel>Категория блока</GroupLabel>
                  <RadioGroup value={radioCat} onValueChange={setRadioCat}>
                    {(['work', 'personal', 'distraction'] as CategoryKey[]).map((k) => (
                      <label key={k} className="flex cursor-pointer items-center gap-2.5 text-sm">
                        <RadioGroupItem value={k} />
                        <span className="size-2 rounded-full" style={{ background: theme.categories[k] }} />
                        {CATEGORY_META[k].name}
                      </label>
                    ))}
                  </RadioGroup>
                </div>

                <div>
                  <div className="mb-1.5 flex items-baseline justify-between">
                    <Label htmlFor="ds-slider">Прогресс разбора дня</Label>
                    <span className="text-xs tabular-nums" style={{ fontFamily: mono }}>
                      {sliderVal}%
                    </span>
                  </div>
                  <Slider id="ds-slider" min={0} max={100} value={sliderVal} onChange={(e) => setSliderVal(Number(e.target.value))} />
                  <Progress value={sliderVal} className="mt-3" />
                </div>
              </div>
            </div>
          </Section>

          {/* Вкладки */}
          <Section title="Вкладки, бейджи и обратная связь">
            <div className="grid gap-6 lg:grid-cols-2">
              <div>
                <Tabs defaultValue="day">
                  <TabsList>
                    <TabsTrigger value="day">День</TabsTrigger>
                    <TabsTrigger value="week">Неделя</TabsTrigger>
                    <TabsTrigger value="focus">Фокус</TabsTrigger>
                  </TabsList>
                  <TabsContent value="day">
                    <p className="text-sm text-pretty">
                      desktop-клиент, 15:00–16:30
                    </p>
                  </TabsContent>
                  <TabsContent value="week">
                    <p className="text-sm text-pretty">Вт: код и видео. Пт: релиз.</p>
                  </TabsContent>
                  <TabsContent value="focus">
                    <p className="text-sm text-pretty">Фокус-блоки от 45 минут: evidence, desktop и ревью worker.</p>
                  </TabsContent>
                </Tabs>

                <Separator className="my-5" />

                <GroupLabel>Скелетон</GroupLabel>
                <div className="flex items-start gap-3">
                  <Skeleton className="size-10 shrink-0 rounded-full" />
                  <div className="flex-1 space-y-2">
                    <Skeleton className="h-3.5 w-2/5" />
                    <Skeleton className="h-3.5 w-full" />
                    <Skeleton className="h-3.5 w-3/4" />
                  </div>
                </div>
              </div>

              <div className="grid content-start gap-5">
                <div>
                  <GroupLabel>Бейджи</GroupLabel>
                  <div className="flex flex-wrap gap-1.5">
                    <Badge>По умолчанию</Badge>
                    <Badge variant="secondary">Вторичный</Badge>
                    <Badge variant="outline">Контур</Badge>
                    <Badge variant="ghost">Прозрачный</Badge>
                    {CATEGORY_KEYS.map((k) => (
                      <Badge key={k} variant="outline" className="font-normal">
                        <span className="size-1.5 rounded-full" style={{ background: theme.categories[k] }} />
                        {CATEGORY_META[k].name}
                      </Badge>
                    ))}
                    <Badge variant="secondary">
                      <Lock className="size-3" /> закреплено
                    </Badge>
                  </div>
                </div>

                <Alert>
                  <Info />
                  <AlertTitle>Запись идёт</AlertTitle>
                  <AlertDescription>Кадр 20 с назад</AlertDescription>
                </Alert>
                <Alert variant="destructive">
                  <Info />
                  <AlertTitle>Окно не обработано</AlertTitle>
                  <AlertDescription>failedWindows: 1.</AlertDescription>
                </Alert>

                <div>
                  <GroupLabel>Аватары</GroupLabel>
                  <div className="flex items-center">
                    {[
                      ['АК', accent, onAccent],
                      ['МШ', theme.categories.meeting, '#000'],
                      ['+3', '#26262B', '#FAFAFA'],
                    ].map(([text, bg, fg]) => (
                      <Avatar key={text} className="ring-background -ml-2 size-9 ring-2 first:ml-0">
                        <AvatarFallback style={{ background: bg as string, color: fg as string }}>{text}</AvatarFallback>
                      </Avatar>
                    ))}
                  </div>
                </div>
              </div>
            </div>
          </Section>

          {/* Карточка */}
          <Section title="Карточка блока">
            <div className="grid gap-4 md:grid-cols-2">
              <Card>
                <CardHeader>
                  <div className="flex items-center justify-between gap-2">
                    <Badge variant="outline" className="font-normal">
                      <span className="size-1.5 rounded-full" style={{ background: theme.categories.work }} />
                      Работа
                    </Badge>
                    <span className="text-muted-foreground text-xs tabular-nums" style={{ fontFamily: mono }}>
                      11:15–12:30
                    </span>
                  </div>
                  <CardTitle className="pt-1">evidence.rs</CardTitle>
                  <CardDescription className="text-pretty">
                    Собрал кадры, окно, URL и текст экрана в один JSON для LLM.
                  </CardDescription>
                </CardHeader>
                <CardContent>
                  <ul className="grid gap-1.5 text-[13px]">
                    {['image/* дедуплицируется по contentHash', 'frames доступны через /v1/frames', 'search: FTS5 по frame text'].map((f) => (
                      <li key={f} className="flex gap-2">
                        <span className="mt-1.5 size-1 shrink-0 rounded-full bg-white/40" />
                        <span>{f}</span>
                      </li>
                    ))}
                  </ul>
                  <Separator className="my-4" />
                  <div className="flex items-center gap-2">
                    <Button size="sm" variant="secondary">
                      <Camera /> Открыть кадры
                    </Button>
                    <Button size="sm" variant="ghost">
                      <Lock /> Закрепить
                    </Button>
                    <span className="text-muted-foreground ml-auto text-[11px]" style={{ fontFamily: mono }}>
                      5 карточек
                    </span>
                  </div>
                </CardContent>
              </Card>

              <Card>
                <CardHeader>
                  <CardDescription>Активная работа за день</CardDescription>
                  <CardTitle className="text-3xl tabular-nums" style={{ fontFamily: disp }}>
                    6 ч 12 мин
                  </CardTitle>
                </CardHeader>
                <CardContent>
                  <Progress value={sliderVal} />
                  <div className="mt-3 flex items-center justify-between text-xs">
                    <span className="text-muted-foreground tabular-nums" style={{ fontFamily: mono }}>
                      отвлечений 32 мин
                    </span>
                    <Badge variant="secondary" style={{ background: `${theme.categories.distraction}26`, color: theme.categories.distraction }}>
                      −8% к вчера
                    </Badge>
                  </div>
                  <Separator className="my-4" />
                  <div className="flex items-center gap-2">
                    <Avatar className="size-8">
                      <AvatarFallback style={{ background: accent, color: onAccent }}>Я</AvatarFallback>
                    </Avatar>
                    <p className="text-sm text-pretty">
                      Цель дня: <span className="font-medium">довести журнал до релиза 0.2</span>
                      <span className="text-muted-foreground block text-xs">уверенность 82%</span>
                    </p>
                  </div>
                </CardContent>
              </Card>
            </div>
          </Section>

          {/* Палитра категорий */}
          <Section title="Палитра категорий блоков">
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {CATEGORY_KEYS.map((k) => {
                const c = theme.categories[k]
                return (
                  <button
                    key={k}
                    type="button"
                    onClick={() => copyText(c.toUpperCase(), `swatch-${k}`)}
                    className="border bg-black/30 cursor-pointer overflow-hidden text-left transition-transform hover:-translate-y-px"
                    style={{ borderRadius: theme.radiusPx }}
                  >
                    <div className="flex h-16 items-end p-2.5" style={{ background: `color-mix(in srgb, ${c} 26%, transparent)` }}>
                      <span
                        className="rounded px-1.5 py-0.5 text-[11px] font-medium"
                        style={{ background: c, color: isLight(c) ? '#000' : '#fff', borderRadius: Math.max(theme.radiusPx / 2, 4) }}
                      >
                        {CATEGORY_META[k].name}
                      </span>
                    </div>
                    <div className="space-y-1 p-3">
                      <div className="flex items-center justify-between">
                        <span className="text-sm font-medium">{CATEGORY_META[k].name}</span>
                        <span className="text-muted-foreground flex items-center gap-1 text-xs tabular-nums" style={{ fontFamily: mono }}>
                          {c.toUpperCase()}
                          {copied === `swatch-${k}` ? <Check className="size-3.5" /> : <Copy className="size-3.5" />}
                        </span>
                      </div>
                    </div>
                  </button>
                )
              })}
            </div>
          </Section>

          {/* Календарь */}
          <Section title="Блоки дня и календаря">
            <div className="grid gap-5">
              <div>
                <div className="mb-1 flex flex-wrap items-baseline justify-between gap-2">
                  <p className="text-sm font-medium">Сегодня, среда, 3 дек</p>
                  <p className="text-muted-foreground text-xs tabular-nums" style={{ fontFamily: mono }}>
                    {fmtTime(NOW_MIN)}
                  </p>
                </div>

                <div className="relative pt-5">
                  {/* линия «сейчас» */}
                  <div className="absolute top-0 bottom-7 w-px" style={{ left: `${pct(NOW_MIN)}%`, background: theme.categories.distraction }}>
                    <span
                      className="absolute top-0 right-1 rounded px-1 text-[10px] tabular-nums"
                      style={{ fontFamily: mono, background: theme.categories.distraction, color: '#000' }}
                    >
                      {fmtTime(NOW_MIN)}
                    </span>
                  </div>

                  <div className="relative h-[68px]">
                    {Array.from({ length: DAY_END / 60 - DAY_START / 60 + 1 }, (_, i) => DAY_START / 60 + i).map((h) => (
                      <span key={h} className="absolute top-0 h-full w-px bg-white/6" style={{ left: `${pct(h * 60)}%` }} />
                    ))}

                    {/* штриховка пустых промежутков */}
                    {SAMPLE_BLOCKS.map((b, i) => {
                      const prevEnd = i === 0 ? b.startMin : SAMPLE_BLOCKS[i - 1].endMin
                      if (b.startMin <= prevEnd) return null
                      return (
                        <div
                          key={`gap-${b.id}`}
                          title={`Пусто ${fmtTime(prevEnd)}–${fmtTime(b.startMin)}`}
                          className="absolute top-1 h-14 opacity-50"
                          style={{
                            left: `${pct(prevEnd)}%`,
                            width: `${pct(b.startMin) - pct(prevEnd)}%`,
                            borderRadius: Math.max(theme.radiusPx / 2, 3),
                            backgroundImage: 'repeating-linear-gradient(45deg, rgb(255 255 255 / 0.13) 0 1px, transparent 1px 7px)',
                          }}
                        />
                      )
                    })}

                    {SAMPLE_BLOCKS.map((b) => {
                      const c = theme.categories[b.cat]
                      const selected = b.id === selectedBlockId
                      return (
                        <button
                          key={b.id}
                          type="button"
                          title={`${b.title} · ${fmtTime(b.startMin)}–${fmtTime(b.endMin)}`}
                          onClick={() => setSelectedBlockId(b.id)}
                          className={cn(
                            'group absolute top-1 h-14 cursor-pointer overflow-hidden px-2 py-1.5 text-left transition-shadow',
                            b.state === 'provisional' && 'border-dashed',
                          )}
                          style={{
                            left: `calc(${pct(b.startMin)}% + 1px)`,
                            width: `calc(${pct(b.endMin) - pct(b.startMin)}% - 3px)`,
                            borderRadius: Math.max(theme.radiusPx - 2, 3),
                            background: `color-mix(in srgb, ${c} ${b.cat === 'idle' ? 10 : 16}%, transparent)`,
                            border: `1px ${b.state === 'provisional' ? 'dashed' : 'solid'} ${c}59`,
                            borderLeft: `3px solid ${c}`,
                            boxShadow: selected ? `0 0 0 2px #fff${theme.glow ? `, 0 0 20px ${c}70` : ''}` : undefined,
                          }}
                        >
                          <span className="flex items-center gap-1 truncate text-[11px] leading-tight font-medium">
                            {b.locked && <Lock className="size-3 shrink-0 opacity-70" />}
                            {b.title}
                          </span>
                          <span className="block truncate text-[10px] text-white/55 tabular-nums" style={{ fontFamily: mono }}>
                            {fmtTime(b.startMin)}–{fmtTime(b.endMin)}
                          </span>
                        </button>
                      )
                    })}
                  </div>

                  <div className="text-muted-foreground mt-1 flex justify-between text-[10px] tabular-nums" style={{ fontFamily: mono }}>
                    {Array.from({ length: DAY_END / 60 - DAY_START / 60 + 1 }, (_, i) => fmtTime((DAY_START / 60 + i) * 60))}
                  </div>
                </div>

                <div className="bg-muted/60 mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 rounded-lg border px-3 py-2.5 text-sm">
                  <span className="size-2.5 shrink-0 rounded-full" style={{ background: theme.categories[selectedBlock.cat] }} />
                  <span className="font-medium">{selectedBlock.title}</span>
                  <span className="text-muted-foreground text-xs tabular-nums" style={{ fontFamily: mono }}>
                    {fmtTime(selectedBlock.startMin)}–{fmtTime(selectedBlock.endMin)}, {CATEGORY_META[selectedBlock.cat].name}
                    {selectedBlock.state === 'provisional' ? ', предварительно' : ''}
                    {selectedBlock.locked ? ', закреплено' : ''}
                  </span>
                  <span className="text-muted-foreground w-full text-[13px] text-pretty sm:w-auto sm:flex-1">{selectedBlock.summary}</span>
                </div>
              </div>

              <Separator />

              <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_340px]">
                <div>
                  <GroupLabel>Неделя</GroupLabel>
                  <div className="grid grid-cols-5 gap-2">
                    {WEEK_SAMPLE.map((d) => (
                      <div key={d.day} className="border bg-black/30 p-2" style={{ borderRadius: theme.radiusPx }}>
                        <p className="mb-2 text-center text-xs font-medium">{d.day}</p>
                        <div className="flex h-36 flex-col justify-end gap-1">
                          {d.bars.map((bar, i) => (
                            <div
                              key={i}
                              title={`${bar.label} · ${CATEGORY_META[bar.cat].name}`}
                              className="flex items-center truncate px-1.5 text-[10px] font-medium"
                              style={{
                                height: bar.h,
                                borderRadius: Math.max(theme.radiusPx / 2, 3),
                                background: `color-mix(in srgb, ${theme.categories[bar.cat]} 18%, transparent)`,
                                borderLeft: `3px solid ${theme.categories[bar.cat]}`,
                                color: '#fff',
                              }}
                            >
                              {bar.label}
                            </div>
                          ))}
                        </div>
                      </div>
                    ))}
                  </div>
                </div>

                <div>
                  <GroupLabel>Чипы блоков</GroupLabel>
                  <div className="flex flex-wrap gap-1.5">
                    {SAMPLE_BLOCKS.slice(0, 6).map((b) => (
                      <button
                        key={b.id}
                        type="button"
                        onClick={() => setSelectedBlockId(b.id)}
                        className={cn('hover:bg-accent flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs transition-colors', b.id === selectedBlockId && 'border-white/50 bg-white/10')}
                        style={{ borderRadius: 999 }}
                      >
                        <span className="size-2 rounded-full" style={{ background: theme.categories[b.cat] }} />
                        {b.title}
                        <span className="text-muted-foreground tabular-nums" style={{ fontFamily: mono }}>
                          {b.endMin - b.startMin} мин
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            </div>
          </Section>

          {/* Токены */}
          <Section title="Токены CSS">
            <div className="grid gap-3">
              <div className="flex flex-wrap gap-2">
                <Button size="sm" onClick={() => copyText(cssText, 'css2')}>
                  {copied === 'css2' ? <Check /> : <Copy />} Копировать CSS
                </Button>
                <Button size="sm" variant="outline" onClick={() => copyText(exportJson(theme), 'json')}>
                  {copied === 'json' ? <Check /> : <Copy />} Копировать JSON темы
                </Button>
                <Button size="sm" variant="ghost" onClick={() => copyText(GOOGLE_FONTS_URL, 'fonts')}>
                  {copied === 'fonts' ? <Check /> : <Copy />} URL шрифтов Google Fonts
                </Button>
              </div>
              <pre
                className="max-h-80 overflow-auto rounded-lg border bg-black/50 p-4 text-[11px] leading-relaxed whitespace-pre"
                style={{ fontFamily: mono, borderRadius: theme.radiusPx }}
              >
                {cssText}
              </pre>
            </div>
          </Section>

        </main>
      </div>
    </div>
  )
}
