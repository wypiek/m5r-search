import { motion } from 'motion/react'
import { useEffect, useRef } from 'react'
import { LCDDisplay } from '../analog-ui/registry/components/analog/LCDDisplay'
import { cn } from '../cn'
import type { FaceSpec } from '../faces'
import { useTicker } from '../hooks'
import { standOut, type ToneName } from '../tones'
import { Face } from './Face'
import { Hardware } from './Hardware'

/** 03:12:44, or 12d 04h. Padded, so the digits of a counting display keep still. */
export function countdown(to: Date | string | number, now = Date.now()) {
  const s = Math.max(0, Math.floor((new Date(to).getTime() - now) / 1000))
  const two = (n: number) => String(n).padStart(2, '0')
  const days = Math.floor(s / 86_400)
  if (days > 0) return `${days}d ${two(Math.floor((s % 86_400) / 3600))}h`
  return `${two(Math.floor(s / 3600))}:${two(Math.floor((s % 3600) / 60))}:${two(s % 60)}`
}

/** Something sealed until later, with whoever sealed it asleep inside. */
export function Capsule({ face, opensAt, onOpen, height = 340, label = 'Opens in', room, className }: { face: FaceSpec; opensAt: Date | string | number; /** Called once, when the time comes. */ onOpen?: () => void; height?: number; label?: string; /** The colour it lies on, so it does not vanish in it. */ room?: ToneName; className?: string }) {
  useTicker(1000)
  const at = new Date(opensAt).getTime()
  const open = useRef(onOpen)
  open.current = onOpen
  useEffect(() => {
    // Longer than this and a browser's timer overflows; nobody keeps a tab open for a month.
    const wait = at - Date.now()
    if (wait > 2_147_000_000) return
    const timer = setTimeout(() => open.current?.(), Math.max(0, wait))
    return () => clearTimeout(timer)
  }, [at])
  const width = height * 0.46
  return (
    <motion.div className={cn('relative shrink-0', className)} style={{ width, height }} whileHover={{ rotate: [0, -3, 3, -2, 2, 0], transition: { duration: 0.5 } }} whileTap={{ scale: 0.96 }}>
      <div className="absolute inset-0 overflow-hidden rounded-full bg-white">
        <div className="absolute inset-x-0 top-0 h-1/2" style={{ background: standOut(face.color as ToneName, room).bg }} />
        <div className="absolute inset-x-0 top-1/2 h-[3px] bg-black/15" />
      </div>
      <div className="absolute inset-x-0 top-[11%] flex justify-center"><Face face={face} size={width * 0.8} mood="sleep" /></div>
      <div className="absolute top-[10%] left-[12%] h-[17%] w-[8%] rounded-full bg-white/50" />
      <Hardware className="absolute inset-x-0 top-[59%] flex justify-center"><LCDDisplay value={countdown(at)} label={label} size="sm" /></Hardware>
    </motion.div>
  )
}
