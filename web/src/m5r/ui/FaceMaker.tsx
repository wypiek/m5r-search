import { Dices } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { useState } from 'react'
import { cn } from '../cn'
import { EYES, type FaceSpec, HATS, MOUTHS, randomFace, SHAPES } from '../faces'
import { GlassButton, GlassTabs } from '../liquid-glass'
import { sound } from '../sound'
import { TONES } from '../tones'
import { Face, type Mood } from './Face'

const PARTS = [
  { value: 'color', label: 'Colour' },
  { value: 'shape', label: 'Shape' },
  { value: 'eyes', label: 'Eyes' },
  { value: 'mouth', label: 'Mouth' },
  { value: 'hat', label: 'Hat' },
] as const
type Part = (typeof PARTS)[number]['value']
const CHOICES: Record<Part, readonly string[]> = { color: TONES, shape: SHAPES, eyes: EYES, mouth: MOUTHS, hat: HATS }

/** You, one piece at a time. Every choice is shown on your own face, not in a list of names. */
export function FaceMaker({ face, onChange, size = 260, className, on }: { face: FaceSpec; onChange: (face: FaceSpec) => void; size?: number; className?: string; on?: string }) {
  const [part, setPart] = useState<Part>('color')
  const [mood, setMood] = useState<Mood | undefined>()
  const react = (next: Mood) => {
    setMood(next)
    setTimeout(() => setMood(undefined), 420)
  }
  const change = (next: FaceSpec) => {
    onChange(next)
    sound.pop()
  }
  return (
    <div className={cn('flex w-full flex-col items-center gap-6', className)}>
      <div className="relative" style={{ marginTop: size * 0.22 }}>
        {/* Keyed, so that every change makes them jump. */}
        <motion.button type="button" aria-label="Boop your face" onClick={() => (sound.boop(), react('boop'))} key={`${face.shape}${face.color}${face.hat}`} initial={{ scaleX: 1.14, scaleY: 0.86 }} animate={{ scaleX: 1, scaleY: 1 }} whileTap={{ scale: 0.92 }} transition={{ type: 'spring', stiffness: 520, damping: 12 }} className="block origin-bottom">
          <Face face={face} size={size} mood={mood} looks on={on} />
        </motion.button>
        <div className="absolute -right-3 bottom-0"><GlassButton size="lg" className="w-12 !px-0" aria-label="Surprise me" icon={<Dices strokeWidth={2.8} />} onClick={() => change(randomFace())} /></div>
      </div>
      <GlassTabs options={PARTS} value={part} onValueChange={(v: Part) => setPart(v)} aria-label="Part of the face" />
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.div key={part} role="radiogroup" aria-label={part} initial={{ opacity: 0, y: 24 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, transition: { duration: 0.08 } }} className="flex max-w-[600px] flex-wrap justify-center gap-x-2.5 gap-y-4">
          {CHOICES[part].map((choice) => (
            <button key={choice} type="button" role="radio" aria-checked={face[part] === choice} aria-label={choice} onClick={() => change({ ...face, [part]: choice })} className={cn('relative grid size-[74px] place-items-center rounded-3xl transition-transform duration-200 ease-pop hover:scale-110 active:scale-90', face[part] === choice && 'bg-current/16')}>
              <Face face={{ ...face, [part]: choice }} size={50} still on={on} />
            </button>
          ))}
        </motion.div>
      </AnimatePresence>
    </div>
  )
}
