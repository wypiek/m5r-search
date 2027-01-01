import { type CSSProperties, memo, useEffect, useId, useRef } from 'react'
import { cn } from '../cn'
import type { FaceSpec } from '../faces'
import { tone as toneOf } from '../tones'

/** A closed curve from a radius for each angle, in a 100 × 100 box. */
function ring(radius: (a: number) => number, steps = 96, cx = 50, cy = 50) {
  const points = Array.from({ length: steps }, (_, i) => {
    const a = (i / steps) * Math.PI * 2 - Math.PI / 2
    return [cx + Math.cos(a) * radius(a), cy + Math.sin(a) * radius(a)]
  })
  const mid = (p: number[], q: number[]) => `${((p[0] + q[0]) / 2).toFixed(2)} ${((p[1] + q[1]) / 2).toFixed(2)}`
  return `M${mid(points[steps - 1], points[0])}${points.map((p, i) => `Q${p[0].toFixed(2)} ${p[1].toFixed(2)} ${mid(p, points[(i + 1) % steps])}`).join('')}Z`
}
const squircle = (n: number, r: number) => (a: number) => r / (Math.abs(Math.cos(a)) ** n + Math.abs(Math.sin(a)) ** n) ** (1 / n)

export const SHAPE_PATHS: Record<FaceSpec['shape'], string> = {
  circle: ring(() => 47),
  squircle: ring(squircle(4.2, 45)),
  flower: ring((a) => 40.5 + 7 * Math.abs(Math.cos(4 * a)), 200),
  pebble: ring((a) => 45 + 3 * Math.sin(a + 0.6) + 3.4 * Math.cos(2 * a + 1)),
  clover: ring((a) => 42.5 + 6.2 * Math.cos(4 * (a + Math.PI / 4))),
  egg: ring((a) => 43 + 4.5 * Math.sin(a) - 2.6 * Math.cos(2 * a)),
  cookie: ring((a) => 45 + 2.1 * Math.cos(14 * a)),
  cloud: ring((a) => 41.5 + 5.6 * Math.abs(Math.cos(2.5 * (a + Math.PI / 2))), 140),
  // Six straight sides with their corners taken off.
  gem: ring((a) => 43 / [0, 1, 2].reduce((all, k) => all + Math.abs(Math.cos(a - (k * Math.PI) / 3)) ** 12, 0) ** (1 / 12), 120),
  bread: 'M22 8C7 8 2 19 4 30c1 6 4 9 5 12v40c0 8 4 12 12 12h58c8 0 12-4 12-12V42c1-3 4-6 5-12C98 19 93 8 78 8Z',
}

/** What a face is doing, over what it looks like. */
export type Mood = 'boop' | 'talk' | 'sleep' | 'wow' | 'glee' | 'sad'

const line = { fill: 'none', stroke: 'var(--f-ink)', strokeWidth: 5.4, strokeLinecap: 'round', strokeLinejoin: 'round' } as const
const ink = { fill: 'var(--f-ink)' } as const
const pair = (one: (x: number, side: -1 | 1) => React.ReactNode) => (
  <>
    {one(34, -1)}
    {one(66, 1)}
  </>
)

