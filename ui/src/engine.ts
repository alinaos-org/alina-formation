import sample from '../../examples/workspace.json'

export const { models, sources, apps } = sample
export type App = (typeof apps)[number]
export type Model = (typeof models)[number]
export type Answer = App['answers'][number]
export type Mode = 'Single' | 'Compare' | 'Formation'
export type Status = 'streaming' | 'complete' | 'cancelled' | 'error'
export type Spec = { app: string; direct: boolean; models: string[]; sources: string[]; prompt: string }
type Command =
  | { op: 'start' | 'prepare'; input: Spec }
  | { op: 'read'; lane: number; offset: number }
  | { op: 'cancel'; lane: number }
type Chunk = { status: Status; delta: string }
type Reply = { v: 1; error?: string; data?: Chunk | { accepted: true } | { packet: unknown } }
type Bridge = (raw: string) => Promise<Reply>
declare global {
  interface Window {
    formation?: { exchange: Bridge }
    __TAURI__?: { core: { invoke(method: string, args: { frame: string }): Promise<Reply> } }
  }
}
const bridge: Bridge | undefined =
  window.formation?.exchange ??
  (window.__TAURI__ && ((frame) => window.__TAURI__!.core.invoke('exchange', { frame })))
export const runtime = window.formation
  ? 'Electron + Rust'
  : window.__TAURI__
    ? 'Tauri + Rust'
    : 'Browser simulation'

export async function request(run: string, command: Command): Promise<Reply['data']> {
  if (!bridge) return
  const reply = await bridge(JSON.stringify({ v: 1, run, ...command }))
  if (reply.v !== 1 || reply.error || !reply.data) throw Error(reply.error ?? 'Invalid engine reply')
  return reply.data
}

// Pulling from the engine gives each view independent backpressure and cancellation.
export async function play(
  run: string,
  lane: number,
  example: string,
  signal: AbortSignal,
  update: (text: string, status: Status) => void,
) {
  let text = ''
  while (!signal.aborted) {
    await new Promise((resolve) => setTimeout(resolve, 85))
    if (signal.aborted) break
    const offset = Array.from(text).length
    const chunk = await request(run, { op: 'read', lane, offset })
    if (signal.aborted) break
    if (chunk && !('delta' in chunk)) throw Error('Invalid chunk')
    text +=
      chunk?.delta ??
      Array.from(example)
        .slice(offset, offset + 6)
        .join('')
    const status = chunk?.status ?? (text === example ? 'complete' : 'streaming')
    update(text, status)
    if (status !== 'streaming') return
  }
  await request(run, { op: 'cancel', lane })
}

export async function prepare(input: Spec) {
  const reply = await request('preview', { op: 'prepare', input })
  if (reply && 'packet' in reply) return reply.packet
  if (bridge) throw Error('Invalid packet')
  return {
    instruction: input.direct ? undefined : apps.find((a) => a.id === input.app)?.instruction,
    prompt: input.prompt,
    sources: input.sources.map((id) => sources.find((s) => s.id === id)),
  }
}
