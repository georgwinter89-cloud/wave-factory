// The page with its settings, and a server whose answers a test can change.
import { settings } from './answers.mjs'
import { reply, settle } from './browser.mjs'
import { computer } from './common.mjs'
import { serve } from './served.mjs'

// The page with the settings open; `get` and `post` are what the server says.
export async function opened({ get = () => settings(), post = () => reply(500), machine = computer(), lang = 'en' } = {}) {
  const says = { get, post }
  const p = await serve({ live: true, lang, say: { '/api/settings': (q, options) => (options ? says.post(JSON.parse(options.body), options) : says.get()) } })
  p.streams[0].say('machine', machine)
  await p.show({ view: 'settings' })
  const [nav, main, foot] = p.$('large-body').children
  const button = (at) => p.find(p.$('large-body'), { at })
  return Object.assign(p, {
    says, nav, main, foot, button,
    slider: [...p.all(main, {})].find((e) => e.tagName === 'INPUT' && e.attrs.type === 'range'),
    message: () => p.find(main, { cls: 'card' }).textContent,
    deltas: () => [...p.all(foot, { cls: 'delta' })].map((d) => d.textContent),
    news: () => (p.find(foot, { cls: 'card' }) || { textContent: '' }).textContent,
    canSave: () => !('disabled' in button('save').attrs),
    sent: () => p.asked.filter((a) => a.body).map((a) => a.body),
    drag: async (gb) => { const s = [...p.all(main, {})].find((e) => e.attrs.type === 'range'); s.value = String(gb); s.heard.input({ target: s }); await settle() },
  })
}
// The answer to a save that did all of it.
export const done = (body, over) => ({
  ...settings(over), said: [], uncommitted: Object.keys(body.project).length > 0,
  done: [...Object.keys(body.machine), ...Object.keys(body.project), ...body.protect, ...body.unprotect],
})
