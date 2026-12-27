// The page with a whole wave behind it, and a server whose answers a test can change.
import { open, reply, settle } from './browser.mjs'
import { change, files, noNotes, noTalk, reports, runOf, settings, testOf } from './answers.mjs'
import { computer, project, wave } from './common.mjs'

// `live` opens the live board, on a computer whose limit ended `killed` builds; everything else a replay of the same wave
// at its end. `say` maps a path to its answer; `asked` holds every request.
export async function serve({ live = false, say = {}, over = {}, hash = '#replay=wf_1', lang = 'en', demo = false, open_ = '', killed = 0, kept = {} } = {}) {
  const { run, agents } = wave({ size: 'small', lanes: 1, live })
  Object.assign(run, over.run)
  Object.assign(agents[0], over.agent)
  const asked = []
  const kindOf = { build: 'build', check: 'find', fix: 'fix' }
  const answers = {
    '/api/info': () => ({ ...project(), lang, demo }),
    '/api/runs': () => [run],
    '/api/replay': () => ({ run, agents, events: [], from: 1000, to: 5000, skipped: 0, notes: [] }),
    '/api/agent': () => [],
    '/api/report': (q) => reports[kindOf[agents.find((a) => a.id === q.get('id')).role]],
    '/api/changes': (q) => (q.get('file') || q.get('id') ? { changes: [change()], cut: false } : files),
    '/api/tests': () => ({ runs: [runOf()], tests: [testOf(1)] }),
    '/api/messages': () => noTalk(),
    '/api/document': (q) => ({ file: 'factory/DECISIONS.md', text: '# Decisions\n', changed: 1767600540000, missing: false, key: q.get('key') }),
    '/api/settings': () => settings(),
    '/api/notes': () => noNotes(),
    ...say,
  }
  const answer = (url, options) => {
    const [path, query] = url.split('?')
    asked.push({ url, path, query: new URLSearchParams(query), body: options && options.body && JSON.parse(options.body) })
    return answers[path] ? answers[path](new URLSearchParams(query), options) : reply(404)
  }
  const p = await open(answer, { hash: live ? open_ : hash + open_, kept })
  if (live) {
    p.streams[0].onopen()
    p.streams[0].say('snapshot', { run, agents, events: [], locks: [], skipped: 0, notes: [], machine: computer({ killed }) })
  } else if (hash) p.get('setPlaying(false);seek(A.replay.data.to)')
  await settle()
  await settle()
  return Object.assign(p, {
    run, agents, answers, asked,
    text: (id = 'large-body') => p.$(id).textContent,
    isOpen: () => !p.$('large').classList.contains('hidden'),
    // Opens a view as the page's own links do.
    show: async (o) => { p.get('openLarge')(o); await settle(); await settle() },
    count: (path) => asked.filter((a) => a.path === path).length,
  })
}
