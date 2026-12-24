// The page with a document that has switches, and a server of the notes whose answers a test can change.
import { notes } from './answers.mjs'
import { reply, settle } from './browser.mjs'
import { serve } from './served.mjs'

// The page with the document `key` open. `get()` and `post(change)` are what the server says; `at` finds a button, `on` says
// whether it is the one that holds.
export async function opened(key, { state = notes(), post = () => reply(500), ...options } = {}) {
  const says = { get: () => state, post }
  const p = await serve({ live: true, ...options, say: { '/api/notes': (q, o) => (o.body ? says.post(JSON.parse(o.body).change) : says.get()), ...options.say } })
  await p.show({ view: 'doc', key })
  const body = p.$('large-body')
  const at = (k) => p.find(body, { at: k })
  const on = (k) => at(k).attrs['aria-pressed'] === 'true'
  return Object.assign(p, {
    says, at, on, state,
    main: () => body.children[1].textContent,
    side: () => body.children[2].textContent,
    warns: () => [...p.all(body.children[1], { cls: 'warn' })].map((c) => c.textContent),
    // The number beside a document in the list; nothing where nothing waits.
    waits: (doc) => { const n = p.find(at(doc), { cls: 'waiting' }); return n ? n.textContent : '' },
    sent: () => p.asked.filter((a) => a.body).map((a) => a.body.change),
    // Lets the page draw for some seconds, as the board does.
    pass: async (ms) => { for (let i = 0; i < ms / 500; i++) { p.frames(1, 500); await settle() } await settle() },
  })
}
// An answer the test holds back: `[promise, done]`.
export const held = () => { let done; return [new Promise((d) => { done = d }), done] }
export const without = (o, ...keys) => { const s = notes(); for (const k of keys) s[k] = null; return Object.assign(s, o) }
export const spec = (id, over, state = notes()) => { Object.assign(state.spec.points.find((x) => x.id === id), over); return state }
