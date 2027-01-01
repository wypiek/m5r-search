import { Check, Copy, Pause, Play, RotateCcw } from 'lucide-react'
import { motion } from 'motion/react'
import { type ReactNode, useEffect, useRef, useState } from 'react'
import type { Answer as Given } from '../answers'
import { Big, buzz, Face, faceFor, FitText, sound, spring, StickerArt, useTicker } from '../m5r'
import { GlassButton } from '../m5r/glass'

function CopyIt({ text, label = 'Copy' }: { text: string; label?: string }) {
  const [done, setDone] = useState(false)
  useEffect(() => {
    if (!done) return
    const wait = setTimeout(() => setDone(false), 1400)
    return () => clearTimeout(wait)
  }, [done])
  return <GlassButton size="lg" icon={done ? <Check /> : <Copy />} onClick={() => void navigator.clipboard.writeText(text).then(() => (sound.pop(), setDone(true)))}>{done ? 'Copied' : label}</GlassButton>
}
const Line = ({ small, children }: { small: ReactNode; children: ReactNode }) => (
  <div className="flex flex-wrap items-end justify-between gap-x-10 gap-y-5">
    <div className="min-w-0 flex-1 basis-80">
      <p className="say mb-3 text-[17px]">{small}</p>
      {children}
    </div>
  </div>
)
const random = (from: number, to: number) => {
  // Without the small lean towards low numbers that a plain remainder has.
  const wide = to - from + 1
  const top = Math.floor(2 ** 32 / wide) * wide
  const box = new Uint32Array(1)
  do crypto.getRandomValues(box)
  while (box[0] >= top)
  return from + (box[0] % wide)
}

function Clock({ zone, place }: { zone: string; place: string }) {
  useTicker(1000)
  const now = new Date()
  const time = now.toLocaleTimeString('en-GB', { timeZone: zone, hour: '2-digit', minute: '2-digit' })
  const day = now.toLocaleDateString('en-GB', { timeZone: zone, weekday: 'long', day: 'numeric', month: 'long' })
  const offset = (z?: string) => Number(new Intl.DateTimeFormat('en', { timeZone: z, timeZoneName: 'longOffset' }).formatToParts(now).find((p) => p.type === 'timeZoneName')!.value.replace('GMT', '').replace(/([+-]\d+):(\d+)/, (_, h, m) => String(Number(h) + (Number(h) < 0 || h[0] === '-' ? -1 : 1) * (Number(m) / 60))) || 0)
  const apart = offset(zone) - offset()
  return (
    <Line small={`${place}, ${day}${apart ? `, ${Math.abs(apart)} ${Math.abs(apart) === 1 ? 'hour' : 'hours'} ${apart > 0 ? 'ahead of' : 'behind'} you` : ''}`}>
      <Big size="clamp(100px, 25vw, 400px)">{time}</Big>
    </Line>
  )
}

const clock = (s: number) => [...(s >= 3600 ? [Math.floor(s / 3600)] : []), Math.floor(s / 60) % 60, s % 60].map((n, i) => (i ? String(n).padStart(2, '0') : n)).join(':')
function Timer({ seconds }: { seconds: number }) {
  const [left, setLeft] = useState(seconds)
  const [until, setUntil] = useState<number | null>(null)
  useEffect(() => {
    if (!until) return
    const tick = () => {
      const now = Math.max(0, Math.ceil((until - Date.now()) / 1000))
      setLeft(now)
      document.title = `${clock(now)} · m5r-search`
      if (now) return
      setUntil(null)
      ;[0, 350, 700, 1400, 1750, 2100].forEach((t) => setTimeout(() => (sound.boop(), buzz(80)), t))
    }
    const timer = setInterval(tick, 200)
    return () => clearInterval(timer)
  }, [until])
  return (
    <div className="flex flex-wrap items-end justify-between gap-6">
      <div>
        <p className="say mb-3 text-[17px]">{left === 0 ? 'Time is up' : until ? 'Keep this page open' : 'Ready when you are'}</p>
        <Big size="clamp(100px, 25vw, 400px)" way={-1}>{clock(left)}</Big>
      </div>
      <div className="flex gap-2">
        {left > 0 && <GlassButton size="xl" icon={until ? <Pause /> : <Play />} onClick={() => (sound.pop(), setUntil(until ? null : Date.now() + left * 1000))}>{until ? 'Wait' : 'Start'}</GlassButton>}
        {left !== seconds && <GlassButton size="xl" className="w-16 !px-0" aria-label="From the start" onClick={() => (setUntil(null), setLeft(seconds))}><RotateCcw /></GlassButton>}
      </div>
    </div>
  )
}

