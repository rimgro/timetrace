// Shared demo data for all redesign variants.
// Mirrors the real API shapes (docs/api.md): 15-minute ActivityCards,
// categories (work / personal / distraction / idle / system), recap, focus.
// Variants render merged `blocks` (consecutive cards about the same thing),
// because "события" in a day are blocks, not raw 15-minute slices.

export type CategoryId = 'work' | 'personal' | 'distraction' | 'idle' | 'system'

export interface Category {
  id: CategoryId
  name: string
  color: string
}

export const CATEGORIES: Record<CategoryId, Category> = {
  work: { id: 'work', name: 'Работа', color: '#8b7cf6' },
  personal: { id: 'personal', name: 'Личное', color: '#6a9dff' },
  distraction: { id: 'distraction', name: 'Отвлечение', color: '#ff6b61' },
  idle: { id: 'idle', name: 'Пауза', color: '#9aa3ad' },
  system: { id: 'system', name: 'Система', color: '#8a8676' },
}

export interface ActivityCard {
  id: string
  start: string // "09:00"
  end: string
  title: string
  summary: string
  category: CategoryId
  app: string
  window?: string
  facts: string[]
  state: 'final' | 'provisional'
  locked?: boolean
  isMeeting?: boolean
  distractionNote?: string
}

export interface Block {
  id: string
  title: string
  summary: string
  category: CategoryId
  app: string
  start: string
  end: string
  startMin: number
  endMin: number
  minutes: number
  cards: ActivityCard[]
  facts: string[]
  state: 'final' | 'provisional'
  locked?: boolean
  isMeeting?: boolean
  distractionNote?: string
  gapBeforeMin: number
}

export interface VariantProps {
  blocks: Block[]
  cards: ActivityCard[]
  selectedId: string | null
  onSelect: (id: string | null) => void
  query: string
}

export const C = (
  id: string,
  start: string,
  end: string,
  title: string,
  summary: string,
  category: CategoryId,
  app: string,
  facts: string[],
  extra: Partial<ActivityCard> = {},
): ActivityCard => ({ id, start, end, title, summary, category, app, facts, state: 'final', ...extra })

