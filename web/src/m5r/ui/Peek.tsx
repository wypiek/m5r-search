import { AnimatePresence, motion } from 'motion/react'
import type { ReactNode } from 'react'
import { cn } from '../cn'
import type { FaceSpec } from '../faces'
import { Face } from './Face'

/** Whoever made this looks over the top of it. */
export function Peek({ face, photo, name, note, size = 64, on, className, children }: { face: FaceSpec; photo?: string; name: string; note?: string; size?: number; /** The colour it all stands on. */ on?: string; className?: string; children: ReactNode }) {
  return (
    <div className={cn('group/peek', className)}>
      <div className="flex items-end gap-2.5 overflow-hidden pl-6" style={{ height: size * 0.72 + 14, marginBottom: -1 }}>
        <span className="shrink-0 self-start pt-3.5"><span className="block translate-y-[3px] transition-transform duration-300 ease-pop group-hover/peek:-translate-y-1.5"><Face face={face} photo={photo} size={size} looks on={on} /></span></span>
        <span className="say min-w-0 truncate pb-2 text-[17px]">{name}{note && <span className="ml-2 opacity-60">{note}</span>}</span>
      </div>
      <div className="relative">{children}</div>
    </div>
  )
}

/** People leaning over the edge of whatever this is put in, which needs to be `relative`. Who is talking moves their mouth. */
export function Leaning({ people, size = 72, className }: { people: { id: string; face: FaceSpec; photo?: string; name: string; talking?: boolean }[]; size?: number; className?: string }) {
  const talking = people.filter((p) => p.talking).map((p) => p.name)
  return (
    <div role="status" aria-label={talking.length ? `${talking.join(', ')} typing` : undefined} className={cn('pointer-events-none absolute right-6 bottom-full left-6 flex items-end justify-end overflow-hidden', className)} style={{ height: size * 0.9 }}>
      <AnimatePresence>
        {people.map((p) => (
          <motion.span key={p.id} initial={{ y: size * 1.25 }} animate={{ y: size * (p.talking ? 0.08 : 0.3), rotate: p.talking ? [0, -4, 4, 0] : 0 }} exit={{ y: size * 1.25 }} transition={{ type: 'spring', stiffness: 320, damping: 20, rotate: { duration: 1.1, repeat: p.talking ? Infinity : 0 } }}>
            <Face face={p.face} photo={p.photo} size={size} mood={p.talking ? 'talk' : undefined} looks />
          </motion.span>
        ))}
      </AnimatePresence>
    </div>
  )
}
