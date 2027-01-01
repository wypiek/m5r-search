import { type CSSProperties, type HTMLAttributes, useEffect, useRef } from 'react'
import { cn } from '../cn'
import { tone as toneOf, type ToneName } from '../tones'

/**
 * A page, a panel or a card in one colour. Inside it `bg-room`, `text-room-num` and `text-room-ink` follow.
 *
 * Liquid Glass decides between light and dark by the background of the elements it sits in. So the colour is
 * painted on a sheet behind the content, not on the room itself, and the glass stays clear on all twelve.
 */
export function Room({ tone, className, style, children, ...rest }: { tone: ToneName } & HTMLAttributes<HTMLDivElement>) {
  const t = toneOf(tone)
  const box = useRef<HTMLDivElement>(null)
  const was = useRef(tone)
  useEffect(() => {
    if (was.current === tone) return
    was.current = tone
    // Glass keeps its picture of the page until it is told of a change. It listens for `data-theme`, so writing it again is telling.
    const look = setTimeout(() => box.current && (box.current.dataset.theme = 'light'), 520)
    return () => clearTimeout(look)
  }, [tone])
  return (
    <div ref={box} data-theme="light" data-room={tone} className={cn('relative isolate bg-white text-room-ink', className)} style={{ '--room': t.bg, '--room-num': t.num, '--room-ink': t.ink, ...style } as CSSProperties} {...rest}>
      <div aria-hidden className="absolute inset-0 -z-10 rounded-[inherit] bg-room transition-colors duration-500 ease-glide" />
      {children}
    </div>
  )
}
