import { useState, type FormEvent } from 'react'
import { Pause, Play, Plus, RefreshCw, X } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select } from '@/components/ui/select'
import { Separator } from '@/components/ui/separator'
import { Switch } from '@/components/ui/switch'
import { BLOCKS, CATEGORIES, statsFor } from '@/lib/data'

const SECTION_LINKS = [
  { id: 'settings-permissions', label: 'Разрешения' },
  { id: 'settings-capture', label: 'Запись' },
  { id: 'settings-model', label: 'Модель' },
  { id: 'settings-privacy', label: 'Приватность' },
  { id: 'settings-storage', label: 'Хранение' },
  { id: 'settings-categories', label: 'Категории' },
] as const
import fixture from '../../../desktop/fixtures/demo-snapshot.json'

const data = fixture as any
const settings = data.settings ?? {}
const status = data.status ?? {}

const MODEL_OPTIONS = Array.from(
  new Set(
    [settings.model, 'opencode_go::deepseek-v4.1-flash', 'deepseek-v4.1-flash', 'mock'].filter(Boolean),
  ),
).map(String)

const INITIAL_EXCLUDED: string[] = [
  ...(Array.isArray(settings.excludedApps) ? settings.excludedApps : []),
  ...(Array.isArray(settings.excludedUrlPatterns) ? settings.excludedUrlPatterns : []),
]
  .slice(0, 3)
  .map(String)

interface CategoryRow {
  id: string
  name: string
  color: string
  minutes: number
}

const categoryMinutes = new Map(
  statsFor(BLOCKS).byCategory.map((cat) => [cat.id, cat.minutes]),
)

const INITIAL_CATEGORIES: CategoryRow[] = Object.values(CATEGORIES).map((cat) => ({
  id: cat.id,
  name: cat.name,
  color: cat.color,
  minutes: categoryMinutes.get(cat.id) ?? 0,
}))

const NEW_CATEGORY_COLORS = ['#e879f9', '#34d399', '#fbbf24', '#60a5fa', '#f87171']

