import * as React from 'react'
import { cn } from '@/lib/utils'

/**
 * Switch в Radix-API (checked / onCheckedChange), без Radix-зависимости.
 */
function Switch({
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
  const isOn = checked ?? uncontrolled

  return (
    <button
      type="button"
      role="switch"
      aria-checked={isOn}
      data-slot="switch"
      data-state={isOn ? 'checked' : 'unchecked'}
      disabled={disabled}
      onClick={(e) => {
        if (checked === undefined) setUncontrolled(!isOn)
        onCheckedChange?.(!isOn)
        onClick?.(e)
      }}
      className={cn(
        'focus-visible:ring-ring/50 inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full border border-transparent px-px shadow-xs transition-colors outline-none focus-visible:ring-[3px] disabled:pointer-events-none disabled:opacity-50',
        isOn ? 'bg-primary' : 'bg-input',
        className,
      )}
      {...props}
    >
      <span
        data-slot="switch-thumb"
        className={cn(
          'pointer-events-none block size-4 rounded-full shadow-lg transition-transform',
          isOn ? 'translate-x-4 bg-primary-foreground' : 'translate-x-0 bg-white',
        )}
      />
    </button>
  )
}

export { Switch }
