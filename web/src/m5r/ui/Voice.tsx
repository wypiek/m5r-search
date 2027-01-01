import { Pause, Play } from 'lucide-react'
import { type KeyboardEvent, type PointerEvent, useEffect, useRef, useState } from 'react'
import { cn } from '../cn'

/** `peaks` are loudnesses from 0 to 1, as many as you like: 48 is plenty. */
export type Voice = { url: string; duration: number | null; peaks?: number[] | null }
const seconds = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`

/** Only one voice at a time, anywhere on the page. */
let speaking: HTMLAudioElement | null = null

export function useVoice(media: Voice) {
  const audio = useRef<HTMLAudioElement | null>(null)
  const [playing, setPlaying] = useState(false)
  const [at, setAt] = useState(0)
  const length = media.duration || 1
  useEffect(() => () => audio.current?.pause(), [])
  useEffect(() => {
    if (!playing) return
    let frame = 0
    const step = () => {
      setAt((audio.current?.currentTime ?? 0) / length)
      frame = requestAnimationFrame(step)
    }
    frame = requestAnimationFrame(step)
    return () => cancelAnimationFrame(frame)
  }, [playing, length])
  const get = () => {
    if (!audio.current) {
      const a = (audio.current = new Audio(media.url))
      a.onplay = () => setPlaying(true)
      a.onpause = () => setPlaying(false)
      a.onended = () => setAt(0)
    }
    return audio.current
  }
  const toggle = () => {
    const a = get()
    if (!a.paused) return a.pause()
    if (speaking !== a) speaking?.pause()
    speaking = a
    void a.play().catch(() => setPlaying(false))
  }
  const seek = (to: number) => {
    const share = Math.min(0.999, Math.max(0, to))
    get().currentTime = share * length
    setAt(share)
  }
  return { playing, at, toggle, seek, length }
}

/** Forty-eight bars of somebody's voice. What has been heard is solid; what is left waits behind it. */
export function Bars({ peaks, at = 0, playing, className, onSeek, count = 48, label }: { peaks: number[] | null; at?: number; playing?: boolean; className?: string; onSeek?: (share: number) => void; count?: number; label?: string }) {
  const all = peaks?.length ? peaks : Array.from({ length: 48 }, () => 0.15)
  const bars = Array.from({ length: count }, (_, i) => Math.max(...all.slice(Math.floor((i * all.length) / count), Math.max(Math.floor((i * all.length) / count) + 1, Math.floor(((i + 1) * all.length) / count)))))
  const share = (e: PointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect()
    onSeek?.((e.clientX - r.left) / r.width)
  }
  return (
    <div
      className={cn('flex h-full w-full items-center gap-[1.6%]', onSeek && 'cursor-pointer touch-none', className)}
      role={onSeek ? 'slider' : undefined}
      tabIndex={onSeek ? 0 : undefined}
      aria-label={onSeek ? label : undefined}
      aria-valuenow={onSeek ? Math.round(at * 100) : undefined}
      onPointerDown={onSeek && ((e) => (e.stopPropagation(), e.currentTarget.setPointerCapture(e.pointerId), share(e)))}
      onPointerMove={onSeek && ((e) => e.buttons && share(e))}
      onClick={(e) => onSeek && e.stopPropagation()}
      onKeyDown={onSeek && ((e: KeyboardEvent) => (e.key === 'ArrowRight' ? onSeek(at + 0.05) : e.key === 'ArrowLeft' ? onSeek(at - 0.05) : undefined))}
    >
      {bars.map((peak, i) => {
        const heard = at * count
        const near = playing ? Math.max(0, 1 - Math.abs(i - heard) / 3) : 0
        return <span key={i} className="min-w-0 flex-1 rounded-full bg-current transition-[height,opacity] duration-150" style={{ height: `${Math.min(100, Math.max(7, peak * 88) * (1 + near * 0.35))}%`, opacity: at > 0 && i > heard ? 0.38 : 1 }} />
      })}
    </div>
  )
}

/** A voice note on one line, for a message or a comment. */
export function VoiceLine({ media, className }: { media: Voice; className?: string }) {
  const voice = useVoice(media)
  return (
    <div className={cn('flex h-10 w-56 items-center gap-3', className)}>
      <button type="button" onClick={voice.toggle} aria-label={voice.playing ? 'Pause' : 'Play voice note'} className="grid size-10 shrink-0 place-items-center rounded-full bg-current/15 transition-transform active:scale-90">
        {voice.playing ? <Pause size={18} fill="currentColor" strokeWidth={0} /> : <Play size={18} fill="currentColor" strokeWidth={0} className="translate-x-px" />}
      </button>
      <Bars peaks={media.peaks ?? null} at={voice.at} playing={voice.playing} onSeek={voice.seek} count={26} label="Voice note" />
      <span className="w-8 shrink-0 text-right text-[13px] tabular-nums opacity-70">{seconds(voice.playing || voice.at ? voice.at * voice.length : voice.length)}</span>
    </div>
  )
}