function Eyes({ kind, mood }: { kind: FaceSpec['eyes']; mood?: Mood }) {
  if (mood === 'boop') return pair((x, s) => <path key={x} {...line} d={`M${x - 6 * s} 37l${11 * s} 6.5l${-11 * s} 6.5`} transform={`translate(${-2 * s} 0)`} />)
  if (mood === 'sleep') return pair((x) => <path key={x} {...line} d={`M${x - 8} 45q8 7 16 0`} />)
  if (mood === 'glee') return pair((x) => <path key={x} {...line} d={`M${x - 8} 47q8 -11 16 0`} />)
  const lid = <ellipse cx={50} cy={44} rx={1} ry={1} opacity={0} />
  switch (kind) {
    case 'dots':
      return pair((x) => <circle key={x} {...ink} cx={x} cy={44} r={5.6} />)
    case 'tall':
      return pair((x) => <rect key={x} {...ink} x={x - 4.6} y={33} width={9.2} height={21} rx={4.6} />)
    case 'wide':
      return pair((x) => (
        <g key={x}>
          <circle cx={x} cy={44} r={12} fill="#fff" />
          <circle className="face-pupil" cx={x} cy={44} r={5.6} fill="#111" />
        </g>
      ))
    case 'sleepy':
      return pair((x) => (
        <g key={x}>
          <path {...ink} d={`M${x - 9} 43h18a9 9 0 0 1-18 0Z`} />
          <path {...line} strokeWidth={4.4} d={`M${x - 11} 42.5h22`} />
        </g>
      ))
    case 'happy':
      return pair((x) => <path key={x} {...line} d={`M${x - 8} 47q8 -11 16 0`} />)
    case 'wink':
      return (
        <>
          <circle {...ink} cx={34} cy={44} r={5.8} />
          <path {...line} d="M58 45q8 -7 16 0" />
        </>
      )
    case 'side':
      return pair((x) => (
        <g key={x}>
          <ellipse cx={x} cy={44} rx={11.5} ry={9} fill="#fff" />
          <circle className="face-pupil" cx={x + 5} cy={44} r={5.4} fill="#111" />
        </g>
      ))
    case 'shades':
      return (
        <g>
          <path fill="#111" d="M15 36h70c2 0 3 2 2.5 4l-2 9c-1.5 7-6 10-13 10h-4c-7 0-11-3.5-13-10l-1.8-6.500c-1-3-6.4-3-7.4 0L44.5 49c-2 6.5-6 10-13 10h-4c-7 0-11.5-3-13-10l-2-9c-.5-2 .5-4 2.5-4Z" />
          <path fill="none" stroke="#fff" strokeWidth={3} strokeLinecap="round" opacity={0.85} d="M25 42l-3 7M67 42l-3 7" />
        </g>
      )
    case 'specs':
      return (
        <g>
          {pair((x) => <circle key={x} cx={x} cy={44} r={12.5} fill="#fff" fillOpacity={0.28} stroke="var(--f-ink)" strokeWidth={4} />)}
          <path {...line} strokeWidth={4} d="M46.5 43q3.5 -3 7 0" />
          {pair((x) => <circle key={x} {...ink} cx={x} cy={44.5} r={4.6} />)}
        </g>
      )
    case 'lashes':
      return pair((x, s) => (
        <g key={x}>
          <ellipse {...ink} cx={x} cy={47} rx={5.6} ry={7} />
          <path {...line} strokeWidth={4} d={`M${x - 9 * s} 42q${8 * s} -9 ${17 * s} -1m${-2 * s} -2l${6 * s} -5m${-13 * s} 1l${3 * s} -6`} />
        </g>
      ))
    case 'cyclops':
      return (
        <g>
          <circle cx={50} cy={42} r={16.5} fill="#fff" />
          <circle className="face-pupil" cx={50} cy={42} r={8} fill="#111" />
          {lid}
        </g>
      )
    case 'sparkle':
      return pair((x) => (
        <g key={x}>
          <circle {...ink} cx={x} cy={44} r={9.5} />
          <circle cx={x + 3} cy={40.5} r={3.2} fill="var(--f-skin)" />
          <circle cx={x - 3} cy={47.5} r={1.6} fill="var(--f-skin)" />
        </g>
      ))
  }
}