export const CARDS: ActivityCard[] = [
  C('c01', '09:00', '09:15', 'timetrace-core — journal/worker.rs', 'Разобрал, как worker обрабатывает окно за 15 минут и где валидатор отклоняет карточки.', 'work', 'Code', ['process_window вызывается раз в ~20 c', 'repair loop: 2 попытки после фейла валидации', 'pendingWindows = 1 на момент снимка'], { locked: true }),
  C('c02', '09:15', '09:30', 'timetrace-core — journal/worker.rs', 'Разобрал, как worker обрабатывает окно за 15 минут и где валидатор отклоняет карточки.', 'work', 'Code', ['fn process_window(...)', 'geometry validator: тайминги и пересечения']),
  C('c03', '09:30', '09:45', 'timetrace-core — journal/worker.rs', 'Разобрал, как worker обрабатывает окно за 15 минут и где валидатор отклоняет карточки.', 'work', 'Code', ['evidence pack собирается до вызова LLM']),
  C('c04', '09:45', '10:00', 'timetrace-core — journal/worker.rs', 'Разобрал, как worker обрабатывает окно за 15 минут и где валидатор отклоняет карточки.', 'work', 'Code', ['schema-constrained вызов, promptVersion cards-v1']),
  C('c05', '10:00', '10:05', 'Рабочий чат', 'Короткий обмен с командой про релизный чек-лист.', 'personal', 'Telegram', ['ждут скриншот дня перед созвоном']),

  C('c06', '10:15', '10:30', 'Timetrace — day timeline', 'Макет вертикальной ленты дня: часовая шкала и карточки по правому краю.', 'work', 'Figma', ['шкала 06:00–23:00 слева, inset 380 px', 'gap-события приглушены']),
  C('c07', '10:30', '10:45', 'Timetrace — day timeline', 'Макет вертикальной ленты дня: часовая шкала и карточки по правому краю.', 'work', 'Figma', ['focus-блоки подсвечены полосой категории']),
  C('c08', '10:45', '11:00', 'Timetrace — day timeline', 'Макет вертикальной ленты дня: часовая шкала и карточки по правому краю.', 'work', 'Figma', ['инспектор справа, без модалок']),

  C('c09', '11:00', '11:12', 'Экран включён, активности нет', 'Пауза за экраном: кадры идут, текст не меняется.', 'idle', '—', ['Ax tree пуст, OCR не дал текста']),

  C('c10', '11:15', '12:30', 'timetrace-core — evidence.rs', 'Собрал evidence pack: кадры, окно, URL и текст экрана в один JSON для LLM.', 'work', 'Code', ['image/* дедуплицируется по contentHash', 'frames доступны через /v1/frames'], { distractionNote: 'Отвлечение: 6 мин, YouTube «Rust GUI frameworks in 2026» внутри окна' }),
  C('c11', '11:30', '11:45', 'timetrace-core — evidence.rs', 'Собрал evidence pack: кадры, окно, URL и текст экрана в один JSON для LLM.', 'work', 'Code', ['snapshotPath: aa/bb/hash.webp']),
  C('c12', '11:45', '12:00', 'timetrace-core — evidence.rs', 'Собрал evidence pack: кадры, окно, URL и текст экрана в один JSON для LLM.', 'work', 'Code', ['failedWindows остаётся видим в статусе']),
  C('c13', '12:00', '12:15', 'timetrace-core — evidence.rs', 'Собрал evidence pack: кадры, окно, URL и текст экрана в один JSON для LLM.', 'work', 'Code', ['search: FTS5 по frame text']),
  C('c14', '12:15', '12:30', 'timetrace-core — evidence.rs', 'Собрал evidence pack: кадры, окно, URL и текст экрана в один JSON для LLM.', 'work', 'Code', ['retention: бюджет снимков по размеру']),

  C('c15', '12:30', '12:45', 'Timetrace — release checklist', 'Проверил чек-лист релиза: теги, PR-лейблы, checksum апдейтера.', 'work', 'Notes', ['version bump одной командой']),
  C('c16', '12:45', '13:00', 'Timetrace — release checklist', 'Проверил чек-лист релиза: теги, PR-лейблы, checksum апдейтера.', 'work', 'Notes', ['updater качает и сверяет checksum']),

  C('c17', '13:00', '13:30', 'Обед и короткая прогулка', 'Отлучился; захват шёл, но экран был закрыт.', 'personal', '—', ['idle 0 мин по активной статистике']),

  C('c18', '13:30', '13:45', 'Канал #design', 'Переписка про пустые состояния и плотность ленты.', 'personal', 'Slack', ['предложили hour gutter вместо стены текста']),

  C('c19', '13:45', '14:30', 'Созвон — релиз 0.2', 'Обсудили, что уходит в релиз, и кто проверяет таймлайн на Windows.', 'work', 'Zoom', ['решение: главный экран, день', 'след. шаг: заметка после созвона в Notes'], { isMeeting: true }),

  C('c20', '14:30', '14:45', 'Rust GUI frameworks in 2026', 'Видео с канала про GUI-фреймворки; вне запланированной работы.', 'distraction', 'YouTube', ['вернулся к коду в 15:00']),
  C('c21', '14:45', '15:00', 'Rust GUI frameworks in 2026', 'Видео с канала про GUI-фреймворки; вне запланированной работы.', 'distraction', 'YouTube', ['это же отвлечение уже было внутри evidence-блока']),

  C('c22', '15:00', '16:30', 'timetrace-desktop — src/main.rs', 'Собрал сцены Rune-клиента: day, inspector, week, focus, рендер в PNG по фикстуре.', 'work', 'Code', ['--scene day --snap day.png', 'toolbar: Cmd+1…6, Cmd+K поиск']),
  C('c23', '15:15', '15:30', 'timetrace-desktop — src/main.rs', 'Собрал сцены Rune-клиента: day, inspector, week, focus, рендер в PNG по фикстуре.', 'work', 'Code', ['polling статуса каждые 20 c']),
  C('c24', '15:30', '15:45', 'timetrace-desktop — src/main.rs', 'Собрал сцены Rune-клиента: day, inspector, week, focus, рендер в PNG по фикстуре.', 'work', 'Code', ['close = hide в трей, захват продолжается']),
  C('c25', '15:45', '16:00', 'timetrace-desktop — src/main.rs', 'Собрал сцены Rune-клиента: day, inspector, week, focus, рендер в PNG по фикстуре.', 'work', 'Code', ['min window 1080×680']),
  C('c26', '16:00', '16:15', 'timetrace-desktop — src/main.rs', 'Собрал сцены Rune-клиента: day, inspector, week, focus, рендер в PNG по фикстуре.', 'work', 'Code', ['dark-only тема, системные шрифты']),
  C('c27', '16:15', '16:30', 'timetrace-desktop — src/main.rs', 'Собрал сцены Rune-клиента: day, inspector, week, focus, рендер в PNG по фикстуре.', 'work', 'Code', ['масштаб дня 60–180%, Cmd+0']),

  C('c28', '16:30', '16:45', 'Канал #design', 'Ответил на тред про плотность и часовую шкалу.', 'personal', 'Slack', ['2 сообщения, 15 мин с учётом чтений']),

  C('c29', '16:45', '17:30', 'Ревью journal worker', 'Повторный проход по worker.rs после созвона: что чинить первым.', 'work', 'Code', ['locked-карточки не перезаписываются', 'userTitle ?? title, userCategory ?? category']),
  C('c30', '17:30', '17:52', 'Ревью journal worker', 'Повторный проход по worker.rs после созвона: что чинить первым.', 'work', 'Code', ['provisional, до финальной обработки окна'], { state: 'provisional' }),
]

