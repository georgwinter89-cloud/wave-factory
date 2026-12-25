// Changed pictures: before and after, their size, and one alone in full size.
import assert from 'node:assert/strict'
import test from 'node:test'
import { change } from './answers.mjs'
import { serve } from './served.mjs'

const pic = (name, bytes = 2048) => ({ url: '/api/picture?' + name, bytes })
async function opened(picture, options = {}) {
  const p = await serve({ say: { '/api/changes': (q) => (q.get('file') || q.get('id') ? { cut: false, changes: [change({ path: 'docs/my logo.png', patch: null, picture })] } : { cut: false, files: [{ path: 'docs/my logo.png', added: 0, removed: 0, by: ['a0'], open: false, time: 1 }] }) }, ...options })
  await p.show({ view: 'changes', file: 'docs/my logo.png' })
  const body = p.$('large-body')
  return Object.assign(p, { body, figures: () => [...p.all(body, {})].filter((e) => e.tagName === 'FIGURE'), images: () => [...p.all(body, {})].filter((e) => e.tagName === 'IMG') })
}

test('before and after stand side by side, each with its size', async () => {
  const p = await opened({ before: pic('b'), after: pic('a', 3 * 1024 * 1024) })
  assert.deepEqual(p.figures().map((f) => f.textContent), ['Loading …Before · 2 KB', 'Loading …After · 3 MB'], 'a slow picture does not look like an empty one')
  assert.deepEqual(p.images().map((i) => [i.attrs.src, i.attrs.alt, i.attrs.loading]), [['/api/picture?b', 'my logo.png', 'lazy'], ['/api/picture?a', 'my logo.png', 'lazy']])
  // An address before the word would fetch the picture at once.
  const order = Object.keys(p.images()[0].attrs)
  assert.ok(order.indexOf('loading') < order.indexOf('src'))
  const [img] = p.images()
  img.heard.load({ target: Object.assign(img, { naturalWidth: 640, naturalHeight: 480 }) })
  assert.equal(p.figures()[0].textContent, 'Before · 640 × 480 pixels · 2 KB')
  assert.match(p.figures()[1].textContent, /^Loading/, 'the other one is still on its way')
  assert.ok(!p.body.textContent.includes(p.get("WV.t('changes.no_patch')")))
})

test('a new and a deleted picture stand alone and are named so', async () => {
  assert.deepEqual((await opened({ before: null, after: pic('a') })).figures().map((f) => f.textContent), ['Loading …New · 2 KB'])
  assert.deepEqual((await opened({ before: pic('b'), after: null })).figures().map((f) => f.textContent), ['Loading …Deleted · 2 KB'])
})

test('one that is too large, or that the browser cannot show, is named with its size', async () => {
  const p = await opened({ before: { url: null, bytes: 25 * 1024 * 1024, why: 'large' }, after: pic('a') })
  assert.match(p.figures()[0].textContent, /too large.*Before · 25 MB/)
  assert.equal(p.images().length, 1)
  p.images()[0].heard.error({})
  assert.match(p.figures()[1].textContent, /cannot show this picture\.After · 2 KB/)
  assert.equal(p.images().length, 0)
})

test('one that Git keeps elsewhere is not called too large', async () => {
  const [before, after] = (await opened({ before: { url: null, bytes: 25 * 1024 * 1024, why: 'lfs' }, after: pic('a') })).figures()
  assert.match(before.textContent, /^Git keeps this picture elsewhere.*Before · 25 MB$/)
  assert.equal(after.textContent, 'Loading …After · 2 KB')
})

test('a click shows the full size over the view; Escape and a click close only that', async () => {
  const p = await opened({ before: null, after: pic('a') })
  const over = p.$('picture'), look = p.find(p.body, { cls: 'look' })
  assert.ok(over.classList.contains('hidden'))
  look.focus()
  await p.click(look)
  assert.ok(!over.classList.contains('hidden') && p.$('large-sheet').inert)
  assert.equal(over.children[0].children[0].attrs.src, '/api/picture?a')
  assert.equal(p.get('document.activeElement'), over.children[0])
  p.press('Escape')
  assert.ok(over.classList.contains('hidden') && p.isOpen() && !p.$('large-sheet').inert)
  assert.equal(p.get('document.activeElement'), look)
  await p.click(look)
  over.onclick()
  assert.ok(over.classList.contains('hidden') && p.isOpen())
  p.press('Escape')
  assert.ok(!p.isOpen())
})

test('a file that is no picture keeps its words', async () => {
  const p = await opened(null)
  assert.equal(p.figures().length, 0)
  assert.ok(p.body.textContent.includes(p.get("WV.t('changes.no_patch')")))
})

test('in German, too', async () => {
  const p = await opened({ before: pic('b'), after: pic('a', 1536 * 1024) }, { lang: 'de' })
  assert.deepEqual(p.figures().map((f) => f.textContent), ['Wird geladen …Vorher · 2 KB', 'Wird geladen …Nachher · 1,5 MB'])
})
