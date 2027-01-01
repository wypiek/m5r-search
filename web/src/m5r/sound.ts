/** Little sounds, made on the spot, so there is nothing to download. `setSounds(false)` for quiet. */
let ctx: AudioContext | undefined
let on = true
export const setSounds = (value: boolean) => void (on = value)

function play(make: (ctx: AudioContext, at: number) => void) {
  if (!on) return
  // A browser keeps audio shut until the first press; before that, silence is right.
  if (!ctx && !navigator.userActivation?.hasBeenActive) return
  ctx ??= new AudioContext()
  if (ctx.state === 'suspended') void ctx.resume()
  make(ctx, ctx.currentTime)
}
function tone(ctx: AudioContext, at: number, { from, to = from, time, gain, type = 'sine' }: { from: number; to?: number; time: number; gain: number; type?: OscillatorType }) {
  const osc = ctx.createOscillator()
  const amp = ctx.createGain()
  osc.type = type
  osc.frequency.setValueAtTime(from, at)
  osc.frequency.exponentialRampToValueAtTime(to, at + time)
  amp.gain.setValueAtTime(0.0001, at)
  amp.gain.exponentialRampToValueAtTime(gain, at + 0.004)
  amp.gain.exponentialRampToValueAtTime(0.0001, at + time)
  osc.connect(amp).connect(ctx.destination)
  osc.start(at)
  osc.stop(at + time + 0.02)
}
let hiss: AudioBuffer | undefined
function noise(ctx: AudioContext, at: number, { time, gain, freq, q = 1 }: { time: number; gain: number; freq: number; q?: number }) {
  if (!hiss) {
    hiss = ctx.createBuffer(1, ctx.sampleRate / 2, ctx.sampleRate)
    const data = hiss.getChannelData(0)
    for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1
  }
  const src = ctx.createBufferSource()
  src.buffer = hiss
  const band = ctx.createBiquadFilter()
  band.type = 'bandpass'
  band.frequency.value = freq
  band.Q.value = q
  const amp = ctx.createGain()
  amp.gain.setValueAtTime(gain, at)
  amp.gain.exponentialRampToValueAtTime(0.0001, at + time)
  src.connect(band).connect(amp).connect(ctx.destination)
  src.start(at, Math.random() * 0.2, time + 0.02)
}

export const sound = {
  /** One detent of the dial. */
  tick: () => play((c, t) => (noise(c, t, { time: 0.018, gain: 0.5, freq: 3400, q: 2.5 }), tone(c, t, { from: 190, to: 120, time: 0.028, gain: 0.12 }))),
  /** A sticker landing. */
  smack: () => play((c, t) => (noise(c, t, { time: 0.05, gain: 0.55, freq: 1500, q: 0.8 }), tone(c, t, { from: 340, to: 110, time: 0.09, gain: 0.25 }))),
  pop: () => play((c, t) => tone(c, t, { from: 420, to: 880, time: 0.07, gain: 0.12 })),
  send: () => play((c, t) => (tone(c, t, { from: 520, to: 1040, time: 0.1, gain: 0.09 }), tone(c, t + 0.05, { from: 780, to: 1560, time: 0.1, gain: 0.05 }))),
  get: () => play((c, t) => (tone(c, t, { from: 880, to: 660, time: 0.11, gain: 0.08 }), tone(c, t + 0.07, { from: 1180, to: 1100, time: 0.13, gain: 0.06 }))),
  boop: () => play((c, t) => (tone(c, t, { from: 180, to: 620, time: 0.13, gain: 0.3, type: 'triangle' }), tone(c, t + 0.1, { from: 700, to: 420, time: 0.16, gain: 0.16 }))),
  seal: () => play((c, t) => [392, 523, 659, 784].forEach((f, i) => tone(c, t + i * 0.07, { from: f, time: 0.3, gain: 0.08, type: 'triangle' }))),
}
export const buzz = (pattern: number | number[] = 8) => void navigator.vibrate?.(pattern)
