// Дизайн-система Timetrace — единый источник токенов для страницы #/design-system.
//
// Как менять: правьте значения в PRESETS / FONT_OPTIONS ниже или крутите
// ручки на самой доске. Доска хранит «текущий» вариант и сохранённые
// варианты в localStorage браузера, а кнопка «Копировать CSS» отдаёт
// готовый блок для src/index.css (переменные --background, --radius и т.д.).

export type CategoryKey = 'work' | 'personal' | 'distraction' | 'idle' | 'system' | 'meeting'

export interface CategoryPalette {
  work: string
  personal: string
  distraction: string
  idle: string
  system: string
  meeting: string
}

export type SansId = 'inter' | 'manrope' | 'onest' | 'golos' | 'plex-sans' | 'unbounded'
export type MonoId = 'jetbrains' | 'plex-mono' | 'system'

export interface DsTheme {
  /** id пресета, если тема не редактировалась вручную */
  presetId?: string
  /** акцент интерфейса: primary-кнопки, ring, ссылки, выделение */
  accent: string
  /** фон приложения (AMOLED: чистый чёрный по умолчанию) */
  background: string
  /** прозрачность белых линий: border = белый на фоне с этой непрозрачностью, % */
  borderOpacity: number
  /** базовый радиус, px (в CSS уходит как --radius в rem) */
  radiusPx: number
  /** базовый размер текста, px (font-size на :root; rem-шкала всего интерфейса едет за ним) */
  baseFontPx: number
  sans: SansId
  /** шрифт заголовков; 'sans' = тот же, что основной */
  display: SansId | 'sans'
  mono: MonoId
  /** необязательный слой эффектов поверх минималистичной базы */
  glow: boolean
  categories: CategoryPalette
}

export interface SavedTheme extends DsTheme {
  id: string
  name: string
}

/** Рекомендуемая палитра блоков: приглушённо-светящаяся на чёрном, B2B-спокойная,
 *  но категории различимы без подписей. Эволюция текущих цветов data.ts. */
export const CATEGORY_PALETTES: { id: string; name: string; palette: CategoryPalette }[] = [
  {
    id: 'recommended',
    name: 'Рекомендуемая',
    palette: {
      work: '#A78BFA',
      personal: '#60A5FA',
      distraction: '#FB7185',
      idle: '#8E8E96',
      system: '#D9C27A',
      meeting: '#2DD4BF',
    },
  },
  {
    id: 'muted-b2b',
    name: 'Приглушённая B2B',
    palette: {
      work: '#8B7CF6',
      personal: '#6A9DFF',
      distraction: '#FF7A6B',
      idle: '#9AA3AD',
      system: '#A8A294',
      meeting: '#5EC8B4',
    },
  },
  {
    id: 'vivid-amoled',
    name: 'Яркая AMOLED',
    palette: {
      work: '#C4B5FD',
      personal: '#93C5FD',
      distraction: '#FDA4AF',
      idle: '#D4D4D8',
      system: '#FDE68A',
      meeting: '#5EEAD4',
    },
  },
  {
    id: 'warm-earth',
    name: 'Тёплая',
    palette: {
      work: '#E8A15C',
      personal: '#D97B8F',
      distraction: '#E4573D',
      idle: '#9C8F82',
      system: '#C9B458',
      meeting: '#7FB069',
    },
  },
]

export const FONT_OPTIONS: { id: SansId; name: string; stack: string; displayOnly?: boolean }[] = [
  {
    id: 'inter',
    name: 'Inter',
    stack: `'Inter', ui-sans-system, -apple-system, 'Segoe UI', Roboto, sans-serif`,
  },
  {
    id: 'manrope',
    name: 'Manrope',
    stack: `'Manrope', 'Inter', ui-sans-system, -apple-system, sans-serif`,
  },
  {
    id: 'onest',
    name: 'Onest',
    stack: `'Onest', 'Inter', ui-sans-system, -apple-system, sans-serif`,
  },
  {
    id: 'golos',
    name: 'Golos Text',
    stack: `'Golos Text', 'Inter', ui-sans-system, -apple-system, sans-serif`,
  },
  {
    id: 'plex-sans',
    name: 'IBM Plex Sans',
    stack: `'IBM Plex Sans', 'Inter', ui-sans-system, sans-serif`,
  },
  {
    id: 'unbounded',
    name: 'Unbounded',
    stack: `'Unbounded', 'Manrope', ui-sans-system, sans-serif`,
    displayOnly: true,
  },
]

export const MONO_OPTIONS: { id: MonoId; name: string; stack: string }[] = [
  { id: 'jetbrains', name: 'JetBrains Mono', stack: `'JetBrains Mono', ui-monospace, 'SF Mono', Menlo, monospace` },
  { id: 'plex-mono', name: 'IBM Plex Mono', stack: `'IBM Plex Mono', ui-monospace, 'SF Mono', monospace` },
  { id: 'system', name: 'Системный моно', stack: `ui-monospace, 'SF Mono', Menlo, Consolas, monospace` },
]