export const NOW_MIN = 17 * 60 + 52
export const NOW_LABEL = '17:52'

export const RECAP = {
  summary: 'День в основном про journal и evidence. Главный фокус-блок, desktop-клиент с 15:00 до 16:30, ещё один длинный, evidence с 11:15.',
  done: ['evidence pack собирается до LLM', 'сцены Rune-клиента рендерятся по фикстуре', 'созвон по релизу 0.2 проведён, есть заметка'],
  next: ['проверить таймлайн на Windows', 'решить судьбу idle-блоков в статистике'],
  focusNote: 'Отвлечения заняли 32 мин, в основном видео в 14:30, плюс короткое внутри evidence-блока.',
}

export const INTENTION = {
  text: 'Довести журнал до релиза 0.2',
  relation: 'supports' as const,
  confidence: 0.82,
  reason: 'Последние блоки, прямой код про journal и desktop-сцены.',
}

export interface FocusSession {
  intention: string
  plannedMin: number
  elapsedSec: number
  running: boolean
}

/**
 * Demo window visits, as if derived from consecutive frames
 * (`app` + `window` changes between frames, see docs/api.md `GET /v1/frames`).
 * Each visit: when it started (minutes from midnight, fractional) and how long
 * the user stayed in that app before switching away. The real engine's
 * `switches` stat counts *category* changes between 15-min cards — a different
 * thing — so window-hopping needs this frame-level derivation.
 */
export interface WindowVisit {
  min: number
  app: string
  window: string
  dwellSec: number
}

const V = (h: number, m: number, s: number, app: string, window: string, dwellSec: number): WindowVisit => ({
  min: h * 60 + m + s / 60,
  app,
  window,
  dwellSec,
})

export const WINDOW_VISITS: WindowVisit[] = [
  V(9, 0, 0, 'Code', 'journal/worker.rs', 3600),
  V(10, 0, 12, 'Telegram', 'Команда — релиз', 38),
  V(10, 1, 5, 'Code', 'journal/worker.rs', 1500),
  V(10, 26, 10, 'Slack', '#design', 24),
  V(10, 26, 40, 'Code', 'journal/worker.rs', 1800),
  V(11, 15, 0, 'Code', 'evidence.rs', 720),
  V(11, 27, 30, 'YouTube', 'Rust GUI frameworks in 2026', 365),
  V(11, 33, 40, 'Code', 'evidence.rs', 2400),
  V(12, 15, 0, 'Code', 'evidence.rs', 1500),
  V(12, 40, 20, 'Notes', 'release checklist', 800),
  V(13, 32, 0, 'Slack', '#design', 95),
  V(13, 34, 0, 'Code', 'main.rs', 420),
  V(13, 45, 0, 'Zoom', 'Релиз 0.2', 2700),
  V(14, 30, 0, 'YouTube', 'Rust GUI frameworks in 2026', 420),
  V(14, 37, 10, 'Telegram', 'Команда — релиз', 18),
  V(14, 37, 35, 'Code', 'main.rs', 34),
  V(14, 38, 15, 'Slack', '#design', 28),
  V(14, 38, 50, 'Code', 'main.rs', 47),
  V(14, 39, 45, 'Telegram', 'Личное', 12),
  V(14, 40, 5, 'YouTube', 'Rust GUI frameworks in 2026', 560),
  V(14, 50, 0, 'Code', 'main.rs', 600),
  V(15, 0, 30, 'Slack', '#design', 22),
  V(15, 1, 0, 'Code', 'desktop/main.rs', 3300),
  V(16, 0, 10, 'Telegram', 'Команда — релиз', 41),
  V(16, 1, 0, 'Code', 'desktop/main.rs', 1600),
  V(16, 28, 0, 'Slack', '#design', 180),
  V(16, 31, 30, 'Code', 'journal/worker.rs', 900),
  V(16, 47, 0, 'Notes', 'Ревью после созвона', 240),
  V(16, 51, 30, 'Code', 'journal/worker.rs', 3600),
]

