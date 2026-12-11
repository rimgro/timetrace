import * as React from 'react'
import { Check } from 'lucide-react'
import { cn } from '@/lib/utils'

/**
 * Checkbox в Radix-API (checked / onCheckedChange), без Radix-зависимости.
 */
function Checkbox({
  className,
  checked,
  defaultChecked = false,
  onCheckedChange,
  onClick,
  disabled,
  ...props
}: React.ComponentProps<'button'> & {
  checked?: boolean
  defaultChecked?: boolean
  onCheckedChange?: (checked: boolean) => void
}) {
  const [uncontrolled, setUncontrolled] = React.useState(defaultChecked)
  const isChecked = checked ?? uncontrolled

  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={isChecked}
      data-slot="checkbox"
      data-state={isChecked ? 'checked' : 'unchecked'}
      disabled={disabled}
      onClick={(e) => {
        if (checked === undefined) setUncontrolled(!isChecked)
        onCheckedChange?.(!isChecked)
        onClick?.(e)
      }}
      className={cn(
        'focus-visible:ring-ring/50 border-input data-[state=checked]:bg-primary data-[state=checked]:text-primary-foreground inline-flex size-4 shrink-0 cursor-pointer items-center justify-center rounded-[4px] border bg-transparent shadow-xs transition-colors outline-none focus-visible:ring-[3px] disabled:pointer-events-none disabled:opacity-50',
        className,
      )}
      {...props}
    >
      <Check className={cn('size-3.5 transition-opacity', isChecked ? 'opacity-100' : 'opacity-0')} strokeWidth={3} />
    </button>
  )
}

export { Checkbox }