function Mouth({ kind, mood }: { kind: FaceSpec['mouth']; mood?: Mood }) {
  if (mood === 'talk') return <ellipse className="face-talk" {...ink} cx={50} cy={67} rx={7} ry={6} />
  if (mood === 'wow' || mood === 'boop') return <ellipse {...ink} cx={50} cy={68} rx={6} ry={7.5} />
  if (mood === 'sleep') return <ellipse className="face-snore" {...ink} cx={50} cy={66} rx={4} ry={4} />
  if (mood === 'sad') return <path {...line} d="M39 70q11 -10 22 0" />
  if (mood === 'glee') return <path {...ink} stroke="var(--f-ink)" strokeWidth={4} strokeLinejoin="round" d="M36 60h28q-2 17 -14 17t-14 -17Z" />
  switch (kind) {
    case 'smile':
      return <path {...line} d="M37 62q13 13 26 0" />
    case 'grin':
      return <path {...ink} stroke="var(--f-ink)" strokeWidth={4} strokeLinejoin="round" d="M36 60h28q-2 16 -14 16t-14 -16Z" />
    case 'flat':
      return <path {...line} d="M40 66h20" />
    case 'oh':
      return <circle {...ink} cx={50} cy={67} r={6} />
    case 'tongue':
      return (
        <g>
          <path fill="#ff5c7a" d="M49 65h13v7a6.5 6.5 0 0 1-13 0Z" />
          <path {...line} d="M37 64q13 5 26 0" />
        </g>
      )
    case 'smirk':
      return <path {...line} d="M41 67q12 4 20 -6" />
    case 'cat':
      return <path {...line} strokeWidth={4.8} d="M37 62q1 7 6.5 7t6.5 -6q1 6 6.5 6t6.5 -7" />
    case 'teeth':
      return (
        <g>
          <rect x={34} y={59} width={32} height={15} rx={7.5} fill="#fff" stroke="#111" strokeWidth={4.2} />
          <path stroke="#111" strokeWidth={2.6} d="M36 66.5h28M44.7 60v13M55.3 60v13" />
        </g>
      )
    case 'wobble':
      return <path {...line} d="M35 67q5 -6 10 0t10 0t10 0" />
    case 'none':
      return null
  }
}

function Hat({ kind }: { kind: FaceSpec['hat'] }) {
  switch (kind) {
    case 'sprout':
      return (
        <g>
          <path d="M50 9V-5" stroke="#1c7a3f" strokeWidth={4.5} strokeLinecap="round" />
          <path fill="#35c46a" d="M50 -4c-3 -13 -14 -15 -23 -13c1 10 10 17 23 13Z" />
          <path fill="#1fa653" d="M50 -4c1 -11 10 -15 20 -12c0 9 -8 16 -20 12Z" />
        </g>
      )
    case 'beanie':
      return (
        <g>
          <circle cx={50} cy={-10} r={7.5} fill="#fff" />
          <path fill="#ff4a2b" d="M14 22C14 2 30 -7 50 -7s36 9 36 29Z" />
          <path stroke="#d52f14" strokeWidth={3.5} strokeLinecap="round" d="M32 3l-3 15M50 -1v17M68 3l3 15" />
          <rect x={9} y={14} width={82} height={15} rx={7.5} fill="#fff" />
        </g>
      )
    case 'bow':
      return (
        <g transform="rotate(16 74 10)">
          <path fill="#ff3d8b" d="M74 10C66 -4 50 -6 49 4v12c1 10 17 8 25 -6Zm0 0c8 -14 24 -16 25 -6v12c-1 10 -17 8 -25 -6Z" />
          <circle cx={74} cy={10} r={6.5} fill="#c91562" />
        </g>
      )
    case 'cap':
      return (
        <g>
          <path fill="var(--soot)" d="M13 24C13 4 29 -5 49 -5s36 9 36 29Z" />
          <path fill="var(--soot)" d="M46 15h46c12 0 20 4 20 9s-6 5 -14 4l-52 -4Z" />
          <circle cx={49} cy={-5} r={4} fill="#fff" />
        </g>
      )
    case 'antenna':
      return (
        <g strokeWidth={4.5} strokeLinecap="round" fill="none" stroke="var(--f-skin)">
          <path d="M36 9C34 -3 30 -7 24 -10M64 9C66 -3 70 -7 76 -10" />
          <circle cx={23} cy={-11} r={6} fill="#ffd426" stroke="none" />
          <circle cx={77} cy={-11} r={6} fill="#ffd426" stroke="none" />
        </g>
      )
    case 'party':
      return (
        <g transform="rotate(-10 50 10)">
          <path fill="#ffd426" strokeLinejoin="round" stroke="#ffd426" strokeWidth={4} d="M31 12L50 -25L69 12Z" />
          <path stroke="#dc1a62" strokeWidth={5} d="M39 -3l17 -9M34 9l28 -14" />
          <circle cx={50} cy={-27} r={7} fill="#fff" />
        </g>
      )
    case 'headphones':
      return (
        <g>
          <path d="M6 48C4 14 24 -3 50 -3s46 17 44 51" fill="none" stroke="var(--soot)" strokeWidth={6.5} strokeLinecap="round" />
          <rect x={-5} y={38} width={18} height={30} rx={8} fill="var(--soot)" />
          <rect x={87} y={38} width={18} height={30} rx={8} fill="var(--soot)" />
        </g>
      )
    case 'halo':
      return <ellipse cx={50} cy={-7} rx={25} ry={7.5} fill="none" stroke="#ffd426" strokeWidth={5.5} />
    case 'horns':
      return (
        <g fill="#dd3020">
          <path d="M20 18C10 12 9 -1 15 -11c3 8 10 13 20 15Z" />
          <path d="M80 18C90 12 91 -1 85 -11c-3 8 -10 13 -20 15Z" />
        </g>
      )
    case 'none':
      return null
  }
}