export const STATUS = {
  recording: true,
  lastFrameAgo: '20 с назад',
  pendingWindows: 1,
  model: 'deepseek-v4.1-flash',
  frames: 1083,
}

export function toMin(t: string): number {
  const [h, m] = t.split(':').map(Number)
  return h * 60 + m
}

export function fmtMin(min: number): string {
  const h = Math.floor(min / 60)
  const m = min % 60
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`
}

export function fmtDur(min: number): string {
  if (min < 60) return `${min} мин`
  const h = Math.floor(min / 60)
  const m = min % 60
  return m === 0 ? `${h} ч` : `${h} ч ${m} мин`
}

export function mergeBlocks(cards: ActivityCard[]): Block[] {
  const sorted = [...cards].sort((a, b) => toMin(a.start) - toMin(b.start))
  const blocks: Block[] = []
  let prevEnd = sorted.length ? toMin(sorted[0].start) : 0

  for (const card of sorted) {
    const startMin = toMin(card.start)
    const endMin = toMin(card.end)
    const gapBeforeMin = Math.max(0, startMin - prevEnd)
    const last = blocks[blocks.length - 1]
    const same =
      last &&
      last.title === card.title &&
      last.category === card.category &&
      last.app === card.app &&
      startMin - last.endMin <= 20

    if (same) {
      last.cards.push(card)
      last.end = card.end
      last.endMin = endMin
      last.minutes = last.endMin - last.startMin
      last.facts = [...last.facts, ...card.facts.filter((f) => !last.facts.includes(f))]
      if (card.distractionNote && !last.distractionNote) last.distractionNote = card.distractionNote
      if (card.state === 'provisional') last.state = 'provisional'
    } else {
      blocks.push({
        id: card.id,
        title: card.title,
        summary: card.summary,
        category: card.category,
        app: card.app,
        start: card.start,
        end: card.end,
        startMin,
        endMin,
        minutes: endMin - startMin,
        cards: [card],
        facts: [...card.facts],
        state: card.state,
        locked: card.locked,
        isMeeting: card.isMeeting,
        distractionNote: card.distractionNote,
        gapBeforeMin,
      })
    }
    prevEnd = endMin
  }
  return blocks
}

export const BLOCKS: Block[] = mergeBlocks(CARDS)
export const DAY_START = BLOCKS[0]?.startMin ?? 9 * 60
export const DAY_END = BLOCKS[BLOCKS.length - 1]?.endMin ?? 18 * 60

export function statsFor(blocks: Block[]) {
  const byCategory = Object.values(CATEGORIES).map((cat) => ({
    ...cat,
    minutes: blocks.filter((b) => b.category === cat.id).reduce((s, b) => s + b.minutes, 0),
  }))
  const active = blocks.filter((b) => b.category !== 'idle').reduce((s, b) => s + b.minutes, 0)
  const distraction = blocks.filter((b) => b.category === 'distraction').reduce((s, b) => s + b.minutes, 0)
  const focusBlocks = blocks.filter((b) => b.minutes >= 45 && b.category === 'work')
  const longest = focusBlocks.reduce((m, b) => Math.max(m, b.minutes), 0)
  return { byCategory: byCategory.filter((c) => c.minutes > 0), active, distraction, focusBlocks, longest, switches: blocks.length - 1 }
}
