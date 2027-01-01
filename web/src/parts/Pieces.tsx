import type { Piece } from '../api'
import { cn } from '../m5r'

export const Pieces = ({ all }: { all: Piece[] }) => all.map((p, i) => (p.hit ? <mark key={i}>{p.text}</mark> : <span key={i}>{p.text}</span>))

/** A picture that leaves quietly when it is not there. */
export function Photo({ src, alt, className, onGone }: { src: string; alt: string; className?: string; onGone?: () => void }) {
  return <img src={src} alt={alt} loading="lazy" decoding="async" className={cn('block bg-soft object-cover', className)} onError={(e) => ((e.currentTarget.style.display = 'none'), onGone?.())} />
}