// One listener moves every face that is looking, however many there are.
const lookers = new Set<SVGSVGElement>()
let pointer = { x: 0, y: 0 }
let queued = false
const turn = () => {
  queued = false
  for (const svg of lookers) {
    const r = svg.getBoundingClientRect()
    if (r.bottom < 0 || r.top > innerHeight) continue
    const dx = pointer.x - (r.left + r.width / 2)
    const dy = pointer.y - (r.top + r.height / 2)
    const far = Math.hypot(dx, dy) || 1
    const reach = Math.min(1, far / 260)
    svg.style.setProperty('--gx', `${((dx / far) * reach * 7).toFixed(2)}px`)
    svg.style.setProperty('--gy', `${((dy / far) * reach * 6).toFixed(2)}px`)
  }
}
if (typeof window !== 'undefined')
  window.addEventListener('pointermove', (e) => {
    pointer = { x: e.clientX, y: e.clientY }
    if (!queued && lookers.size) requestAnimationFrame(turn), (queued = true)
  }, { passive: true })

type Props = { face: FaceSpec; size?: number; mood?: Mood; looks?: boolean; still?: boolean; photo?: string | null; /** The tone this face stands on. On its own colour it gets an outline, or it would vanish. */ on?: string; className?: string; style?: CSSProperties; title?: string }

/** A person. They blink; `looks` makes their eyes follow the pointer. */
export const Face = memo(function Face({ face, size = 48, mood, looks, still, photo, on, className, style, title }: Props) {
  const ref = useRef<SVGSVGElement>(null)
  const clip = useId()
  const tone = toneOf(face.color)
  const shape = SHAPE_PATHS[face.shape]
  useEffect(() => {
    const svg = ref.current
    if (!looks || !svg) return
    lookers.add(svg)
    return () => void lookers.delete(svg)
  }, [looks])
  // Never in step with the face beside it.
  const beat = (face.color.length * 7 + face.shape.length * 5 + face.eyes.length * 3 + face.mouth.length) % 11
  return (
    <svg
      ref={ref}
      viewBox="0 0 100 100"
      width={size}
      height={size}
      role={title ? 'img' : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      className={cn('face block shrink-0 overflow-visible', still && 'face-still', className)}
      style={{ '--f-ink': tone.ink, '--f-skin': tone.bg, '--beat': `${-beat * 0.47}s`, ...style } as CSSProperties}
    >
      {photo ? (
        <>
          <clipPath id={clip}>
            <path d={shape} />
          </clipPath>
          <path d={shape} fill={tone.bg} />
          <image href={photo} width={100} height={100} preserveAspectRatio="xMidYMid slice" clipPath={`url(#${clip})`} />
        </>
      ) : (
        <>
          <path d={shape} fill={tone.bg} {...(on === tone.name ? { stroke: tone.num, strokeWidth: 9, paintOrder: 'stroke' } : {})} />
          <g className="face-look">
            <g className="face-eyes">
              <Eyes kind={face.eyes} mood={mood} />
            </g>
            <Mouth kind={face.mouth} mood={mood} />
          </g>
        </>
      )}
      <Hat kind={face.hat} />
    </svg>
  )
})
