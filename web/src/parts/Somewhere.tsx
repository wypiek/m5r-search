import { AnimatePresence, motion } from 'motion/react'
import { useRef, useState } from 'react'
import { pictureOf, somewhere, type Somewhere as Found } from '../api'
import { To } from '../go'
import { Face, faceFor, sound, spring, standOut, type ToneName, TurnDial } from '../m5r'
import { Photo } from './Pieces'

/** A dial to nowhere in particular: every click is another page from all there is. */
export function Somewhere({ room, size }: { room: ToneName; size: number }) {
  const [at, setAt] = useState(0)
  const [found, setFound] = useState<Found | null>(null)
  const next = useRef<Promise<Found>[]>([])
  const turn = (n: number) => {
    setAt(n)
    // Two in hand, so a click of the dial does not wait for the wire.
    const one = next.current.shift() ?? somewhere()
    while (next.current.length < 2) next.current.push(somewhere())
    one.then(setFound).catch(() => (next.current = []))
  }
  const face = found && faceFor(found.site)
  const tone = face && standOut(face.color as ToneName, room)
  return (
    <div className="flex flex-col items-end gap-9">
      <AnimatePresence mode="popLayout">
        {found && face && tone && (
          <motion.div key={found.key} initial={{ y: 60, rotate: 7, opacity: 0 }} animate={{ y: 0, rotate: -2, opacity: 1 }} exit={{ y: -60, rotate: -9, opacity: 0 }} transition={spring.roll} className="w-[min(320px,calc(100vw-40px))]">
            <To to={`/read/${found.key}`} className="flex flex-col overflow-hidden rounded-card" style={{ background: tone.bg, color: tone.ink }}>
              {found.picture && <Photo src={pictureOf(found.picture, 480)} alt="" className="h-32 w-full" />}
              <span className="flex flex-col gap-3 p-5">
                <span className="loud line-clamp-3 text-[25px] text-balance">{found.title || found.site}</span>
                <span className="say flex items-center gap-2 text-[15px]"><Face face={face} size={28} on={tone.bg === `var(--${face.color})` ? face.color : undefined} />{found.site}</span>
              </span>
            </To>
          </motion.div>
        )}
      </AnimatePresence>
      <div className="flex items-center gap-7">
        <button type="button" onClick={() => (sound.tick(), turn(at + 1))} className="say rounded-full py-2 text-[16px]">{found ? 'Somewhere else' : 'Take me somewhere'}</button>
        <TurnDial value={at} onTurn={turn} label="Take me somewhere" valueText={found ? `${found.title}, ${found.site}` : 'Turn for a page'} size={size} clicks={16} />
      </div>
    </div>
  )
}