export default function PageSettings() {
  const [screenRecording, setScreenRecording] = useState<boolean>(
    Boolean(status.permissions?.screenRecording),
  )
  const [accessibility, setAccessibility] = useState<boolean>(
    Boolean(status.permissions?.accessibility),
  )
  const [captureEnabled, setCaptureEnabled] = useState<boolean>(Boolean(settings.captureEnabled))
  const [paused, setPaused] = useState<boolean>(Boolean(settings.paused ?? status.paused))
  const [keepSnapshots, setKeepSnapshots] = useState<boolean>(Boolean(settings.keepSnapshots))
  const [retentionDays, setRetentionDays] = useState(String(settings.mediaDays ?? 30))
  const [intervalSecs, setIntervalSecs] = useState(String(settings.intervalSecs ?? ''))
  const [model, setModel] = useState(String(settings.model ?? MODEL_OPTIONS[0] ?? ''))
  const [updatingModel, setUpdatingModel] = useState(false)
  const [excluded, setExcluded] = useState<string[]>(INITIAL_EXCLUDED)
  const [newExclusion, setNewExclusion] = useState('')
  const [redactSecrets, setRedactSecrets] = useState(true)
  const [categories, setCategories] = useState<CategoryRow[]>(INITIAL_CATEGORIES)
  const [newCategoryName, setNewCategoryName] = useState('')

  const modelReady = Boolean(settings.llmReady ?? status.llmReady)
  const dataDir = String(settings.dataDir ?? status.dataDir ?? '')

  const handleRefreshModel = () => {
    setUpdatingModel(true)
    window.setTimeout(() => setUpdatingModel(false), 600)
  }

  const handleAddExclusion = (e: FormEvent) => {
    e.preventDefault()
    const value = newExclusion.trim()
    if (!value) return
    setExcluded((prev) => [...prev, value])
    setNewExclusion('')
  }

  const handleAddCategory = (e: FormEvent) => {
    e.preventDefault()
    const name = newCategoryName.trim()
    if (!name) return
    setCategories((prev) => [
      ...prev,
      {
        id: `custom-${prev.length}`,
        name,
        color: NEW_CATEGORY_COLORS[prev.length % NEW_CATEGORY_COLORS.length],
        minutes: 0,
      },
    ])
    setNewCategoryName('')
  }

  return (
    <div className="mx-auto w-full max-w-2xl space-y-8">
      <h1 className="text-2xl font-semibold tracking-tight">Настройки</h1>

      <nav aria-label="Разделы настроек" className="flex flex-wrap gap-1.5">
        {SECTION_LINKS.map((s) => (
          <a
            key={s.id}
            href={`#${s.id}`}
            className="bg-muted/60 hover:bg-accent hover:text-foreground text-muted-foreground rounded-full px-3 py-1 text-xs transition-colors"
          >
            {s.label}
          </a>
        ))}
      </nav>

      <section id="settings-permissions" className="scroll-mt-4 space-y-4">
        <h2 className="text-base font-semibold">Разрешения</h2>
        <div className="space-y-3">
          <div className="flex items-center justify-between gap-4">
            <span className="text-sm">Запись экрана</span>
            <div className="flex items-center gap-2">
              <Badge variant={screenRecording ? 'default' : 'outline'}>
                {screenRecording ? 'Есть' : 'Нет'}
              </Badge>
              {!screenRecording && (
                <Button size="sm" variant="outline" onClick={() => setScreenRecording(true)}>
                  Запросить
                </Button>
              )}
            </div>
          </div>
          <div className="flex items-center justify-between gap-4">
            <span className="text-sm">Текст экрана</span>
            <div className="flex items-center gap-2">
              <Badge variant={accessibility ? 'default' : 'outline'}>
                {accessibility ? 'Есть' : 'Нет'}
              </Badge>
              {!accessibility && (
                <Button size="sm" variant="outline" onClick={() => setAccessibility(true)}>
                  Запросить
                </Button>
              )}
            </div>
          </div>
        </div>
      </section>

      <Separator />

      <section id="settings-capture" className="scroll-mt-4 space-y-4">
        <h2 className="text-base font-semibold">Запись</h2>
        <div className="space-y-3">
          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="capture-enabled">Запись включена</Label>
            <Switch
              id="capture-enabled"
              checked={captureEnabled}
              onCheckedChange={setCaptureEnabled}
            />
          </div>
          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="save-screenshots">Сохранять скриншоты</Label>
            <Switch
              id="save-screenshots"
              checked={keepSnapshots}
              onCheckedChange={setKeepSnapshots}
            />
          </div>
          <div className="space-y-2">
            <Label htmlFor="interval-secs">Интервал между кадрами, сек</Label>
            <Input
              id="interval-secs"
              type="number"
              min={1}
              value={intervalSecs}
              onChange={(e) => setIntervalSecs(e.target.value)}
              className="max-w-xs"
            />
          </div>
          <Button
            variant="outline"
            size="sm"
            disabled={!captureEnabled}
            onClick={() => setPaused((v) => !v)}
          >
            {paused ? <Play /> : <Pause />}
            {paused ? 'Продолжить' : 'Пауза'}
          </Button>
        </div>
      </section>

      <Separator />

      <section id="settings-model" className="scroll-mt-4 space-y-4">
        <h2 className="text-base font-semibold">Модель</h2>
        <div className="space-y-3">
          <div className="space-y-2">
            <Label htmlFor="model">Провайдер и модель</Label>
            <Select
              id="model"
              value={model}
              onChange={(e) => setModel(e.target.value)}
            >
              {MODEL_OPTIONS.map((option) => (
                <option key={option} value={option}>
                  {option}
                </option>
              ))}
            </Select>
          </div>
          <div className="flex items-center justify-between gap-4">
            <span className="text-sm">Статус модели</span>
            <Badge variant={modelReady ? 'default' : 'outline'}>
              {modelReady ? 'готова' : 'не готова'}
            </Badge>
          </div>
          <Button
            variant="outline"
            size="sm"
            disabled={updatingModel}
            onClick={handleRefreshModel}
          >
            <RefreshCw className={updatingModel ? 'animate-spin' : undefined} />
            Обновить
          </Button>
        </div>
      </section>

      <Separator />

      <section id="settings-privacy" className="scroll-mt-4 space-y-4">
        <h2 className="text-base font-semibold">Приватность</h2>
        <div className="space-y-3">
          <ul className="space-y-2">
            {excluded.map((item, index) => (
              <li key={`${item}-${index}`} className="flex items-center justify-between gap-4">
                <span className="text-sm">{item}</span>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label={`Удалить ${item}`}
                  onClick={() => setExcluded((prev) => prev.filter((_, i) => i !== index))}
                >
                  <X />
                </Button>
              </li>
            ))}
          </ul>
          <form onSubmit={handleAddExclusion} className="space-y-2">
            <Label htmlFor="new-exclusion">Новое исключение</Label>
            <div className="flex gap-2">
              <Input
                id="new-exclusion"
                value={newExclusion}
                onChange={(e) => setNewExclusion(e.target.value)}
              />
              <Button type="submit" variant="outline">
                <Plus />
                Добавить
              </Button>
            </div>
          </form>
          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="redact-secrets">Отсекать пароли и личные сообщения</Label>
            <Switch
              id="redact-secrets"
              checked={redactSecrets}
              onCheckedChange={setRedactSecrets}
            />
          </div>
        </div>
      </section>

      <Separator />

      <section id="settings-storage" className="scroll-mt-4 space-y-4">
        <h2 className="text-base font-semibold">Хранение</h2>
        <div className="space-y-3">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
            <span className="text-sm font-medium">Папка данных</span>
            <code className="font-mono text-sm break-all">{dataDir}</code>
          </div>
          <div className="space-y-2">
            <Label htmlFor="retention-days">Хранить кадры, дней</Label>
            <Select id="retention-days" value={retentionDays} onChange={(e) => setRetentionDays(e.target.value)} className="max-w-xs">
              {['7', '30', '90', '180'].map((d) => (
                <option key={d} value={d}>
                  {d} дн.
                </option>
              ))}
            </Select>
          </div>
          <Button variant="outline" size="sm">
            Применить ретеншн
          </Button>
        </div>
      </section>

      <Separator />

      <section id="settings-categories" className="scroll-mt-4 space-y-4">
        <h2 className="text-base font-semibold">Категории</h2>
        <div className="space-y-3">
          <ul className="space-y-2">
            {categories.map((cat) => (
              <li key={cat.id} className="flex items-center gap-3">
                <span
                  aria-hidden="true"
                  className="size-2.5 shrink-0 rounded-full"
                  style={{ backgroundColor: cat.color }}
                />
                <span className="text-sm">{cat.name}</span>
                <span className="text-muted-foreground ml-auto text-sm tabular-nums">
                  {cat.minutes} мин
                </span>
              </li>
            ))}
          </ul>
          <form onSubmit={handleAddCategory} className="space-y-2">
            <Label htmlFor="new-category">Новая категория</Label>
            <div className="flex gap-2">
              <Input
                id="new-category"
                value={newCategoryName}
                onChange={(e) => setNewCategoryName(e.target.value)}
              />
              <Button type="submit" variant="outline">
                <Plus />
                Добавить
              </Button>
            </div>
          </form>
        </div>
      </section>
    </div>
  )
}
