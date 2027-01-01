import { Check, Copy, X } from 'lucide-react'
import { type ReactNode, useEffect, useState } from 'react'
import { admin, type Stats, useGet } from '../api'
import { To } from '../go'
import { cn, Face, faceFor, Hardware, Room, sound, tell } from '../m5r'
import { GlassButton, GlassInput, GlassTabs } from '../m5r/glass'
import { Panel, Switch } from '../m5r/hardware'
import { Sheet } from '../parts/Sheet'
import { Top } from '../parts/Top'
import { forgetAll, type Prefs, set, taste, type Taste, usePrefs } from '../prefs'

const SWITCHES = [
  { key: 'safe', name: 'Nothing for adults', say: 'Leaves out pages that are not for children.' },
  { key: 'newTab', name: 'A new tab for everything', say: 'Results open beside this page.' },
  { key: 'remember', name: 'Remember what I looked for', say: 'In this browser. Off means nobody does, not even you.' },
  { key: 'sounds', name: 'Sounds', say: 'Clicks for the dials and smacks for the stickers.' },
  { key: 'calm', name: 'Keep still', say: 'Hardly anything moves.' },
] as const satisfies readonly { key: keyof Prefs; name: string; say: string }[]

const LANGUAGES = { en: 'English', de: 'Deutsch', fr: 'Français', es: 'Español', it: 'Italiano', pt: 'Português', nl: 'Nederlands', pl: 'Polski', sv: 'Svenska', da: 'Dansk', fi: 'Suomi', cs: 'Čeština', tr: 'Türkçe', uk: 'Українська', ru: 'Русский', ja: '日本語', zh: '中文', ko: '한국어', ar: 'العربية' }

const Part = ({ title, say, children, className }: { title: string; say?: ReactNode; children: ReactNode; className?: string }) => (
  <section className={className}>
    <h2 className="loud mb-2 text-[30px]">{title}</h2>
    {say && <p className="mb-6 max-w-[560px] text-[17px] leading-[1.45] text-quiet">{say}</p>}
    {children}
  </section>
)

export function Settings() {
  const p = usePrefs()
  const { data: stats } = useGet<Stats>('/api/stats')
  useEffect(() => void (document.title = 'Settings · m5r-search'), [])
  return (
    <Room tone="sky" className="flex min-h-dvh flex-col overflow-x-clip">
      <Top />
      <main className="flex flex-1 flex-col">
        <h1 className="shout px-5 pt-4 pb-10 text-[clamp(52px,11vw,170px)] sm:px-8">Settings</h1>
        <Sheet label="Settings">
          <div className="mx-auto grid max-w-[1360px] grid-cols-[minmax(0,1fr)] gap-x-24 gap-y-16 px-5 py-12 sm:px-8 sm:py-16 min-[1000px]:grid-cols-[repeat(2,minmax(0,1fr))]">
            <div className="flex flex-col gap-16">
              <Hardware className="w-full">
                <Panel className="w-full rounded-[30px]" screws={false}>
                  <ul className="flex flex-col px-5 py-3 sm:px-7">
                    {SWITCHES.map((s) => (
                      <li key={s.key}>
                        <label className="flex cursor-pointer items-center justify-between gap-6 py-4">
                          <span><span className="loud block text-[19px] text-white">{s.name}</span><span className="mt-1 block text-[15px] leading-[1.35] text-white/70">{s.say}</span></span>
                          <Switch aria-label={s.name} checked={p[s.key]} onCheckedChange={(on) => (set({ [s.key]: on, ...(s.key === 'remember' && !on && { recent: [] }) }), sound.tick())} />
                        </label>
                      </li>
                    ))}
                  </ul>
                </Panel>
              </Hardware>
              <Part title="Paper">
                <GlassTabs aria-label="Paper" size="lg" className="mt-4" options={[{ value: 'auto', label: 'Like my device' }, { value: 'light', label: 'White' }, { value: 'dark', label: 'Black' }]} value={p.theme} onValueChange={(theme) => (sound.tick(), set({ theme: theme as Prefs['theme'] }))} />
              </Part>
              <Part title="Languages" say="Pages in these come first. Without any, all of them are the same to us.">
                <div className="flex flex-wrap gap-2">
                  {Object.entries(LANGUAGES).map(([id, name]) => {
                    const on = p.langs.includes(id)
                    return <button key={id} type="button" lang={id} aria-pressed={on} onClick={() => (sound.tick(), set({ langs: on ? p.langs.filter((l) => l !== id) : [...p.langs, id] }))} className={cn('say rounded-full px-4 py-2 text-[16px] transition-[background,color,transform] duration-200 ease-pop active:scale-95', on ? 'bg-ink text-paper' : 'bg-soft hover:scale-105')}>{name}</button>
                  })}
                </div>
              </Part>
            </div>
            <div className="flex flex-col gap-16">
              <Part title="Your sites" say="What you said about places. It changes the order of your results and nobody else’s.">
                {(['more', 'less', 'never'] as const).map((t) => <Sites key={t} kind={t} all={p[t]} />)}
                <Add />
              </Part>
              <MakeDefault />
              {stats?.admin && <Key />}
              <Part title="Forget all of this" say="Settings, stickers, sites and what you looked for. We cannot bring it back, because we never had it.">
                <GlassButton size="lg" onClick={() => confirm('Forget settings, stickers and sites?') && (forgetAll(), tell('Who are you again?'))}>Forget everything</GlassButton>
              </Part>
            </div>
          </div>
        </Sheet>
      </main>
    </Room>
  )
}

