import * as React from 'react'
import { cn } from '@/lib/utils'

/**
 * Slider на нативном <input type="range"> (без Radix-зависимости).
 * API совместим со shadcn Slider по использованию: value/onChange как у input.
 */
function Slider({ className, type = 'range', ...props }: React.ComponentProps<'input'>) {
  return (
    <input
      type={type}
      data-slot="slider"
      className={cn(
        'bg-secondary accent-primary h-1.5 w-full cursor-pointer appearance-none rounded-full outline-none transition-colors',
        '[&::-webkit-slider-thumb]:size-4 [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:bg-primary [&::-webkit-slider-thumb]:shadow-sm [&::-webkit-slider-thumb]:ring-2 [&::-webkit-slider-thumb]:ring-background',
        '[&::-moz-range-thumb]:size-4 [&::-moz-range-thumb]:rounded-full [&::-moz-range-thumb]:border-0 [&::-moz-range-thumb]:bg-primary',
        'focus-visible:ring-ring/50 focus-visible:ring-[3px] disabled:pointer-events-none disabled:opacity-50',
        className,
      )}
      {...props}
    />
  )
}

export { Slider }
