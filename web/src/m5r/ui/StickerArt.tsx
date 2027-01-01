import { type CSSProperties, memo, type ReactNode } from 'react'
import { cn } from '../cn'

/** Lettering cut from the house type: wide, black and round. */
const Say = ({ children, x = 60, y = 74, size = 40, fill, turn = 0, wide = 110 }: { children: string; x?: number; y?: number; size?: number; fill: string; turn?: number; wide?: number }) => (
  <text x={x} y={y} textAnchor="middle" fontSize={size} fill={fill} transform={`rotate(${turn} ${x} ${y})`} style={{ fontFamily: 'var(--font-sans)', fontWeight: 1000, fontStretch: `${wide}%`, letterSpacing: '-0.03em' }}>
    {children}
  </text>
)
const Dot = ({ x, y, r = 4.5, fill = '#111' }: { x: number; y: number; r?: number; fill?: string }) => <circle cx={x} cy={y} r={r} fill={fill} />
const line = (stroke = '#111', strokeWidth = 5) => ({ fill: 'none', stroke, strokeWidth, strokeLinecap: 'round' as const, strokeLinejoin: 'round' as const })

const burst = (points: number, outer: number, inner: number) =>
  'M' + Array.from({ length: points * 2 }, (_, i) => {
    const a = (i / (points * 2)) * Math.PI * 2 - Math.PI / 2
    const r = i % 2 ? inner : outer
    return `${(60 + Math.cos(a) * r).toFixed(1)} ${(60 + Math.sin(a) * r).toFixed(1)}`
  }).join('L') + 'Z'

const HEART = 'M60 104C24 80 12 60 12 42C12 24 25 14 38 14c10 0 17 5 22 13c5-8 12-13 22-13c13 0 26 10 26 28c0 18-12 38-48 62Z'
const FLAME = 'M58 8c4 18 32 28 32 60c0 24-14 42-32 42S26 92 26 70c0-14 7-22 12-30c2 8 5 11 9 12C45 36 48 20 58 8Z'

/** Each sticker: what its white paper is cut around, and what is printed on it. Both in a 120 box.
    To add your own, add it here. If you store which ones people used, never rename one. */