const NAMES: Record<Taste, string> = { more: 'More of', less: 'Less of', never: 'None of' }
function Sites({ kind, all }: { kind: Taste; all: string[] }) {
  if (!all.length) return null
  return (
    <div className="mb-6">
      <h3 className="say mb-3 text-[16px]">{NAMES[kind]}</h3>
      <ul className="flex flex-col gap-2">{all.map((s) => <li key={s} className="flex items-center gap-3"><Face face={faceFor(s)} size={40} /><To to={`/site/${s}`} className="loud min-w-0 flex-1 truncate text-[20px]">{s}</To><button type="button" aria-label={`Forget ${s}`} className="grid size-10 place-items-center rounded-full opacity-50 hover:opacity-100" onClick={() => (sound.tick(), taste(s, null))}><X size={19} /></button></li>)}</ul>
    </div>
  )
}

function Add() {
  const [site, setSite] = useState('')
  const plain = site.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/^www\./, '').replace(/[/?#].*$/, '')
  const good = /^[^\s/]+\.[^\s/.]{2,}$/.test(plain)
  return (
    <div className="flex flex-col gap-3">
      <GlassInput size="lg" aria-label="A site" placeholder="example.com" autoCapitalize="none" spellCheck={false} value={site} onValueChange={(v: string) => setSite(v)} />
      <div className="flex gap-2">{(['more', 'less', 'never'] as const).map((t) => <GlassButton key={t} disabled={!good} onClick={() => (sound.pop(), taste(plain, t), setSite(''))}>{NAMES[t]}</GlassButton>)}</div>
    </div>
  )
}

function MakeDefault() {
  const [done, setDone] = useState(false)
  const address = `${location.origin}/search?q=%s`
  return (
    <Part title="In your browser" say="Firefox: right click the address bar and add it. Chrome and others: settings, search engines, add a new one with this address.">
      <div className="flex flex-wrap items-center gap-3">
        <code className="say rounded-2xl bg-soft px-4 py-3 text-[15px] break-all">{address}</code>
        <GlassButton size="lg" icon={done ? <Check /> : <Copy />} onClick={() => void navigator.clipboard.writeText(address).then(() => (sound.pop(), setDone(true), setTimeout(() => setDone(false), 1400)))}>{done ? 'Copied' : 'Copy'}</GlassButton>
      </div>
      <p className="mt-5 max-w-[560px] text-[16px] leading-[1.5] text-quiet">Without JavaScript there is <a href="/lite" className="underline">a very plain one</a>. Typing / goes to the question, j and k walk through the results, and !w, !gh or !map take you to somebody else.</p>
    </Part>
  )
}

/** For whoever runs this. Everybody else has no key, and nothing to do with one. */
function Key() {
  const key = usePrefs().key
  const [typed, setTyped] = useState('')
  const enter = () =>
    admin('check', {}, typed.trim())
      .then(() => (set({ key: typed.trim() }), setTyped(''), sound.pop(), tell('Hello, boss', { text: 'You can send us places now, over at Out there.' })))
      .catch((e: Error) => tell('That is not the key', { text: e.message }))
  return (
    <Part title="Do you run this?" say={key ? 'You have the key. It stays in this browser.' : 'Then you have a key. It was made by you, in the file called .env.'}>
      {key ? (
        <GlassButton size="lg" onClick={() => set({ key: '' })}>Give the key back</GlassButton>
      ) : (
        <form onSubmit={(e) => (e.preventDefault(), void enter())} className="flex gap-2">
          <GlassInput size="lg" type="password" autoComplete="off" className="min-w-0 flex-1" aria-label="The key" placeholder="The key" value={typed} onValueChange={(v: string) => setTyped(v)} />
          <GlassButton size="lg" type="submit" disabled={!typed.trim()}>Enter</GlassButton>
        </form>
      )}
    </Part>
  )
}
