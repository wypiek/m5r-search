import { motion } from 'motion/react'
import type { ReactNode } from 'react'
import { cn } from '../cn'
import type { FaceSpec } from '../faces'
import { spring } from '../motion'
import { Face } from './Face'

const EMOJI = /^(?:\p{Extended_Pictographic}|\p{Emoji_Component}|\s){1,12}$/u
/** Nothing but emoji, and few of them: those are said big, without a bubble. */
export const isShouting = (text: string) => EMOJI.test(text) && /\p{Extended_Pictographic}/u.test(text)

/**
 * One thing somebody said. Yours are black and on the right, theirs are white with their face beside the last of a run.
 * Put them in a `Room` in the other person's colour. `bare` is for photos and other things with a shape of their own.
 */
export function Bubble({ mine, face, photo, name, first = true, last = true, bare, reaction, fresh, className, children }: { mine?: boolean; face?: FaceSpec; photo?: string; /** Above the first, in a group. */ name?: string; first?: boolean; last?: boolean; bare?: boolean; reaction?: ReactNode; /** Just arrived: it jumps in. */ fresh?: boolean; className?: string; children: ReactNode }) {
  const big = typeof children === 'string' && isShouting(children)
  const open = bare || big
  const corner = 'var(--bubble-corner)'
  const tail = last ? 'calc(var(--bubble-corner) / 3)' : corner
  return (
    <motion.li
      layout="position"
      initial={fresh ? { opacity: 0, scale: 0.5, y: 34 } : false}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      style={{ originX: mine ? 1 : 0, originY: 1 }}
      transition={spring.pop}
      className={cn('flex list-none items-end gap-2.5', mine && 'flex-row-reverse', first ? 'mt-4' : 'mt-1', reaction && 'mb-3', className)}
    >
      {!mine && face && <span className="w-10 shrink-0">{last && <Face face={face} photo={photo} size={40} title={name} />}</span>}
      <div className={cn('flex max-w-[min(78%,480px)] flex-col', mine ? 'items-end' : 'items-start')}>
        {name && !mine && first && <span className="say px-3.5 pb-1 text-[14px] opacity-70">{name}</span>}
        <div className={cn('relative text-[17px] leading-[1.32] break-words whitespace-pre-wrap', !open && 'px-4.5 py-2.5', !open && (mine ? 'bg-[#0c0c0e] text-white' : 'bg-white text-[#0c0c0e]'))} style={{ borderRadius: open ? undefined : `${corner} ${corner} ${mine ? tail : corner} ${mine ? corner : tail}` }}>
          {big ? <span className="block text-[58px] leading-[1.15] tracking-[0.04em]">{children}</span> : children}
          {reaction && <span className={cn('absolute -bottom-3.5 rounded-full bg-white px-2 py-0.5 text-[14px] text-[#0c0c0e] shadow-[0_1px_3px_rgb(0_0_0/.16)]', mine ? 'right-3' : 'left-3')}>{reaction}</span>}
        </div>
      </div>
    </motion.li>
  )
}
