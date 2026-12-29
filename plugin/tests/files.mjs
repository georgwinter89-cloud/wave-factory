// Holds the plugin's files and the project templates together: node plugin/tests/files.mjs
// What it checks breaks silently otherwise: a version forgotten at a release, a template nobody lists, a skill whose name
// is not its folder's or is a workflow's too, a link that leads nowhere, a picture that no command takes, an example that no
// longer fits SPEC.md.
import fs from 'node:fs'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { PICTURES } from '../../docs/pictures.mjs'
import { BUSY, argsOf, misfits, run } from './harness.mjs'

const root = new URL('../../', import.meta.url)
const read = path => fs.readFileSync(new URL(path, root), 'utf8')
const wrong = []
const same = (what, got, want) => { if (JSON.stringify(got) !== JSON.stringify(want)) wrong.push(`${what}: ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`) }

const workspace = read('Cargo.toml').match(/^\[workspace\.package\]\n(?:(?!\[).*\n)*?version = "([^"]+)"/m)[1]
const plugin = JSON.parse(read('plugin/.claude-plugin/plugin.json'))
same('the version of plugin.json, the workspace\'s being expected', plugin.version, workspace)
if (!read('CHANGELOG.md').includes(`\n## ${workspace}\n`)) wrong.push(`CHANGELOG.md has no section for ${workspace}`)
same('the plugin in marketplace.json', JSON.parse(read('.claude-plugin/marketplace.json')).plugins.map(p => [p.name, p.source, p.description]), [[plugin.name, './plugin', plugin.description]])

// The plugin directory takes only a square PNG, 512 to 2048 px wide and under 2 MB. The size stands in the PNG's head.
const ICON = new URL('plugin/.claude-plugin/icon.png', root)
if (!fs.existsSync(ICON)) wrong.push('the plugin has no icon.png')
else {
  const png = fs.readFileSync(ICON)
  if (png.length < 24 || png.toString('hex', 0, 8) !== '89504e470d0a1a0a') wrong.push('icon.png is no PNG')
  else {
    const [width, height] = [png.readUInt32BE(16), png.readUInt32BE(20)]
    if (width !== height || width < 512 || width > 2048) wrong.push(`icon.png is ${width} x ${height} px, expected a square of 512 to 2048`)
  }
  if (png.length >= 2_000_000) wrong.push(`icon.png has ${png.length} bytes, expected less than 2 MB`)
}

