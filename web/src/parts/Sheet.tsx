import type { CSSProperties, ReactNode } from 'react'
import { motion } from 'motion/react'
import { cn, spring } from '../m5r'
import { useDark } from '../prefs'

/** White paper lying on a page in one colour. It has a theme of its own, because the room around it is always a light one. */
export function Sheet({ children, label, className }: { children: ReactNode; label?: string; className?: string }) {
  const dark = useDark()
  return (
    <motion.section aria-label={label} initial={{ y: 360 }} animate={{ y: 0 }} transition={spring.fly} className="relative flex flex-1 flex-col">
      <div data-theme={dark ? 'dark' : 'light'} className={cn('relative isolate min-h-[70dvh] flex-1 rounded-t-[40px] bg-paper text-ink sm:rounded-t-[56px]', className)} style={{ '--room': 'initial', '--room-num': 'initial', '--room-ink': 'initial' } as CSSProperties}>
        {children}
        {/* Under the paper there is more of it, while it is still on its way up. */}
        <div aria-hidden className="absolute inset-x-0 top-full h-[360px] bg-paper" />
      </div>
    </motion.section>
  )
}
