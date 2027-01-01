import { AnimatePresence, motion } from 'motion/react'
import { cn } from '../cn'
import { spring } from '../motion'

/**
 * A number or a few letters, as big as the page lets them be. Each character rolls on its own when it changes.
 * `way` is where the new one comes from: 1 from below, -1 from above. `size` is any CSS length.
 */
export function Big({ children, size, way = 1, width, className }: { children: string | number; size: string; way?: 1 | -1; /** How wide the letters are set, e.g. `150%`. Short words get more by themselves. */ width?: string; className?: string }) {
  const letters = [...String(children)]
  return (
    <span className={cn('inline-flex select-none', className)} style={{ fontSize: size, height: '0.74em', lineHeight: '0.74em', fontWeight: 1000, letterSpacing: '-0.06em', fontStretch: width ?? (letters.length > 1 ? '92%' : '150%') }}>
      <span className="sr-only" style={{ fontSize: 16 }}>{children}</span>
      <AnimatePresence initial={false} mode="popLayout" custom={way}>
        {letters.map((letter, i) => (
          // Counted from the right, so the units keep their place when a ten appears.
          <motion.span
            key={`${letters.length - i}:${letter}`}
            aria-hidden
            custom={way}
            layout="position"
            className="block origin-center whitespace-pre will-change-transform"
            variants={{
              in: (w: number) => ({ y: `${w * 85}%`, opacity: 0, scaleY: 1.3, scaleX: 0.86 }),
              on: { y: 0, opacity: 1, scaleY: 1, scaleX: 1 },
              out: (w: number) => ({ y: `${w * -85}%`, opacity: 0, scaleY: 1.3, scaleX: 0.86 }),
            }}
            initial="in"
            animate="on"
            exit="out"
            transition={{ ...spring.roll, delay: i * 0.025 }}
          >
            {letter}
          </motion.span>
        ))}
      </AnimatePresence>
    </span>
  )
}