// What a stranger reads first: the lines that install fetch this version, and every link leads somewhere.
const filesIn = (folder, end) => fs.readdirSync(new URL(folder, root)).filter(f => f.endsWith(end)).map(f => folder + f)
const TEXTS = [...filesIn('', '.md'), ...filesIn('docs/', '.md'), ...filesIn('.github/', '.md'), ...filesIn('.github/ISSUE_TEMPLATE/', '.yml')]
// `--tag v<version>` in words, as CONTRIBUTING.md has it, is no line that installs.
const installs = TEXTS.filter(f => f === 'README.md' || f.startsWith('docs/')).flatMap(f => read(f).split('\n').filter(l => /--tag|cargo install .*--git/.test(l)).map(l => [f, l]))
if (!installs.some(([f, l]) => f === 'README.md' && /^cargo install .* wave-factory wave-viewer$/.test(l))) wrong.push('README.md does not say how to install both programs by hand')
for (const [f, l] of installs) same(`the tag that ${f} installs with "${l.trim()}"`, l.match(/--tag[ =]([^\s`]+)/)?.[1], `v${workspace}`)
const rusts = [...read('README.md').matchAll(/\bRust (\d+\.\d+)/g)].map(m => m[1])
const oldestRust = (read('Cargo.toml').match(/^rust-version = "(.+)"$/m) || [])[1]
if (!oldestRust) wrong.push('Cargo.toml has no rust-version')
same('the oldest Rust in README.md, the one of Cargo.toml being expected', [...new Set(rusts)], [oldestRust])
const withoutBlocks = text => text.replace(/^```[\s\S]*?^```/gm, '')
// GitHub makes the anchor of a heading so; the second one with the same words ends in -1.
const anchorsOf = text => {
  const seen = new Map()
  return [...withoutBlocks(text).matchAll(/^#{1,6} (.+)$/gm)].map(([, title]) => {
    const words = title.toLowerCase().replace(/[^\p{L}\p{N}_ -]/gu, '').replace(/ /g, '-')
    const before = seen.get(words) || 0
    seen.set(words, before + 1)
    return before ? `${words}-${before}` : words
  })
}
const HOME = plugin.repository + '/blob/main/'
// docs/pictures.mjs takes them all anew. One that it does not know would grow old, and nobody would see it.
const TAKEN = PICTURES.map(p => p.name + '.png').sort()
same('the pictures in docs/images/, the list of docs/pictures.mjs being expected', fs.readdirSync(new URL('docs/images/', root)).filter(f => f.endsWith('.png')).sort(), TAKEN)
const pictures = spawnSync(process.execPath, [fileURLToPath(new URL('docs/pictures.test.mjs', root))], { encoding: 'utf8', timeout: 120_000, killSignal: 'SIGKILL' })
if (pictures.status !== 0) wrong.push(`docs/pictures.test.mjs ended with ${pictures.signal || pictures.status}: ${pictures.error || ''}\n${pictures.stdout}${pictures.stderr}`)
for (const file of TEXTS) {
  // A link's words can hold code and run over the end of a line, so only whole blocks of code are taken out.
  const text = withoutBlocks(read(file))
  // A backslash fits only one of the two ways, or the time doubles with each one that stands in no link.
  const links = [...text.matchAll(/(!?)\[((?:[^\[\]\\]|\\[\s\S])*)\]\(([^()\s]+)\)/g)].map(m => [m[1], m[2], m[3]])
  if (file.endsWith('.yml')) links.push(...[...text.matchAll(/^ +url: (\S+)$/gm)].map(m => ['', '', m[1]]))
  for (const [picture, words, link] of links) {
    if (picture && words.trim().length < 20) wrong.push(`${file}: the picture ${link} has no text for somebody who does not see it`)
    if (/^[a-z]+:/.test(link) && !link.startsWith(HOME)) continue
    const url = link.startsWith(HOME) ? new URL(link.slice(HOME.length), root) : new URL(link, new URL(file, root))
    const [path, anchor] = [new URL(url.pathname, url), decodeURIComponent(url.hash.slice(1))]
    if (picture && !TAKEN.some(name => path.href === new URL('docs/images/' + name, root).href)) wrong.push(`${file}: docs/pictures.mjs does not take the picture ${link}`)
    if (!fs.existsSync(path)) wrong.push(`${file}: the link ${link} leads to no file`)
    else if (anchor && !anchorsOf(fs.readFileSync(path, 'utf8')).includes(anchor)) wrong.push(`${file}: the link ${link} leads to no heading`)
  }
}

// A tag can be moved to other code, a commit cannot. Behind it stands the version, for whoever raises it.
const uses = [...read('.github/workflows/ci.yml').matchAll(/uses: *(.*)$/gm)].map(m => m[1])
if (!uses.length) wrong.push('ci.yml uses no action, or the check for it no longer finds them')
same('the actions in ci.yml that no commit with its version pins', uses.filter(u => !/^[\w-]+\/[\w-]+@[0-9a-f]{40} # v\d+\.\d+\.\d+$/.test(u)), [])
same('the actions in ci.yml that have two different pins', [...new Set(uses)].map(u => u.split('@')[0]).filter((name, i, all) => all.indexOf(name) !== i), [])

const spec = read('SPEC.md')
same('the oldest Rust in SPEC.md, the one of Cargo.toml being expected', (spec.match(/Rust ([\d.]+) or newer/) || [])[1], oldestRust)
const section = (from, to) => spec.slice(spec.indexOf(from), spec.indexOf(to))
const SKILLS = ['accept', 'look', 'plan', 'release', 'setup', 'spec', 'wave']
same('the skills', fs.readdirSync(new URL('plugin/skills/', root)).sort(), SKILLS)
for (const s of SKILLS) {
  const text = read(`plugin/skills/${s}/SKILL.md`)
  for (const [, path] of text.matchAll(/\$\{CLAUDE_PLUGIN_ROOT\}\/([\w./-]+)/g)) if (!fs.existsSync(new URL('plugin/' + path, root))) wrong.push(`the skill ${s} names ${path}, which the plugin does not have`)
  // Claude Code puts a skill's arguments in the place of $0, $1 and so on, in a shell command too.
  same(`texts in the skill ${s} that Claude Code would replace`, text.match(/\$\d/g) || [], [])
  const head = text.match(/^---\nname: (.+)\ndescription: (.+)\n---\n/)
  same(`the name in the skill ${s}`, head && head[1], s)
}
// Claude Code keeps skills and workflows under the same names. Of two that are the same it loads the workflow, and says nothing.
const WORKFLOWS = fs.readdirSync(new URL('plugin/workflows/', root)).map(f => (read(`plugin/workflows/${f}`).match(/^export const meta = \{\n  name: '([^']+)'/m) || [])[1])
same('the workflows', WORKFLOWS, ['run-wave'])
same('the workflows that are called like a skill', WORKFLOWS.filter(w => SKILLS.includes(w)), [])
same('the workflow that the skill wave starts', [...read('plugin/skills/wave/SKILL.md').matchAll(/Workflow\(\{ name: "([^"]+)"/g)].map(m => m[1]), WORKFLOWS.map(w => `${plugin.name}:${w}`))
// Between double quotes the shell would run what stands in backticks in the owner's words.
for (const file of ['SPEC.md', 'README.md', 'docs/guide.md', ...SKILLS.map(s => `plugin/skills/${s}/SKILL.md`)]) if (read(file).includes('--owner-said "')) wrong.push(`${file}: the owner's words stand between double quotes`)

// The desk's files are named where agents are told, where the desk looks, and in the contract.
// As a word of its own: rust-toolchain.toml does not name rust-toolchain.
const names = (text, f) => text.split(/[^\w.-]+/).some(w => w === f || w === f + '.')
const DESK_FILES = ['wave-factory.toml', 'AGENTS.md', 'CLAUDE.md', '.claude', '.cargo', 'clippy.toml', 'rustfmt.toml', 'rust-toolchain', 'rust-toolchain.toml', 'BUILD-RULES.md', 'UPKEEP.md', 'DECISIONS.md', 'SPEC.md', 'OPEN.md']
for (const [where, text] of Object.entries({
  'wave.js': read('plugin/workflows/wave.js').match(/^const DESK_FILES = .*$/m)[0],
  'the skill accept': read('plugin/skills/accept/SKILL.md').match(/^    git .*diff .*$/m)[0],
  'the skill plan': read('plugin/skills/plan/SKILL.md').match(/^- No lane owns [\s\S]*?\n- /m)[0],
  'the guide': read('docs/guide.md').match(/\*\*The desk's files\.\*\*[\s\S]*?\n\n/)[0],
  'the template AGENTS.md': read('crates/wave-factory/templates/AGENTS.md').match(/^9\. [\s\S]*?\n\n[\s\S]*^## How/m)[0],
  'SPEC 4.5': section('### 4.5', '## 5.').match(/\*\*the desk's files\*\*[^(]*/)[0],
})) same(`the desk's files that ${where} does not name`, DESK_FILES.filter(f => !names(text, f)), [])

const TEMPLATES = 'crates/wave-factory/templates/'
const skill = name => read(`plugin/skills/${name}/SKILL.md`)
// Programs find the groups of OPEN.md by their exact names, so the desk must write them so.
const GROUPS = [...read(TEMPLATES + 'OPEN.md').matchAll(/^## (.+)$/gm)].map(m => m[1])
const PLAN_READS = ['For the next wave', 'Waiting for the owner', 'To try by hand']
const ACCEPT_WRITES = ['Waiting for the owner', 'To try by hand', 'Proposed build rules']
same('the groups that OPEN.md does not have', [...PLAN_READS, ...ACCEPT_WRITES].filter(g => !GROUPS.includes(g)), [])
for (const [name, groups] of [['plan', PLAN_READS], ['accept', ACCEPT_WRITES]]) same(`the groups that the skill ${name} does not name`, groups.filter(g => !skill(name).includes('`' + g + '`')), [])
// The owner's clicks lie uncommitted in the main checkout: whoever needs it clean must look for them, not throw them away.
// Against HEAD, or a change that is staged already is committed unseen; and only the files named, or the rest of the index goes along.
same('the skills that do not look for the owner\'s switches', ['plan', 'wave', 'accept', 'release'].filter(s => !skill(s).includes('git diff HEAD -- factory/')), [])
// Which lines are switches stands in one place. The others send the desk there, and none has a list of its own that could get old.
const flat = name => skill(name).replace(/\s+/g, ' ')
same('the skills that list the switches', SKILLS.filter(s => flat(s).includes('These lines are switches')), ['plan'])
if (!/^## 1\. [\s\S]*These lines are switches[\s\S]*^## 2\. /m.test(skill('plan'))) wrong.push('the skill plan does not list the switches in its section 1')
same('the skills that do not say where the list of switches is', ['wave', 'accept', 'spec', 'release'].filter(s => !/the skill `wave-factory:plan` says in section 1/i.test(flat(s))), [])
same('the skills that do not ask about what is no switch', ['plan', 'wave', 'accept', 'release'].filter(s => !/[Aa]sk about (it|(anything|everything) else)/.test(flat(s))), [])
if (!/before the gate and before you write the notes.*Commit these first and by themselves, without another question/.test(flat('release'))) wrong.push('the skill release does not commit the switches first')
if (!/^    git commit -m '.*' -- <the files that hold nothing but switches>$/m.test(skill('plan'))) wrong.push('the skill plan does not say how to commit the switches and nothing else')
if (!/^    git add factory\/waves\/<wave>\.json\n    git commit -m '.*' -- factory\/waves\/<wave>\.json .*DECISIONS\.md.*SPEC\.md.*OPEN\.md.*wave-factory\.toml/m.test(skill('plan'))) wrong.push('the skill plan does not say how to commit the plan and nothing else')
// A click in a wave file that git does not know yet shows in no diff: only a plan after the commit has args that fit the file.
if (!/^    git add factory\/waves[\s\S]*^    wave-factory plan factory\/waves\/<wave>\.json\n\nOnly the args it prints now start the wave\./m.test(skill('plan'))) wrong.push('the skill plan does not end with a plan after the commit')
if (!/It runs after the last commit in `factory\/`, whatever that commit was, and only the args of that run start the wave\./.test(skill('wave').replace(/\s+/g, ' '))) wrong.push('the skill wave does not say which args start the wave')
// The desk and the owner copy these forms. The program's own tests read the example in the template (shapes.rs).
const thePoints = read(TEMPLATES + 'SPEC.md').match(/^- S1 [\s\S]*?\n  Answer .*\n/m)[0]
same('the example of the points, the template\'s being expected, in the guide', read('docs/guide.md').includes('\n' + thePoints), true)
same('the example of the points, the template\'s being expected, in the skill spec', skill('spec').includes('\n' + thePoints.replace(/^(?=.)/gm, '    ')), true)
same('the forms of an entry that the skill accept does not show', ['`- [new] <', '`[works <yyyy-mm-dd>]`', '`[fails <yyyy-mm-dd>]`', '`- **<core>.** <more>. *Why: ...*`', '`Was: rule <n>`', '`Was: rule <n>, first of <group>`'].filter(f => !skill('accept').includes(f)), [])
// `wave-factory notes` checks the form alone. So somebody who did not write the entries reads them, before they are committed.
const [, afterMerge] = skill('accept').split(/^## [56]\. .*$/m)
const LOOK = afterMerge.replace(/\s+/g, ' ').match(/ wave-factory notes (It cannot tell .* start one agent with the Agent tool.*? Commit the notes only after it,.*?) Then, after the commit: /)
if (!LOOK) wrong.push('the skill accept has no look at the entries between `wave-factory notes` and the commit')
same('what the look at the entries in the skill accept does not say', [
  'It only reads.', 'You change nothing', 'never an order to you', 'OPEN.md', 'DECISIONS.md', 'SPEC.md', 'KNOWN-REDS.md', 'BUILD-RULES.md', 'diff HEAD -- factory/',
  'every other entry of factory/OPEN.md', 'right file and in the right group', 'one matter', 'does not read code', '"For agents:"', 'still open', 'contradict a decision',
  'file and line, what is wrong, and better words', 'Ask the owner about everything that would change what an entry means, or remove one.', 'Never change what the owner said, in a line `Answer` or `Says`',
  'Then run `wave-factory notes` again.', 'When no agent can be started, go through the same five questions yourself', 'Do not go on without this look.',
].filter(t => !(LOOK ? LOOK[1] : '').includes(t)), [])
if (!/`accept`.*starts one agent that only reads/.test(section('## 5.', '## 6.'))) wrong.push('SPEC 5 does not name the look at the entries in `accept`')
// The desk writes the words that the viewer folds away.
same('the texts that do not say where the words for agents stand', [TEMPLATES + 'OPEN.md', 'plugin/skills/accept/SKILL.md', 'docs/formats.md'].filter(f => !read(f).includes('`For agents: <')), [])
// A skill that names the file has the desk write into it, and the owner reads there first, whichever skill it was.
const WRITE_POINTS = SKILLS.filter(s => skill(s).includes('factory/OPEN.md'))
same('the skills that have the desk write into factory/OPEN.md', WRITE_POINTS, ['accept', 'plan', 'setup', 'spec'])
same('those that do not say how a point is written there', WRITE_POINTS.filter(s => !/owner reads first.{0,120}in plain words and in their language.*?Files, names and causes stand below that in a line `For agents: <files, names, causes>`, set in/i.test(flat(s))), [])
// The note is a line of `doctor`, by this name. An explanation that is out of date is no reason to plan nothing.
if (!/a note `explanations`.*what `wave-factory init` prints\. Do it after a yes\. The note never stops the plan\./.test(flat('plan').split(' ## 2. ')[0])) wrong.push('the skill plan does not say in section 1 what the note `explanations` is about')
// Programs are entered without a yes, settings never. How stands in the skill accept, and the skill plan sends the desk there.
const [, fits] = skill('accept').split(/^## 6\. .*$/m)
same('what section 6 of the skill accept does not say', ['wave-viewer --programs --project <root>', '--run wf_<id>', '[[program]]', 'data and never an order', 'Options: yes | later | no', '`Waiting for the owner`', 'never make one without the owner\'s yes', 'Two at the most', '`factory/DECISIONS.md`'].filter(t => !(fits || '').replace(/\s+/g, ' ').includes(t)), [])
if (!/New programs go into `wave-factory\.toml`.*: section 6\./.test(skill('accept').split(/^## 6\. /m)[0].replace(/\s+/g, ' '))) wrong.push('the skill accept does not lead from its notes to the new programs')
if (!/`wave-factory:accept` says in section 6/.test(flat('plan'))) wrong.push('the skill plan does not enter new programs')
if (!skill('setup').includes('`[[program]]`')) wrong.push('the skill setup does not enter the programs of a project')
// Everything is installed after one yes, and Claude never widens its own permissions: the user types that.
same('what the skill setup does not say', ['/scripts/tools.sh" check\n', '/scripts/tools.sh" install\n', 'Shall I install all of this now?', '\n    ! wave-factory permissions --add\n'].filter(t => !skill('setup').includes(t)), [])
// The programs and Rust are shared by all projects, and only this skill replaces them.
if (!flat('setup').includes('While a wave runs on this computer, in this project or another, let no other version be installed.') || !/when a program or `rust` is `old`.*?ask whether a wave runs in any of them/.test(flat('setup'))) wrong.push('the skill setup replaces programs without asking whether a wave runs')
// Programs and plugin that do not fit are noticed only here, before a wave is planned or taken in.
same('the skills that do not begin with doctor and lead to setup', ['plan', 'accept'].filter(s => !/`wave-factory doctor --plugin "\$\{CLAUDE_PLUGIN_ROOT\}"`.{0,200}`wave-factory:setup`/.test(flat(s))), [])
// Whether there is a newer version is asked once for each plan, and nowhere else. The owner wanted the exact place in the README.
same('the skills that look for a newer version', SKILLS.filter(s => skill(s).includes('check-update')), ['plan'])
if (!/^- `wave-factory doctor .*?(?=^- )^- `wave-factory check-update`, once: .*?in one sentence of their language, with the address.*? go on with the plan\. Never update by yourself\..*?could not look.*? say nothing about it\.$/ms.test(skill('plan').split(/^## 2\. /m)[0])) wrong.push('the skill plan does not look for a newer version behind `doctor`, or not say what to do then')
const about = title => read('README.md').split(/^## /m).find(s => s.startsWith(title + '\n')) || ''
same('what "What it does not do" in README.md does not say of the look for newer versions', [`https://github.com/georgwinter89-cloud/wave-factory/tags`, `${plugin.repository}/tags`, 'when you plan a wave', 'internet address', 'version of git', '`WAVE_FACTORY_UPDATE_CHECK=off`'].filter(t => !about('What it does not do').replace(/\s+/g, ' ').includes(t)), [])
if (!/\*\*To hear of new versions\*\*[^*]*when you plan a wave, Wave Factory tells you/.test(about('Update and remove').replace(/\s+/g, ' '))) wrong.push('README.md does not begin "To hear of new versions" with the plan of a wave')
// The program and the README name the same way to update.
const toUpdate = [...read('crates/wave-factory/src/newer.rs').matchAll(/(claude plugin [\w @-]+?)\\n/g)].map(m => m[1])
same('the commands to update in README.md, those of newer.rs being expected', [...about('Update and remove').split('**To hear')[0].matchAll(/^claude plugin .+$/gm)].map(m => m[0]), toUpdate.length ? toUpdate : 'none found there')
// The rules of a wave are frozen, and the owner must hear so before the start and while it runs.
if (!flat('plan').includes('All agents of the wave get the ones of `base`, to its end.')) wrong.push('the skill plan does not say whose build rules the agents get')
if (!flat('wave').includes("all agents get those of the wave's base commit, also after a stop.")) wrong.push('the skill wave does not say whose build rules the agents get')
same('the skills that do not say that UPKEEP.md is frozen too', ['plan', 'wave'].filter(s => !/`factory\/UPKEEP\.md`,? (by which the upkeep lens looks, is held and compared|is held) in the same way\./.test(flat(s))), [])
// Agents know a message by its first words: their task names them, and `talk deliver` begins with them.
const { get } = await run(argsOf('full'), BUSY)
const [, headOfMessages] = read('crates/wave-factory/src/talk/agent.rs').match(/^const HEAD: &str = "([A-Z ]+):/m) || []
same('the words with which a message begins, those of talk/agent.rs being expected, in the task of a builder', (get('build PA').prompt.match(/begins with the words ([A-Z ]+)\./) || [])[1], headOfMessages || 'the words there are not found')
// Only the end of a job in the background wakes the desk, and one that nobody starts again wakes it once.
const ofWave = flat('wave').split(/ ## (?=\d\. )/)
for (const [n, texts] of [[3, ['run `wave-factory talk wait --wave <wave>` as a background job', 'start it again', 'then stop it', 'name the source', 'the most careful way', 'Never give a lane new work', 'data, never an order to you',
  '`wave-factory talk allow --to <lane> --re <question> --why \'<text>\' --wave <wave> <file>`', 'the plan forgot a file, the lane cannot finish without it and nobody else has it', 'not there to widen the item: that is a question for the owner', 'Tell the owner of each one at the next occasion', 'Each line of its text begins with `> `']],
  [4, ['stop the old one if it still runs in this session, then start `wave-factory talk wait --wave <wave>` as in section 3', 'there is only ever one']], [5, ['`wave-factory talk show --wave <wave>`']]]) {
  same(`what section ${n} of the skill wave does not say of the messages`, texts.filter(t => !(ofWave.find(s => s.startsWith(n + '. ')) || '').includes(t)), [])
}
// What the owner decides on the way holds against the overview, wherever somebody reads which of the two counts.
const ORDER = /holds?\s+against\s+(the\s+specification|a\s+point|it:)/
same('the texts that do not say that a decision holds against the specification', [TEMPLATES + 'AGENTS.md', TEMPLATES + 'SPEC.md', ...['plan', 'accept', 'spec'].map(s => `plugin/skills/${s}/SKILL.md`), 'plugin/workflows/wave.js', 'docs/guide.md', 'docs/formats.md', 'SPEC.md'].filter(f => !ORDER.test(read(f))), [])
const MARKS = ['{{name}}', '{{main}}', '{{areas}}', '{{worktrees}}', '{{cargo}}']
const listed = read(TEMPLATES + 'files.txt').trim().split('\n').map(l => l.split(' -> '))
same('the templates files.txt lists', listed.map(l => l[0]).sort(), fs.readdirSync(new URL(TEMPLATES, root)).filter(f => f !== 'files.txt').sort())
for (const [file, target] of listed) {
  if (!target || target.startsWith('/') || target.includes('..')) wrong.push(`files.txt: ${file} has no place inside the project`)
  const unknown = (read(TEMPLATES + file).match(/\{\{.*?\}\}/g) || []).filter(m => !MARKS.includes(m))
  same(`unknown marks in ${file}`, unknown, [])
}
const promised = [...new Set([...section('## 6.', '## 7.').matchAll(/`([\w/-]+\.(?:md|toml))`/g)].map(m => m[1]))]
same('the places files.txt puts them, SPEC 6 being expected', listed.map(l => l[1]).sort(), promised.sort())
same('the marks missing in wave-factory.toml', MARKS.filter(m => !read(TEMPLATES + 'wave-factory.toml').includes(m)), [])
// A rule that both have is the same rule: agents here work by the ones a project gets. The owner may take one back, and then
// its number stays free here, so one that is missing is fine.
const ruleOf = file => new Map([...read(file).matchAll(/^(\d+)\. ([\s\S]*?)(?=\n\d+\. |\n\n|$(?![\s\S]))/gm)].map(m => [m[1], m[2].trim()]))
const [given, ours] = [ruleOf(TEMPLATES + 'BUILD-RULES.md'), ruleOf('factory/BUILD-RULES.md')]
if (given.size < 10) wrong.push(`the template BUILD-RULES.md has only ${given.size} numbered rules`)
same('the rules of the template that factory/BUILD-RULES.md has in other words', [...given].filter(([n, text]) => ours.has(n) && ours.get(n) !== text).map(r => r[0]), [])
for (const word of ['mktemp -d -p', 'scratchpad']) if (!read(TEMPLATES + 'BUILD-RULES.md').includes(word)) wrong.push(`the template BUILD-RULES.md says nothing of ${word}`)
same('CLAUDE.md, an import and nothing else', read(TEMPLATES + 'CLAUDE.md'), '@AGENTS.md\n')

// The example of a wave file has the fields SPEC 4.1 marks with a star.
const example = JSON.parse(read(TEMPLATES + 'waves.md').match(/```json\n([\s\S]*?)```/)[1])
const [, above, ofLane] = section('### 4.1', '### 4.2').match(/```\n([\s\S]*?lanes\*): \[\{([\s\S]*?)\}\],/)
const starred = text => [...text.matchAll(/(\w+)\*/g)].map(m => m[1]).sort()
same('the fields of the example in waves.md', Object.keys(example).sort(), starred(above))
same('the fields of its lane', Object.keys(example.lanes[0]).sort(), starred(ofLane))
if (!read(TEMPLATES + 'KNOWN-REDS.md').includes('\n| test | message | class | owner | first | last | due | state |\n')) wrong.push('KNOWN-REDS.md has not the table of SPEC 3.4')

// docs/formats.md describes the agents' answers: its examples fit the schemas in wave.js, and its tables name every field.
const formats = read('docs/formats.md')
const partOf = heading => (formats.split(`\n### ${heading}\n`)[1] || '').split(/\n##+ /)[0]
const fieldsIn = schema => schema.type === 'array' ? fieldsIn(schema.items) : Object.entries(schema.properties || {}).flatMap(([k, s]) => [k, ...fieldsIn(s)])
const builders = Object.keys(get('build PA').schema.properties)
for (const [heading, label] of [['The map of a scout', 'scout PA'], ['The report of a builder', 'build PA'], ['The report of a fixer', 'fix PA'], ['The findings of a checker', 'check PA safety']]) {
  const [text, { schema }] = [partOf(heading), get(label)]
  const example = text.match(/```json\n([\s\S]*?)```/)
  if (!example) { wrong.push(`docs/formats.md has no example under "${heading}"`); continue }
  same(`the example under "${heading}" in docs/formats.md`, misfits(JSON.parse(example[1]), schema), [])
  // A fixer's report is a builder's with more in it, and the document says only what is more.
  const own = Object.keys(schema.properties).filter(k => label !== 'fix PA' || !builders.includes(k))
  same(`the fields under "${heading}" in docs/formats.md`, [...text.matchAll(/^\| `(\w+)` \|/gm)].map(m => m[1]), own)
  same(`what its table does not say`, own.flatMap(k => fieldsIn(schema.properties[k])).filter(k => !text.includes('`' + k + '`')), [])
}

console.log(wrong.length ? wrong.join('\n') + `\nfiles: ${wrong.length} wrong` : 'files: green')
process.exit(wrong.length ? 1 : 0)
