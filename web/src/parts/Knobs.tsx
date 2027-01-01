import { type CSSProperties, useSyncExternalStore } from 'react'
import type { Found, Knobs as Values } from '../api'
import { buzz, cn, Hardware, sound } from '../m5r'
import { LCDDisplay, Panel, RotarySwitch } from '../m5r/hardware'
import { count, digits } from '../words'

// They stay where they were left until the page is closed.
const MIDDLE: Values = { fresh: 0, famous: 0, exact: 0 }
let now = MIDDLE
const watchers = new Set<() => void>()
const turn = (next: Values) => ((now = next), watchers.forEach((f) => f()))
export const useKnobs = () => useSyncExternalStore((f) => (watchers.add(f), () => void watchers.delete(f)), () => now)
export const middle = () => turn(MIDDLE)
export const isTurned = (k: Values) => k.fresh !== 0 || k.famous !== 0 || k.exact !== 0

const KNOBS = [
  { id: 'fresh', name: 'Age', words: ['The old web', 'Older first', 'Any age', 'Newer first', 'Only just out'] },
  { id: 'famous', name: 'Fame', words: ['Nobody knows it', 'Small places', 'Anybody', 'Well known', 'The famous ones'] },
  { id: 'exact', name: 'Words', words: ['Roughly that', 'Loosely', 'These words', 'Closely', 'Exactly these'] },
] as const
const wordFor = (words: readonly string[], v: number) => words[v <= -0.7 ? 0 : v < 0 ? 1 : v === 0 ? 2 : v < 0.7 ? 3 : 4]

/** What decides the order, in the open. Turn one and the results move. */
export function Knobs({ found, busy, className }: { found: Found | null; busy: boolean; className?: string }) {
  const values = useKnobs()
  const shown = found?.total ?? 0
  return (
    <Hardware className={cn('w-full', className)}>
      <Panel screws className="w-full rounded-[30px]" style={{ '--analog-panel-screw-safe-inline': '30px', '--analog-panel-screw-safe-block': '46px' } as CSSProperties}>
        <div className="flex flex-col gap-8">
          <LCDDisplay align="left" aria-live="polite" value={busy && !found ? '····' : count(shown)} valueClassName={digits(count(shown))} label={shown === 1 ? 'page' : 'pages'} size="lg" units={found && !busy ? `${found.took < 10 ? found.took.toFixed(1) : Math.round(found.took)} ms` : ' '} className="w-full *:w-full" />
          <div className="-mx-2 grid grid-cols-3">
            {KNOBS.map((k) => (
              <div key={k.id} className="flex flex-col items-center gap-3 text-center">
                <RotarySwitch
                  className="knob"
                  aria-label={k.name}
                  aria-valuetext={wordFor(k.words, values[k.id])}
                  min={-5}
                  max={5}
                  startAngle={-225}
                  sweepAngle={270}
                  showMarks={false}
                  value={Math.round(values[k.id] * 5)}
                  onValueChange={(v) => (sound.tick(), buzz(5), turn({ ...values, [k.id]: v / 5 }))}
                  onDoubleClick={() => turn({ ...values, [k.id]: 0 })}
                  style={{ width: 76, height: 76 }}
                />
                <span className="say flex min-h-9 items-start justify-center text-[13px] leading-[1.2] text-balance text-white">{wordFor(k.words, values[k.id])}</span>
              </div>
            ))}
          </div>
        </div>
      </Panel>
    </Hardware>
  )
}