const PIPS: Record<number, number[]> = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] }
function Dice({ count, sides }: { count: number; sides: number }) {
  const roll = () => Array.from({ length: count }, () => random(1, sides))
  const [all, setAll] = useState(roll)
  const [turn, setTurn] = useState(0)
  const total = all.reduce((a, b) => a + b, 0)
  return (
    <div className="flex flex-wrap items-center gap-x-8 gap-y-5">
      <button type="button" aria-label="Roll again" className="flex flex-wrap gap-4 rounded-3xl" onClick={() => (setAll(roll()), setTurn((n) => n + 1), sound.smack(), buzz(20))}>
        {all.map((n, i) => (
          <motion.span key={`${turn}-${i}`} initial={{ y: -90, rotate: -160 - i * 40, scale: 0.7 }} animate={{ y: 0, rotate: ((n * 7 + i * 5) % 13) - 6, scale: 1 }} transition={{ ...spring.roll, delay: i * 0.045 }} className="grid size-28 grid-cols-3 place-items-center rounded-[28px] bg-white p-4 text-black">
            {sides === 6 ? Array.from({ length: 9 }, (_, k) => <i key={k} className="size-5 rounded-full" style={{ background: PIPS[n].includes(k) ? '#0c0c0e' : 'transparent' }} />) : <b className="shout col-span-3 row-span-3 text-[46px]">{n}</b>}
          </motion.span>
        ))}
      </button>
      <p role="status" className="loud text-[30px]">{count > 1 ? `${total} together` : sides === 6 ? '' : `of ${sides}`}<span className="sr-only">{all.join(', ')}</span></p>
      <p className="say text-[16px]">Press to roll again</p>
    </div>
  )
}

function Coin() {
  const [at, setAt] = useState(() => ({ heads: random(0, 1) === 1, turns: 3 }))
  const flip = () => (sound.pop(), buzz(12), setAt((a) => ({ heads: random(0, 1) === 1, turns: a.turns + 4 })))
  return (
    <div className="flex items-center gap-8">
      <button type="button" aria-label="Flip again" onClick={flip} className="rounded-full" style={{ perspective: 900 }}>
        <motion.span key={at.turns} className="grid size-44 place-items-center rounded-full bg-black" initial={{ rotateX: 1080, y: -130 }} animate={{ rotateX: 0, y: 0 }} transition={{ type: 'spring', stiffness: 90, damping: 15 }}>
          {at.heads ? <Face face={{ ...faceFor('a coin'), color: 'lemon', shape: 'circle', hat: 'none' }} size={150} looks /> : <StickerArt id="star" size={128} />}
        </motion.span>
      </button>
      <div>
        <p role="status" className="shout text-[clamp(50px,9vw,110px)]">{at.heads ? 'Heads' : 'Tails'}</p>
        <p className="say mt-4 text-[16px]">Press the coin for another</p>
      </div>
    </div>
  )
}

function Again({ make, small, label }: { make: () => string; small: string; label: string }) {
  const [now, setNow] = useState(make)
  return (
    <Line small={small}>
      <p role="status" className="loud flex min-h-14 items-center text-[clamp(26px,4.4vw,54px)] break-all">{now}</p>
      <div className="mt-6 flex gap-2">
        <CopyIt text={now} />
        <GlassButton size="lg" icon={<RotateCcw />} onClick={() => (sound.tick(), setNow(make()))}>{label}</GlassButton>
      </div>
    </Line>
  )
}
// Without l, 1, O and 0, for whoever has to type it.
const LETTERS = 'abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789-_!?*+'
const password = (n: number) => Array.from({ length: n }, () => LETTERS[random(0, LETTERS.length - 1)]).join('')

function Colour({ hex, rgb, hsl }: { hex: string; rgb: string; hsl: string }) {
  return (
    <div className="flex flex-wrap items-stretch gap-4">
      <motion.div initial={{ scale: 0.6, rotate: -6 }} animate={{ scale: 1, rotate: 0 }} transition={spring.pop} className="h-48 min-w-60 flex-1 rounded-card" style={{ background: hex }} />
      <div className="flex flex-col justify-center gap-2">{[hex, rgb, hsl].map((c) => <CopyIt key={c} text={c} label={c} />)}</div>
    </div>
  )
}

const bare = (t: string) => t.replace(/[×·]/g, '*').replace(/÷/g, '/').replace(/[\s=?]/g, '').toLowerCase()

/** What needed no looking up, as the one thing on the page that is far too big. */
export function Answer({ is, q }: { is: Given; q: string }) {
  const first = useRef(true)
  useEffect(() => {
    if (!first.current) return
    first.current = false
    sound.pop()
  }, [])
  switch (is.kind) {
    case 'number':
      return (
        <div>
          {bare(is.small) !== bare(q) && <p className="say mb-4 text-[19px]">{is.small}</p>}
          <div role="status" className="shout flex h-[clamp(120px,40dvh,430px)]"><FitText max={430} min={30} className="items-center">{is.big}</FitText></div>
          <div className="mt-6"><CopyIt text={is.copy} /></div>
        </div>
      )
    case 'clock':
      return <Clock zone={is.zone} place={is.place} />
    case 'timer':
      return <Timer key={is.seconds} seconds={is.seconds} />
    case 'dice':
      return <Dice key={`${is.count}d${is.sides}`} count={is.count} sides={is.sides} />
    case 'coin':
      return <Coin />
    case 'color':
      return <Colour {...is} />
    case 'password':
      return <Again key={is.length} make={() => password(is.length)} small={`${is.length} letters, made here and told to nobody`} label="Another" />
    case 'pick':
      return <Again key={`${is.from}-${is.to}`} make={() => String(random(is.from, is.to))} small={`From ${is.from} to ${is.to}`} label="Another" />
  }
}
