import { useEffect } from 'react'
import { type Stats, useGet } from '../api'
import { Room } from '../m5r'
import { Eyes } from '../parts/Logo'
import { Sheet } from '../parts/Sheet'
import { Top } from '../parts/Top'

const Code = ({ children }: { children: string }) => <pre tabIndex={0} className="my-5 overflow-x-auto rounded-3xl bg-soft px-6 py-5 text-[16px] leading-[1.6]" style={{ fontFamily: 'ui-monospace, monospace' }}>{children}</pre>

/** For people who found us in the log of their server. */
export function Bot() {
  const { data: s } = useGet<Stats>('/api/stats')
  useEffect(() => void (document.title = 'Who was that on my site? · m5r-search'), [])
  const name = s?.bot ?? 'm5r-search'
  return (
    <Room tone="tangerine" className="flex min-h-dvh flex-col overflow-x-clip">
      <Top />
      <main className="flex flex-1 flex-col">
        <div className="flex flex-wrap items-end justify-between gap-x-12 gap-y-8 px-5 pt-4 pb-12 sm:px-8">
          <h1 className="shout max-w-[1000px] text-[clamp(46px,8vw,124px)]">Who was that on my site?</h1>
          <Eyes className="w-[min(250px,44vw)]" />
        </div>
        <Sheet label="About the crawler">
          <div className="max-w-[820px] px-5 py-12 text-[19px] leading-[1.55] sm:px-8 sm:py-16 [&_h2]:loud [&_h2]:mt-12 [&_h2]:mb-3 [&_h2]:text-[30px]">
            <p className="loud text-[27px] leading-[1.25]">Us. We read pages so that people can find them. This is how we sign the guest book:</p>
            <Code>{s?.agent ?? name}</Code>
            <h2>How we behave</h2>
            <p>We read your robots.txt first and do what it says. We ask for one page at a time and wait at least {s?.delay ?? 1} {s?.delay === 1 ? 'second' : 'seconds'} before the next, or longer if your Crawl-delay says so or your server is slow. When it is tired or says 429, we leave it alone for a while. We do not log in, fill in forms or buy anything.</p>
            <h2>Keep us out of all of it</h2>
            <Code>{`User-agent: ${name}\nDisallow: /`}</Code>
            <h2>Or out of one page</h2>
            <p>We do not keep pages that say so, we do not show a copy of pages that do not want one, and we do not show lines from pages that ask for that.</p>
            <Code>{`<meta name="robots" content="noindex">\n<meta name="robots" content="noarchive">\n<meta name="robots" content="nosnippet">`}</Code>
            <p>It takes effect on our next visit. Somebody who wants it sooner can ask whoever runs this place{s?.agent.includes('+') ? ', whose address is in the line at the top' : ''}.</p>
          </div>
        </Sheet>
      </main>
    </Room>
  )
}
