import * as React from 'react'
import { ChevronDown } from 'lucide-react'
import { cn } from '@/lib/utils'

/**
 * Select на нативном <select> (без Radix-зависимости): value/onChange как у input.
 * Для нативного приложения позже заменяется Radix Select с тем же UX.
 */
function Select({ className, children, ...props }: React.ComponentProps<'select'>) {
  return (
    <div data-slot="select" className="relative w-full">
      <select
        className={cn(
          'focus-visible:border-ring focus-visible:ring-ring/40 border-input bg-card flex h-9 w-full cursor-pointer appearance-none items-center rounded-md border px-3 pr-9 text-sm shadow-xs transition-colors outline-none focus-visible:ring-[3px] disabled:pointer-events-none disabled:opacity-50',
          className,
        )}
        {...props}
      >
        {children}
      </select>
      <ChevronDown className="text-muted-foreground pointer-events-none absolute top-1/2 right-3 size-4 -translate-y-1/2" />
    </div>
  )
}

export { Select }
