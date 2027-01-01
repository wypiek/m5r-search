import { type ReactNode, useEffect } from 'react'
import { go } from '../go'
import { Room } from '../m5r'
import { GlassButton } from '../m5r/glass'
import { Eyes } from '../parts/Logo'
import { Top } from '../parts/Top'

export function Lost({ say = 'There is nothing at this address.', children }: { say?: string; children?: ReactNode }) {
  useEffect(() => void (document.title = 'Nothing here · m5r-search'), [])
  return (
    <Room tone="tomato" className="flex min-h-dvh flex-col overflow-x-clip">
      <Top look="sad" />
      <main className="flex flex-1 flex-col items-start justify-center gap-10 px-5 pb-20 sm:px-8">
        <Eyes look="sad" className="w-[min(340px,60vw)]" />
        <h1 className="shout max-w-[1100px] text-[clamp(40px,7vw,104px)] text-balance">{say}</h1>
        {children && <p className="text-[19px]">{children}</p>}
        <GlassButton size="xl" onClick={() => go('/')}>Look for something else</GlassButton>
      </main>
    </Room>
  )
}
