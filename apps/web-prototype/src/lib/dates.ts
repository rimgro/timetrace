import fixture from '../../../desktop/fixtures/demo-snapshot.json'

const MONTHS_SHORT = ['янв', 'фев', 'мар', 'апр', 'май', 'июн', 'июл', 'авг', 'сен', 'окт', 'ноя', 'дек']

export const MONTHS = [
  'Январь', 'Февраль', 'Март', 'Апрель', 'Май', 'Июнь',
  'Июль', 'Август', 'Сентябрь', 'Октябрь', 'Ноябрь', 'Декабрь',
]

const [y, m, d] = String((fixture as { day?: { day?: string } }).day?.day ?? '2026-12-03')
  .split('-')
  .map(Number)

/** «Сегодня» прототипа — день из фикстуры, чтобы подписи и данные сходились. */
export const TODAY = new Date(y, m - 1, d)

const utcDay = (date: Date) => Date.UTC(date.getFullYear(), date.getMonth(), date.getDate())

export function dayAt(offset: number): Date {
  return new Date(TODAY.getFullYear(), TODAY.getMonth(), TODAY.getDate() + offset)
}

export function offsetOf(date: Date): number {
  return Math.round((utcDay(date) - utcDay(TODAY)) / 86_400_000)
}

export function dayLabel(offset: number): string {
  if (offset === 0) return 'Сегодня'
  if (offset === -1) return 'Вчера'
  const date = dayAt(offset)
  const short = `${date.getDate()} ${MONTHS_SHORT[date.getMonth()]}`
  return date.getFullYear() === TODAY.getFullYear() ? short : `${short} ${date.getFullYear()}`
}