export const GOOGLE_FONTS_URL =
  'https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700;800&family=Manrope:wght@400;500;600;700;800&family=Onest:wght@400;500;600;700&family=Golos+Text:wght@400;500;600;700&family=IBM+Plex+Sans:wght@400;500;600&family=IBM+Plex+Mono:wght@400;500;600&family=JetBrains+Mono:wght@400;500;600;700&family=Unbounded:wght@500;600;700&display=swap'

export const PRESETS: (DsTheme & { id: string; name: string })[] = [
  {
    id: 'amoled-lime',
    name: 'AMOLED · Лайм',
    accent: '#A3E635',
    background: '#000000',
    borderOpacity: 10,
    radiusPx: 10,
    baseFontPx: 16,
    sans: 'inter',
    display: 'sans',
    mono: 'jetbrains',
    glow: false,
    categories: CATEGORY_PALETTES[0].palette,
  },
  {
    id: 'amoled-violet',
    name: 'AMOLED · Фиолет',
    accent: '#8B7CF6',
    background: '#000000',
    borderOpacity: 10,
    radiusPx: 12,
    baseFontPx: 16,
    sans: 'manrope',
    display: 'sans',
    mono: 'jetbrains',
    glow: false,
    categories: CATEGORY_PALETTES[0].palette,
  },
  {
    id: 'mono',
    name: 'Монохром',
    accent: '#FAFAFA',
    background: '#050505',
    borderOpacity: 12,
    radiusPx: 8,
    baseFontPx: 15,
    sans: 'onest',
    display: 'sans',
    mono: 'system',
    glow: false,
    categories: CATEGORY_PALETTES[1].palette,
  },
  {
    id: 'amoled-ice',
    name: 'AMOLED · Лёд',
    accent: '#22D3EE',
    background: '#000000',
    borderOpacity: 10,
    radiusPx: 16,
    baseFontPx: 17,
    sans: 'inter',
    display: 'unbounded',
    mono: 'jetbrains',
    glow: true,
    categories: CATEGORY_PALETTES[2].palette,
  },
]

export const ACCENT_SWATCHES = ['#A3E635', '#8B7CF6', '#22D3EE', '#F59E0B', '#FB7185', '#FAFAFA']
export const BACKGROUND_SWATCHES = ['#000000', '#050505', '#09090B', '#0E0E10']

export const LS_CURRENT = 'timetrace-ds-current-v1'
export const LS_SAVED = 'timetrace-ds-saved-v1'

// --- Цветовая математика --------------------------------------------------------

export function normalizeHex(hex: string): string | null {
  const m = hex.trim().replace(/^#/, '')
  if (/^[0-9a-fA-F]{3}$/.test(m)) return `#${m.split('').map((c) => c + c).join('')}`.toUpperCase()
  if (/^[0-9a-fA-F]{6}$/.test(m)) return `#${m}`.toUpperCase()
  return null
}

export function hexToHsl(hex: string): { h: number; s: number; l: number } {
  const n = normalizeHex(hex) ?? '#000000'
  const r = parseInt(n.slice(1, 3), 16) / 255
  const g = parseInt(n.slice(3, 5), 16) / 255
  const b = parseInt(n.slice(5, 7), 16) / 255
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  const l = (max + min) / 2
  if (max === min) return { h: 0, s: 0, l: l * 100 }
  const d = max - min
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
  let h = 0
  if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) * 60
  else if (max === g) h = ((b - r) / d + 2) * 60
  else h = ((r - g) / d + 4) * 60
  return { h: Math.round(h), s: Math.round(s * 100), l: Math.round(l * 1000) / 10 }
}

export function hslString(hex: string, alpha?: number): string {
  const { h, s, l } = hexToHsl(hex)
  return alpha === undefined ? `hsl(${h} ${s}% ${l}%)` : `hsl(${h} ${s}% ${l}% / ${alpha})`
}

