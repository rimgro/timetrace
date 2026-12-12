import { useLayoutEffect, useRef, type ReactNode } from 'react'
import { cn } from '@/lib/utils'

/** One native modal on small screens; the same contents stay inline on desktop. */
export function Sheet({ label, close, children, side }: {
  label: string
  close: () => void
  children: ReactNode
  side: 'left' | 'right'
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const dialog = ref.current!
    dialog.showModal()
    return () => dialog.close()
  }, [])
  return (
    <dialog
      ref={ref}
      aria-label={label}
      onCancel={(event) => { event.preventDefault(); close() }}
      onClick={(event) => { if (event.target === event.currentTarget) close() }}
      className={cn(
        'bg-background text-foreground fixed inset-y-0 m-0 h-dvh max-h-none max-w-full overflow-hidden p-0 shadow-xl backdrop:bg-black/25',
        side === 'left' ? 'mr-auto w-[min(85vw,300px)]' : 'ml-auto w-[min(100vw,390px)]',
      )}
    >
      {children}
    </dialog>
  )
}
