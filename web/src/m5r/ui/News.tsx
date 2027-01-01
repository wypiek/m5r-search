import { AnimatePresence, motion } from 'motion/react'
import { useEffect, useState, useSyncExternalStore } from 'react'
import type { FaceSpec } from '../faces'
import { isCalm, useMedia } from '../hooks'
import { GlassToast, GlassToastDescription, GlassToaster, GlassToastTitle, toast } from '../liquid-glass/glass-toast'
import { sound } from '../sound'
import { Face, type Mood } from './Face'

type Note = { face?: FaceSpec; photo?: string; onPress?: () => void }
/** A piece of news on glass, with the face of whoever it is from. The same `id` replaces instead of piling up. */
export function tell(title: string, { text, id, ...note }: Note & { text?: string; id?: string } = {}) {
  if (note.face) sound.get()
  toast({ id, title, description: text, data: note, duration: 4500 })
}

type Booped = { key: number; face: FaceSpec; photo?: string; text: string }
let queue: Booped[] = []
const watchers = new Set<() => void>()
const put = (next: Booped[]) => {
  queue = next
  watchers.forEach((f) => f())
}
let count = 0
/** Somebody bounces off the glass of the screen. For when a toast will not do. */
export const boop = (face: FaceSpec, text: string, photo?: string) => put([...queue, { key: ++count, face, text, photo }])

function Boop({ face, photo, text, onDone }: Booped & { onDone: () => void }) {
  const [mood, setMood] = useState<Mood>('wow')
  useEffect(() => {
    const beats = [
      setTimeout(() => {
        setMood('boop')
        sound.boop()
        // The page feels it. Without its own element to shake, nothing else on the page would.
        if (!isCalm()) (document.getElementById('root') ?? document.body).animate([{ transform: 'none' }, { transform: 'translate(0, 16px) scale(1.012)' }, { transform: 'translate(-7px, -8px)' }, { transform: 'translate(5px, 4px)' }, { transform: 'none' }], { duration: 420, easing: 'ease-out' })
      }, 330),
      setTimeout(() => setMood('glee'), 800),
      setTimeout(onDone, 1900),
    ]
    return () => beats.forEach(clearTimeout)
  }, [onDone])
  return (
    <motion.div role="status" className="absolute inset-0 grid place-items-center" exit={{ opacity: 0 }}>
      <motion.div
        className="flex flex-col items-center gap-6"
        initial={{ scale: 0.1, y: '60vh', rotate: -40 }}
        animate={{ scale: [0.1, 1.35, 0.94, 1], y: ['60vh', '0vh', '3vh', '0vh'], rotate: [-40, 6, -4, 0] }}
        exit={{ y: '-90vh', rotate: 30, transition: { duration: 0.4, ease: [0.6, 0, 0.9, 0.5] } }}
        transition={{ duration: 0.72, times: [0, 0.46, 0.76, 1], ease: 'easeOut' }}
      >
        <Face face={face} photo={photo} size={Math.min(360, innerWidth * 0.72)} mood={mood} looks />
        <p className="loud rounded-full bg-[#0c0c0e] px-6 py-3 text-[24px] text-white">{text}</p>
      </motion.div>
    </motion.div>
  )
}
const next = () => put(queue.slice(1))

/** Put one of these at the end of your app. `tell` and `boop` come out of it. */
export function News() {
  const wide = useMedia('(min-width: 900px)')
  const first = useSyncExternalStore((f) => (watchers.add(f), () => void watchers.delete(f)), () => queue[0], () => undefined)
  return (
    <>
      <GlassToaster gather={false} side="top" align={wide ? 'end' : 'center'} title="News">
        {(t) => {
          const note = (t.data ?? {}) as Note
          return (
            <GlassToast icon={note.face ? <Face face={note.face} photo={note.photo} size={40} mood="glee" /> : undefined}>
              <button type="button" className="block w-full text-left" onClick={note.onPress}>
                <GlassToastTitle>{t.title}</GlassToastTitle>
                {t.description && <GlassToastDescription className="line-clamp-2">{t.description}</GlassToastDescription>}
              </button>
            </GlassToast>
          )
        }}
      </GlassToaster>
      <div className="pointer-events-none fixed inset-0 z-[80]">
        <AnimatePresence mode="wait">{first && <Boop {...first} key={first.key} onDone={next} />}</AnimatePresence>
      </div>
    </>
  )
}