const ART = {
  heart: { cut: <path d={HEART} />, print: <><path d={HEART} fill="#ff2e44" /><path d="M28 46c-1-9 4-16 11-17" {...line('#ff9ba4', 7)} /></> },
  lol: { cut: <rect x={6} y={28} width={108} height={60} rx={30} />, print: <><rect x={6} y={28} width={108} height={60} rx={30} fill="#ffd426" /><Say fill="#111" size={47} y={74}>lol</Say></> },
  fire: {
    cut: <path d={FLAME} />,
    print: <><path d={FLAME} fill="#ff5a1f" /><path d="M58 60c2 8 16 14 16 29c0 11-7 19-16 19s-17-8-17-19c0-8 5-12 7-17c2 4 4 5 6 5c-1-7 1-12 4-17Z" fill="#ffd426" /><Dot x={51} y={88} r={3.2} /><Dot x={65} y={88} r={3.2} /><path d="M54 95q4 3.5 8 0" {...line('#111', 3.2)} /></>,
  },
  nope: { cut: <rect x={4} y={34} width={112} height={50} rx={12} transform="rotate(-7 60 60)" />, print: <><rect x={4} y={34} width={112} height={50} rx={12} fill="#111" transform="rotate(-7 60 60)" /><Say fill="#ff9dd0" size={35} y={71} turn={-7} wide={100}>nope</Say></> },
  star: {
    cut: <path d={burst(5, 52, 27)} strokeLinejoin="round" stroke="#fff" strokeWidth={16} />,
    print: <><path d={burst(5, 52, 27)} fill="#ffc21a" stroke="#ffc21a" strokeWidth={12} strokeLinejoin="round" /><Dot x={50} y={58} /><Dot x={70} y={58} /><path d="M51 70q9 8 18 0" {...line()} /></>,
  },
  eyes: {
    cut: <g><ellipse cx={37} cy={60} rx={26} ry={34} /><ellipse cx={83} cy={60} rx={26} ry={34} /></g>,
    print: <><ellipse cx={37} cy={60} rx={24} ry={32} fill="#fff" stroke="#111" strokeWidth={5} /><ellipse cx={83} cy={60} rx={24} ry={32} fill="#fff" stroke="#111" strokeWidth={5} /><ellipse cx={29} cy={66} rx={11} ry={15} fill="#111" /><ellipse cx={75} cy={66} rx={11} ry={15} fill="#111" /><Dot x={33} y={60} r={4} fill="#fff" /><Dot x={79} y={60} r={4} fill="#fff" /></>,
  },
  wow: { cut: <path d={burst(13, 57, 44)} strokeLinejoin="round" stroke="#fff" strokeWidth={8} />, print: <><path d={burst(13, 57, 44)} fill="#2454ff" strokeLinejoin="round" stroke="#2454ff" strokeWidth={4} /><Say fill="#fff" size={33} y={72} turn={-6}>wow</Say></> },
  melt: {
    cut: <path d="M60 12c26 0 46 19 46 44c0 10-2 18-2 26c0 9-12 9-13 0c-1-5-7-5-8 1c-2 9 0 23-8 23s-6-12-9-17c-3-4-9-3-10 2c-1 8-12 9-13 0c0-7-8-7-9-1c-2 9-15 9-16-1c-1-10-4-20-4-33C14 31 34 12 60 12Z" />,
    print: <><path d="M60 12c26 0 46 19 46 44c0 10-2 18-2 26c0 9-12 9-13 0c-1-5-7-5-8 1c-2 9 0 23-8 23s-6-12-9-17c-3-4-9-3-10 2c-1 8-12 9-13 0c0-7-8-7-9-1c-2 9-15 9-16-1c-1-10-4-20-4-33C14 31 34 12 60 12Z" fill="#ffd426" /><ellipse cx={45} cy={47} rx={5} ry={8} fill="#111" /><ellipse cx={77} cy={51} rx={5} ry={8} fill="#111" /><path d="M43 66q17 14 36 4" {...line()} /></>,
  },
  yes: { cut: <circle cx={60} cy={60} r={48} />, print: <><circle cx={60} cy={60} r={48} fill="#14b55f" /><path d="M36 62l17 17l32-37" {...line('#fff', 14)} /></> },
  cry: {
    cut: <circle cx={60} cy={60} r={48} />,
    print: <><circle cx={60} cy={60} r={48} fill="#8fd0ff" /><path d="M32 52q9-8 18 0M70 52q9-8 18 0" {...line()} /><path d="M34 60h14v42c-6-2-11-5-14-8ZM72 60h14v34c-4 4-9 6-14 8Z" fill="#2c86ff" /><path d="M50 80q10-10 20 0" {...line()} /></>,
  },
  bolt: { cut: <path d="M70 6L22 68h28l-8 46l52-66H64Z" strokeLinejoin="round" stroke="#fff" strokeWidth={10} />, print: <path d="M70 6L22 68h28l-8 46l52-66H64Z" fill="#ffd426" stroke="#ffd426" strokeWidth={6} strokeLinejoin="round" /> },
  cherry: {
    cut: <g><circle cx={38} cy={80} r={25} /><circle cx={84} cy={74} r={25} /><path d="M40 58C44 36 58 20 78 10M84 52C86 34 84 22 78 10" fill="none" stroke="#fff" strokeWidth={16} strokeLinecap="round" /><path d="M78 12c12-12 28-8 34 2c-10 10-24 10-34-2Z" stroke="#fff" strokeWidth={8} /></g>,
    print: <><path d="M40 58C44 36 58 20 78 10M84 52C86 34 84 22 78 10" {...line('#1c7a3f', 6)} /><path d="M78 12c12-12 28-8 34 2c-10 10-24 10-34-2Z" fill="#35c46a" /><circle cx={38} cy={80} r={25} fill="#e81e3c" /><circle cx={84} cy={74} r={25} fill="#e81e3c" /><path d="M24 76c1-7 5-10 10-11M70 70c1-7 5-10 10-11" {...line('#ff9aa8', 5)} /></>,
  },
  real: { cut: <rect x={8} y={30} width={104} height={58} rx={29} transform="rotate(6 60 60)" />, print: <><rect x={8} y={30} width={104} height={58} rx={29} fill="#dd3020" transform="rotate(6 60 60)" /><Say fill="#fff" size={38} y={73} turn={6} wide={100}>real</Say></> },
  daisy: {
    cut: <g>{Array.from({ length: 8 }, (_, i) => <ellipse key={i} cx={60} cy={28} rx={14} ry={24} transform={`rotate(${i * 45} 60 60)`} />)}</g>,
    print: <>{Array.from({ length: 8 }, (_, i) => <ellipse key={i} cx={60} cy={28} rx={12} ry={22} fill={i % 2 ? '#ff9dd0' : '#ffb7dd'} transform={`rotate(${i * 45} 60 60)`} />)}<circle cx={60} cy={60} r={23} fill="#ffc21a" /><Dot x={52} y={57} r={3.6} /><Dot x={68} y={57} r={3.6} /><path d="M52 66q8 7 16 0" {...line('#111', 4)} /></>,
  },
  missu: { cut: <path d="M14 30a18 18 0 0 1 18-18h56a18 18 0 0 1 18 18v42a18 18 0 0 1-18 18H62L42 110V90H32a18 18 0 0 1-18-18Z" />, print: <><path d="M14 30a18 18 0 0 1 18-18h56a18 18 0 0 1 18 18v42a18 18 0 0 1-18 18H62L42 110V90H32a18 18 0 0 1-18-18Z" fill="#c9b0ff" /><Say fill="#1e0b4a" size={30} y={48} wide={100}>miss</Say><Say fill="#1e0b4a" size={34} y={78} wide={130}>u</Say></> },
  ghost: {
    cut: <path d="M60 8c26 0 42 18 42 46v50c0 8-9 9-14 3c-4-5-9-5-14 0c-5 6-9 6-14 0c-5-5-9-5-14 0c-5 6-9 6-14 0c-5 6-14 5-14-3V54C18 26 34 8 60 8Z" />,
    print: <><path d="M60 8c26 0 42 18 42 46v50c0 8-9 9-14 3c-4-5-9-5-14 0c-5 6-9 6-14 0c-5-5-9-5-14 0c-5 6-9 6-14 0c-5 6-14 5-14-3V54C18 26 34 8 60 8Z" fill="#e9ecf5" /><ellipse cx={46} cy={50} rx={6} ry={9} fill="#111" /><ellipse cx={74} cy={50} rx={6} ry={9} fill="#111" /><ellipse cx={60} cy={72} rx={7} ry={9} fill="#111" /></>,
  },
  mwah: { cut: <path d={HEART} />, print: <><path d={HEART} fill="#f9479d" /><Say fill="#fff" size={25} y={60} wide={90}>mwah</Say></> },
  dizzy: {
    cut: <circle cx={60} cy={60} r={48} />,
    print: <><circle cx={60} cy={60} r={48} fill="#a2ebc0" /><path d="M42 48m0 0c2-2 5 1 3 4c-3 4-10 1-9-5c1-8 13-9 16 0M78 48m0 0c2-2 5 1 3 4c-3 4-10 1-9-5c1-8 13-9 16 0" {...line('#111', 4)} /><path d="M38 78q6-7 11 0t11 0t11 0t11 0" {...line()} /></>,
  },
  cool: {
    cut: <circle cx={60} cy={60} r={48} />,
    print: <><circle cx={60} cy={60} r={48} fill="#ff7420" /><path d="M20 44h80c2 0 3 2 2.5 4c-2 14-8 21-20 21c-11 0-16-6-18-15c-1-4-8-4-9 0c-2 9-7 15-18 15c-12 0-18-7-20-21c-.5-2 .5-4 2.5-4Z" fill="#111" /><path d="M33 50l-4 8M78 50l-4 8" {...line('#fff', 4)} /><path d="M46 82q14 8 26-4" {...line()} /></>,
  },
  party: {
    cut: <rect x={7} y={22} width={106} height={76} rx={22} />,
    print: <><rect x={7} y={22} width={106} height={76} rx={22} fill="#006f7c" /><Say fill="#ffd426" size={37} y={73} wide={88}>party</Say><Dot x={24} y={36} r={4} fill="#ff9dd0" /><Dot x={97} y={38} r={4} fill="#ff7420" /><Dot x={60} y={33} r={3} fill="#fff" /><Dot x={36} y={87} r={3} fill="#fff" /><Dot x={84} y={86} r={4} fill="#ff9dd0" /></>,
  },
} satisfies Record<string, { cut: ReactNode; print: ReactNode }>

export type StickerId = keyof typeof ART
export const STICKERS = Object.keys(ART) as StickerId[]
/** Read out loud, for the ones whose id is not a word. */
export const stickerName = (id: StickerId) => ({ melt: 'melting', cry: 'crying', bolt: 'lightning', cherry: 'cherries', missu: 'miss u' } as Partial<Record<StickerId, string>>)[id] ?? id

/** A die-cut sticker: a print on white paper, with a little lift off the page. */
export const StickerArt = memo(function StickerArt({ id, size = 84, className, style }: { id: StickerId; size?: number; className?: string; style?: CSSProperties }) {
  const art = ART[id]
  return (
    <svg viewBox="-8 -8 136 136" width={size} height={size} aria-hidden className={cn('block overflow-visible', className)} style={{ filter: 'drop-shadow(0 1px 0 rgb(0 0 0 / .18)) drop-shadow(0 4px 6px rgb(0 0 0 / .16))', ...style }}>
      <g fill="#fff" stroke="#fff" strokeWidth={12} strokeLinejoin="round">
        {art.cut}
      </g>
      {art.print}
    </svg>
  )
})
