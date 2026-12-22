// A stand-in for the browser, just large enough to run the whole page: index.html's elements and its scripts in their
// order. Time, the server's answers and the live stream are in the test's hands.
import vm from 'node:vm'
import { read } from './common.mjs'

class Element {
  constructor(tag) {
    Object.assign(this, { tagName: tag.toUpperCase(), nodeType: 1, attrs: {}, dataset: {}, style: {}, childNodes: [], heard: {} })
    Object.assign(this, { value: '', className: '', clientWidth: 1600, clientHeight: 900, offsetHeight: 20 })
  }

  get children() { return this.childNodes.filter((n) => n.nodeType === 1) }
  get textContent() { return this.childNodes.map((n) => n.textContent).join('') }
  set textContent(text) { this.childNodes = [{ nodeType: 3, textContent: String(text) }] }

  get classList() {
    const names = () => new Set(this.className.split(' ').filter(Boolean))
    const set = (name, on) => {
      const all = names()
      if (on) all.add(name); else all.delete(name)
      this.className = [...all].join(' ')
    }
    return {
      contains: (name) => names().has(name), add: (name) => set(name, true), remove: (name) => set(name, false),
      toggle: (name, on = !names().has(name)) => set(name, on),
    }
  }

  setAttribute(k, v) { if (k === 'value') this.value = v; else this.attrs[k] = v }
  addEventListener(name, act) { this.heard[name] = act }
  append(...kids) { this.childNodes.push(...kids) }
  replaceChildren(...kids) {
    this.childNodes = kids
    // A list always has one of its options chosen.
    if (this.tagName === 'SELECT' && !kids.some((k) => k.value === this.value)) this.value = kids.length ? kids[0].value : ''
  }

  cloneNode() { return Object.assign(new Element(this.tagName), { copy: shape(this) }) }
  isEqualNode(other) { return (this.copy || shape(this)) === (other.copy || shape(other)) }
  getBoundingClientRect() { return { left: 0, top: 0 } }
  getContext() { return this.ctx ||= canvas() }
}

const shape = (n) => (n.nodeType === 3 ? n.textContent : [n.tagName, n.className, n.style.cssText, JSON.stringify(n.attrs), ...n.childNodes.map(shape)].join('|'))

const canvas = () => new Proxy({ measureText: (t) => ({ width: String(t).length * 5 }) }, {
  get: (o, k) => (k in o ? o[k] : () => ({ addColorStop() {} })),
  set: (o, k, v) => { o[k] = v; return true },
})

// The elements of index.html that the scripts look for: those with an id, or with a phrase or a tooltip.
function elements(html) {
  const all = []
  for (const [, tag, rest] of html.matchAll(/<([a-z]+)((?:\s+[a-z-]+(?:="[^"]*")?)+)\s*>/g)) {
    const attrs = Object.fromEntries([...rest.matchAll(/([a-z-]+)="([^"]*)"/g)].map((m) => [m[1], m[2]]))
    const e = Object.assign(new Element(tag), { id: attrs.id, className: attrs.class || '' })
    for (const [k, v] of Object.entries(attrs)) if (k.startsWith('data-')) e.dataset[k.slice(5)] = v
    all.push(e)
  }
  return all
}

// Lets every promise that can go on do so.
export const settle = () => new Promise((done) => setImmediate(done))

// `answer(url)` is what the server says to a request, or a promise of it; nothing is an error.
export async function open(answer, { hash = '', languages = ['en-GB'], stored = null } = {}) {
  const html = read('index.html')
  const all = elements(html)
  const byId = new Map(all.filter((e) => e.id).map((e) => [e.id, e]))
  byId.get('rp-speed').value = '60'
  byId.get('rp-after').value = '6'
  const heard = {}
  const page = { later: () => {}, streams: [], store: new Map(stored ? [['wellenblick.lang', stored]] : []), now: performance.now() }
  let next = null
  const sandbox = {
    performance, console, URLSearchParams,
    document: {
      documentElement: {}, getElementById: (id) => byId.get(id) || null,
      querySelectorAll: (q) => all.filter((e) => e.dataset[q.slice(6, -1)]),
      createElement: (tag) => new Element(tag), createTextNode: (t) => ({ nodeType: 3, textContent: t }),
    },
    location: { hash }, navigator: { languages },
    history: { replaceState: (_, __, address) => { sandbox.location.hash = address === '#' ? '' : address } },
    localStorage: { getItem: (k) => page.store.get(k) ?? null, setItem: (k, v) => page.store.set(k, v) },
    fetch: async (url) => {
      const body = await answer(url)
      return { ok: body !== undefined, json: async () => JSON.parse(JSON.stringify(body)) }
    },
    EventSource: class {
      constructor(url) { Object.assign(this, { url, on: {}, closed: false }); page.streams.push(this) }
      addEventListener(name, act) { this.on[name] = act }
      close() { this.closed = true }
      say(name, value) { this.on[name]({ data: JSON.stringify(value) }) }
    },
    ResizeObserver: class { observe() {} },
    requestAnimationFrame: (act) => { next = act },
    setTimeout: (act) => { page.later = act },
    addEventListener: (name, act) => { heard[name] = act },
    innerHeight: 1000, devicePixelRatio: 1,
  }
  sandbox.window = sandbox
  const context = vm.createContext(sandbox)
  page.scripts = [...html.matchAll(/<script src="\/app\/([^"]+)"/g)].map((m) => m[1])
  for (const name of page.scripts) vm.runInContext(read(name), context, { filename: name })
  // Names of the page's own, such as `A` or `seek`.
  page.get = (code) => vm.runInContext(code, context)
  page.$ = (id) => byId.get(id)
  page.heard = heard
  page.goTo = async (address) => { sandbox.location.hash = address; heard.hashchange(); await settle() }
  page.address = () => sandbox.location.hash
  // Draws this many pictures, `ms` apart.
  page.frames = (n, ms = 50) => { for (let i = 0; i < n; i++) next(page.now += ms) }
  await settle()
  await settle()
  return page
}