/** Относительная яркость (для выбора чёрного/белого текста на акценте). */
export function isLight(hex: string): boolean {
  const n = normalizeHex(hex) ?? '#000000'
  const lin = (v: number) => {
    const c = v / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  const y = 0.2126 * lin(parseInt(n.slice(1, 3), 16)) + 0.7152 * lin(parseInt(n.slice(3, 5), 16)) + 0.0722 * lin(parseInt(n.slice(5, 7), 16))
  return y > 0.35
}

export function fontStack(id: SansId): string {
  return FONT_OPTIONS.find((f) => f.id === id)?.stack ?? FONT_OPTIONS[0].stack
}

export function displayStack(theme: DsTheme): string {
  return theme.display === 'sans' ? fontStack(theme.sans) : fontStack(theme.display)
}

export function monoStack(id: MonoId): string {
  return MONO_OPTIONS.find((f) => f.id === id)?.stack ?? MONO_OPTIONS[0].stack
}

/** Разложить тему в CSS-переменные shadcn: их задаём инлайн на обёртке доски,
 *  поэтому доска не зависит от глобальной темы проекта. */
export function cssVariables(theme: DsTheme): Record<string, string> {
  const accent = normalizeHex(theme.accent) ?? '#A3E635'
  const bg = normalizeHex(theme.background) ?? '#000000'
  const { l: bgL } = hexToHsl(bg)
  const bo = theme.borderOpacity
  const onAccent = isLight(accent) ? '#000000' : '#FFFFFF'
  const vars: Record<string, string> = {
    '--radius': `${theme.radiusPx / 16}rem`,
    '--background': hslString(bg),
    '--foreground': 'hsl(0 0% 98%)',
    '--card': `hsl(240 4% ${Math.min(bgL + 4, 16)}%)`,
    '--card-foreground': 'hsl(0 0% 98%)',
    '--popover': `hsl(240 4% ${Math.min(bgL + 7, 18)}%)`,
    '--popover-foreground': 'hsl(0 0% 98%)',
    '--primary': hslString(accent),
    '--primary-foreground': hslString(onAccent),
    '--secondary': `hsl(240 4% ${Math.min(bgL + 7, 18)}%)`,
    '--secondary-foreground': 'hsl(0 0% 96%)',
    '--muted': `hsl(240 4% ${Math.min(bgL + 8, 19)}%)`,
    '--muted-foreground': 'hsl(240 2% 68%)',
    '--accent': `hsl(240 4% ${Math.min(bgL + 11, 22)}%)`,
    '--accent-foreground': 'hsl(0 0% 96%)',
    '--border': `hsl(0 0% ${bo}%)`,
    '--input': `hsl(0 0% ${bo + 4}%)`,
    '--ring': hslString(accent),
    '--destructive': 'hsl(0 84% 65%)',
    '--tt-accent': accent,
    '--tt-on-accent': onAccent,
  }
  for (const [key, value] of Object.entries(theme.categories)) {
    vars[`--tt-cat-${key}`] = value
  }
  return vars
}

/** Готовый блок для src/index.css: вставить вместо/в дополнение к .dark. */
export function exportCss(theme: DsTheme): string {
  const v = cssVariables(theme)
  const sansName = FONT_OPTIONS.find((f) => f.id === theme.sans)?.name
  const displayName = theme.display === 'sans' ? sansName : FONT_OPTIONS.find((f) => f.id === theme.display)?.name
  const monoName = MONO_OPTIONS.find((f) => f.id === theme.mono)?.name
  const lines = [
    `/* Timetrace: токены дизайн-системы (AMOLED). Вставить в src/index.css.`,
    `   Шрифты: ${sansName} / заголовки ${displayName} / моно ${monoName}. Подключить Google Fonts или fontsource. */`,
    `:root {`,
    `  font-size: ${theme.baseFontPx ?? 16}px; /* база rem-шкалы текста */`,
    `  --radius: ${v['--radius']};`,
    `  --tt-accent: ${v['--tt-accent']};`,
  ]
  for (const [key, value] of Object.entries(theme.categories)) {
    lines.push(`  --tt-cat-${key}: ${value}; /* категория блока календаря */`)
  }
  lines.push(`}`, ``, `.dark {`)
  const darkKeys = [
    '--background', '--foreground', '--card', '--card-foreground', '--popover', '--popover-foreground',
    '--primary', '--primary-foreground', '--secondary', '--secondary-foreground', '--muted',
    '--muted-foreground', '--accent', '--accent-foreground', '--border', '--input', '--ring', '--destructive',
  ]
  for (const key of darkKeys) lines.push(`  ${key}: ${v[key]};`)
  lines.push(`}`, ``,
    `/* Использование категорий на календаре:`,
    `   фон блока   : color-mix(in srgb, var(--tt-cat-work) 14%, transparent)`,
    `   полоса/точка : var(--tt-cat-work)`,
    `   текст       : основной foreground */`,
  )
  return lines.join('\n')
}

export function exportJson(theme: DsTheme): string {
  return JSON.stringify(
    {
      name: theme.presetId ?? 'custom',
      accent: normalizeHex(theme.accent),
      background: normalizeHex(theme.background),
      borderOpacity: theme.borderOpacity,
      radiusPx: theme.radiusPx,
      baseFontPx: theme.baseFontPx ?? 16,
      fonts: { sans: theme.sans, display: theme.display, mono: theme.mono },
      glow: theme.glow,
      categories: theme.categories,
      cssVariables: cssVariables(theme),
    },
    null,
    2,
  )
}
