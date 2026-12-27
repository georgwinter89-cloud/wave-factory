// A stand-in for the browser, just large enough to run the whole page: index.html's elements and its scripts in their
// order. Time, the server's answers and the live stream are in the test's hands.
import vm from 'node:vm'
import { read } from './common.mjs'

// The element that has the keyboard, in the page opened last.
let active = null

class Element {
  constructor(tag) {
    Object.assign(this, { tagName: tag.toUpperCase(), nodeType: 1, attrs: {}, dataset: {}, style: {}, childNodes: [], heard: {} })
    Object.assign(this, { value: '', className: '', clientWidth: 1600, clientHeight: 900, offsetHeight: 20, scrollTop: 0 })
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
      contains: (name) => names().has(name),
      add: (...all) => all.forEach((name) => set(name, true)), remove: (...all) => all.forEach((name) => set(name, false)),
      toggle: (name, on = !names().has(name)) => set(name, on),
    }
  }

  setAttribute(k, v) {
    if (k === 'value') this.value = v; else this.attrs[k] = v
    if (k.startsWith('data-')) this.dataset[k.slice(5)] = String(v)
  }
  addEventListener(name, act) { this.heard[name] = act }
  append(...kids) {
    for (const k of kids) k.parent = this
    this.childNodes.push(...kids)
  }
  replaceWith(other) {
    const { parent } = this
    parent.childNodes[parent.childNodes.indexOf(this)] = Object.assign(other, { parent })
  }
  remove() { this.parent.childNodes = this.parent.childNodes.filter((k) => k !== this) }
  replaceChildren(...kids) {
    for (const k of kids) k.parent = this
    this.childNodes = kids
    // A list always has one of its options chosen.
    if (this.tagName === 'SELECT' && !kids.some((k) => k.value === this.value)) this.value = kids.length ? kids[0].value : ''
  }

  contains(other) { return other === this || this.children.some((c) => c.contains(other)) }
  // Only `[data-…]` is asked for.
  querySelectorAll(q) { return this.children.flatMap((c) => [...(c.dataset[q.slice(6, -1)] === undefined ? [] : [c]), ...c.querySelectorAll(q)]) }
  focus() { active = this }

  cloneNode() { return Object.assign(new Element(this.tagName), { copy: shape(this) }) }
  isEqualNode(other) { return (this.copy || shape(this)) === (other.copy || shape(other)) }
  getBoundingClientRect() { return { left: 0, top: 0 } }
  getContext() { return this.ctx ||= canvas() }
}

const shape = (n) => (n.nodeType === 3 ? n.textContent : [n.tagName, n.className, n.style.cssText, JSON.stringify(n.attrs), ...n.childNodes.map(shape)].join('|'))

// Draws nothing; `arcs` keeps the colour of every circle.
const canvas = () => new Proxy({ arcs: [], measureText: (t) => ({ width: String(t).length * 5 }) }, {
  get: (o, k) => (k in o ? o[k] : k === 'arc' ? () => { o.arcs.push(o.fillStyle) } : () => ({ addColorStop() {} })),
  set: (o, k, v) => { o[k] = v; return true },
})

// The elements of index.html that the scripts look for: those with an id, or with a phrase or a tooltip.
function elements(html) {
  const all = []
  for (const [, tag, rest] of html.matchAll(/<([a-z][a-z0-9]*)((?:\s+[a-z-]+(?:="[^"]*")?)+)\s*>/g)) {
    const attrs = Object.fromEntries([...rest.matchAll(/([a-z-]+)="([^"]*)"/g)].map((m) => [m[1], m[2]]))
    const e = Object.assign(new Element(tag), { id: attrs.id, className: attrs.class || '' })
    for (const [k, v] of Object.entries(attrs)) if (k.startsWith('data-')) e.dataset[k.slice(5)] = v
    all.push(e)
  }
  return all
}

// Lets every promise that can go on do so.
export const settle = () => new Promise((done) => setImmediate(done))

// An answer with another status than 200.
class Reply { constructor(status, body) { Object.assign(this, { status, body }) } }
export const reply = (status, body) => new Reply(status, body)

// `answer(url, options)` is what the server says to a request, or a promise of it; nothing is a 404, and whoever throws
// cannot be reached. `stored` is the language chosen before, `kept` what else the browser keeps for the page.
export async function open(answer, { hash = '', languages = ['en-GB'], stored = null, kept = {} } = {}) {
  const html = read('index.html')
  const all = elements(html)
  const byId = new Map(all.filter((e) => e.id).map((e) => [e.id, e]))
  byId.get('rp-speed').value = '60'
  byId.get('rp-after').value = '6'
  const heard = {}
  active = null
  // What the page reports as an error fails the test, unless the test expects it.
  const page = { onError: (e) => { throw e }, later: () => {}, streams: [], store: new Map([...Object.entries(kept), ...(stored ? [['wave-viewer.lang', stored]] : [])]), now: performance.now() }
  let next = null
  const sandbox = {
    performance, console: { ...console, error: (e) => page.onError(e) }, URLSearchParams, AbortSignal,
    document: {
      get activeElement() { return active },
      documentElement: {}, getElementById: (id) => byId.get(id) || null,
      querySelectorAll: (q) => all.filter((e) => e.dataset[q.slice(6, -1)]),
      createElement: (tag) => new Element(tag), createTextNode: (t) => ({ nodeType: 3, textContent: t }),
    },
    location: { hash }, navigator: { languages },
    history: { replaceState: (_, __, address) => { sandbox.location.hash = address === '#' ? '' : address } },
    localStorage: { getItem: (k) => page.store.get(k) ?? null, setItem: (k, v) => page.store.set(k, v) },
    fetch: async (url, options) => {
      const said = await answer(url, options)
      const { status, body } = said instanceof Reply ? said : said === undefined ? reply(404) : reply(200, said)
      return { ok: status === 200, status, json: async () => JSON.parse(JSON.stringify(body)) }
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
    innerWidth: 1600, innerHeight: 1000, devicePixelRatio: 1,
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
  // Everything below an element that fits; `text` is what it says, `at` its `data-k`.
  page.all = (root, { cls, text, at }) => (function* find(e) {
    for (const c of e.children) {
      const fits = (cls === undefined || c.classList.contains(cls)) && (text === undefined || c.textContent === text) && (at === undefined || c.dataset.k === at)
      if (fits) yield c
      yield* find(c)
    }
  })(root)
  // The first of them; of elements in each other that say the same, the innermost.
  page.find = (root, what) => {
    let e = page.all(root, what).next().value
    for (let c = e; c && what.text !== undefined; c = c.children.find((x) => x.textContent === what.text)) e = c
    return e
  }
  // What a person does with an element: a click, a key, or something typed or chosen.
  page.click = async (e) => { if (!('disabled' in e.attrs)) (e.onclick || e.heard.click)({ target: e }); await settle(); await settle() }
  page.type = async (e, value) => { e.value = value; (e.heard.input || e.heard.change)({ target: e }); await settle() }
  // Opens or closes a `details`, as a click on its summary or a key does.
  page.fold = (e, open) => { if (open) e.setAttribute('open', ''); else delete e.attrs.open; e.open = open; e.heard.toggle({ target: e }) }
  page.press = (key, target = { tagName: 'BODY' }) => { let kept = false; heard.keydown({ key, target, preventDefault: () => { kept = true } }); return kept }
  // Draws this many pictures, `ms` apart.
  page.frames = (n, ms = 50) => { for (let i = 0; i < n; i++) next(page.now += ms) }
  await settle()
  await settle()
  return page
}
