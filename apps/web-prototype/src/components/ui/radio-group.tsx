import * as React from 'react'
import { cn } from '@/lib/utils'

const RadioGroupContext = React.createContext<{
  value?: string
  onValueChange?: (value: string) => void
} | null>(null)

function RadioGroup({
  className,
  value,
  defaultValue,
  onValueChange,
  children,
  ...props
}: React.ComponentProps<'div'> & {
  value?: string
  defaultValue?: string
  onValueChange?: (value: string) => void
}) {
  const [uncontrolled, setUncontrolled] = React.useState(defaultValue)
  const current = value ?? uncontrolled

  return (
    <RadioGroupContext.Provider
      value={{
        value: current,
        onValueChange: (v) => {
          if (value === undefined) setUncontrolled(v)
          onValueChange?.(v)
        },
      }}
    >
      <div data-slot="radio-group" role="radiogroup" className={cn('grid gap-2', className)} {...props}>
        {children}
      </div>
    </RadioGroupContext.Provider>
  )
}

function RadioGroupItem({
  className,
  value,
  disabled,
  onClick,
  ...props
}: React.ComponentProps<'button'> & { value: string }) {
  const ctx = React.useContext(RadioGroupContext)
  const checked = ctx?.value === value

  return (
    <button
      type="button"
      role="radio"
      aria-checked={checked}
      data-slot="radio-group-item"
      data-state={checked ? 'checked' : 'unchecked'}
      disabled={disabled}
      onClick={(e) => {
        ctx?.onValueChange?.(value)
        onClick?.(e)
      }}
      className={cn(
        'focus-visible:ring-ring/50 border-input text-primary aspect-square size-4 shrink-0 cursor-pointer rounded-full border bg-transparent shadow-xs outline-none focus-visible:ring-[3px] disabled:pointer-events-none disabled:opacity-50',
        className,
      )}
      {...props}
    >
      <span className="flex items-center justify-center">
        {checked && <span className="bg-primary size-2 rounded-full" />}
      </span>
    </button>
  )
}

export { RadioGroup, RadioGroupItem }
