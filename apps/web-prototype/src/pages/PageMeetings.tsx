import { useState } from 'react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { Separator } from '@/components/ui/separator'
import { Textarea } from '@/components/ui/textarea'
import { fmtDur } from '@/lib/data'

interface Meeting {
  id: string
  title: string
  app: string
  start: string
  end: string
  minutes: number
  /** Блок дня в журнале, если созвон туда попал (см. AUDIT.md: демо-данные должны сходиться). */
  blockId?: string
}

const MEETINGS: Meeting[] = [
  { id: 'meet-1-1', title: '1:1', app: 'Google Meet', start: '11:00', end: '11:30', minutes: 30 },
  { id: 'meet-reliz', title: 'Релиз 0.2', app: 'Zoom', start: '13:45', end: '14:30', minutes: 45, blockId: 'c19' },
]

export function PageMeetings({
  query,
  onOpenInDay,
}: {
  query: string
  onOpenInDay?: (blockId: string) => void
}) {
  const [drafts, setDrafts] = useState<Record<string, string>>({})
  const [saved, setSaved] = useState<Record<string, string>>({})

  const q = query.trim().toLowerCase()
  const visible = q ? MEETINGS.filter((m) => m.title.toLowerCase().includes(q)) : MEETINGS

  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
      <h1 className="text-2xl font-semibold tracking-tight">Созвоны</h1>

      {visible.length === 0 ? (
        <Card>
          <CardContent className="text-muted-foreground pt-5 text-sm">Ничего не найдено</CardContent>
        </Card>
      ) : (
        visible.map((m) => {
          const noteId = `meeting-note-${m.id}`
          const draft = drafts[m.id] ?? ''
          const savedNote = saved[m.id] ?? ''
          const canSave = draft !== savedNote

          return (
            <Card key={m.id}>
              <CardHeader>
                <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-2">
                  <h2 className="leading-snug font-semibold">{m.title}</h2>
                  <Badge variant="outline">{m.app}</Badge>
                </div>
                <div className="text-muted-foreground flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
                  <span className="tabular-nums">
                    {m.start}–{m.end}
                  </span>
                  <span className="tabular-nums">{fmtDur(m.minutes)}</span>
                </div>
              </CardHeader>
              <CardContent className="flex flex-col gap-2">
                <Separator className="mb-2" />
                <Label htmlFor={noteId}>Заметка</Label>
                <Textarea
                  id={noteId}
                  rows={3}
                  value={draft}
                  onChange={(e) => setDrafts((prev) => ({ ...prev, [m.id]: e.target.value }))}
                />
                <div className="flex flex-wrap items-center justify-between gap-2">
                  {m.blockId && onOpenInDay && (
                    <Button type="button" variant="ghost" size="sm" onClick={() => onOpenInDay(m.blockId!)}>
                      Показать в сегодняшнем дне
                    </Button>
                  )}
                  <Button
                    type="button"
                    size="sm"
                    className="ml-auto"
                    disabled={!canSave}
                    onClick={() => setSaved((prev) => ({ ...prev, [m.id]: draft }))}
                  >
                    Сохранить заметку
                  </Button>
                </div>
              </CardContent>
            </Card>
          )
        })
      )}
    </div>
  )
}

export default PageMeetings
