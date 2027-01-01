import { useState } from 'react'
import { Dial } from '../analog-ui/registry/components/analog/Dial'
import { cn } from '../cn'
import { buzz, sound } from '../sound'
import { Hardware } from './Hardware'

/**
 * A heavy chrome dial that turns through things: days, rooms, photos. It never ends, so `value` is any whole number.
 * Drag it, scroll it, or use the arrow keys; Page Up and Page Down take `stride` at once.
 */
export function TurnDial({ value, onTurn, label, valueText, clicks = 20, stride = 5, mark, size = 176, className }: {
  value: number
  onTurn: (value: number) => void
  label: string
  /** What a screen reader says for this value: “Friday 1 January”, not “14976”. */
  valueText?: string
  /** How many clicks make a whole turn. */
  clicks?: number
  stride?: number
  /** The value that gets the long tick: today, or where you started. */
  mark?: number
  size?: number
  className?: string
}) {
  // The hand may rest between two clicks; the value changes only on the click.
  const [loose, setLoose] = useState(0)
  const click = 360 / clicks
  return (
    <Hardware className={cn('relative', className)} style={{ width: size, height: size }}>
      <svg viewBox="0 0 200 200" aria-hidden className="pointer-events-none absolute -inset-[13%] size-[126%] overflow-visible">
        {Array.from({ length: clicks }, (_, i) => {
          const marked = mark !== undefined && ((mark % clicks) + clicks) % clicks === i && Math.abs(mark - value) <= clicks / 2
          return <line key={i} x1={100} x2={100} y1={marked ? 0 : 5} y2={marked ? 15 : 12} stroke="currentColor" strokeWidth={marked ? 6.5 : 3.2} strokeLinecap="round" opacity={marked ? 1 : 0.5} transform={`rotate(${i * click} 100 100)`} />
        })}
      </svg>
      <Dial
        mode="encoder"
        variant="chrome"
        step={click}
        coarseStep={click * stride}
        value={value * click + loose}
        className="size-full"
        aria-label={label}
        aria-valuetext={valueText ?? String(value)}
        onChange={(angle) => {
          const next = Math.round(angle / click)
          setLoose((angle - next * click) * 0.35)
          if (next === value) return
          sound.tick()
          buzz(5)
          onTurn(next)
        }}
        onPointerUp={() => setLoose(0)}
      />
    </Hardware>
  )
}
