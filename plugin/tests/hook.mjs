// The cases of tools.mjs about the plugin's hook: the commands of hooks/hooks.json, run as Claude Code runs them, with
// stand-ins for wave-factory. The hook runs in every session of everybody who has the plugin, so it must never do harm.
import fs from 'node:fs'
import path from 'node:path'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { check, equal } from './harness.mjs'
import { real, top } from './tools-computer.mjs'

const PLUGIN = fileURLToPath(new URL('../', import.meta.url))
const { hooks } = JSON.parse(fs.readFileSync(path.join(PLUGIN, 'hooks/hooks.json'), 'utf8'))
const NOTHING = [0, '', '']
// Above what a pipe holds: whoever writes it sees when nobody reads.
const CALL = JSON.stringify({ hook_event_name: 'PostToolUse', tool_name: 'Read', tool_response: 'x'.repeat(1 << 20) })
// With what a shell could spoil: a backslash, a percent sign, a dollar sign, and an umlaut.
const ANSWER = JSON.stringify({ hookSpecificOutput: { hookEventName: 'PostToolUse', additionalContext: 'WAVE FACTORY MESSAGE: 100 %s\n> "$HOME" \\n für alle' } })

// A folder for the program, and one that a session works in. Only sh and cat are in the PATH beside the program.
const place = name => {
  const folder = path.join(top, `hook ${name}`)
  for (const f of ['bin', 'usr', 'home', 'project']) fs.mkdirSync(path.join(folder, f), { recursive: true })
  for (const tool of ['sh', 'cat']) fs.symlinkSync(real(tool), path.join(folder, 'usr', tool))
  const at = f => path.join(folder, f)
  const put = (body, where = 'bin') => {
    fs.mkdirSync(at(where), { recursive: true })
    fs.writeFileSync(path.join(at(where), 'wave-factory'), `#!${real('sh')}\n${body}\n`, { mode: 0o755 })
  }
  const run = (command, env = {}) => {
    const all = { PATH: `${at('bin')}:${at('usr')}`, HOME: at('home'), CLAUDE_PLUGIN_ROOT: PLUGIN, ...env }
    const { status, stdout, stderr, error } = spawnSync(real('sh'), ['-c', command], { cwd: at('project'), env: all, input: CALL, encoding: 'utf8', timeout: 60000 })
    // A pipe that nobody read to its end is an error here, as it is for Claude Code.
    return error ? [String(error)] : [status, stdout, stderr]
  }
  return { at, put, run }
}

export const hookCases = {
  'the hook'() {
    // SubagentStop is not there: an agent of a workflow can end although such a hook objects.
    const all = Object.entries(hooks).flatMap(([event, groups]) => groups.flatMap(g => g.hooks.map(h => [event, g.matcher, h.type, h.timeout])))
    equal('hook: when it runs, and for how long at most', all, [['PostToolUse', undefined, 'command', 5], ['PostToolUseFailure', undefined, 'command', 5], ['PreToolUse', 'StructuredOutput', 'command', 5]])
    const commands = [...new Set(Object.values(hooks).flat().flatMap(g => g.hooks.map(h => h.command)))]
    equal('hook: one command for all', commands.length, 1)
    const [command] = commands

    const c = place('programs')
    equal('hook: no wave-factory: nothing is said', c.run(command), NOTHING)
    // As clap answers a command that it does not know. Passed on, it would block every report of an agent.
    c.put("echo 'Usage: wave-factory <COMMAND>'; echo \"error: unrecognized subcommand 'talk'\" >&2; exit 2")
    equal('hook: one of an earlier version blocks nothing', c.run(command), NOTHING)
    c.put(`echo '${ANSWER}'; exit 1`)
    equal('hook: what a program printed that failed is not passed on', c.run(command), NOTHING)
    for (const signal of ['SEGV', 'KILL']) {
      c.put(`echo '{"hookSpecificOutput":'; kill -${signal} $$`)
      equal(`hook: nor what one printed that ${signal} has ended`, c.run(command), NOTHING)
    }
    c.put('echo a note >&2; cat >/dev/null')
    equal('hook: a program that prints nothing: nothing is said, its notes neither', c.run(command), NOTHING)

    c.put(`echo "$*" >'${c.at('args')}'; cat >'${c.at('call')}'; cat <<'END'\n${ANSWER}\nEND`)
    equal('hook: an answer comes as it was printed', c.run(command), [0, ANSWER + '\n', ''])
    equal('hook: the program is asked for the messages', fs.readFileSync(c.at('args'), 'utf8'), 'talk deliver\n')
    check('hook: and gets the whole call', fs.readFileSync(c.at('call'), 'utf8') === CALL)

    equal('hook: a plugin that was removed while the session runs blocks nothing', c.run(command, { CLAUDE_PLUGIN_ROOT: c.at('gone') }), NOTHING)
  },

  'the hook and the PATH'() {
    const [{ hooks: [{ command }] }] = hooks.PostToolUse
    const c = place('path')
    const bare = { PATH: c.at('usr') }
    c.put('echo from cargo', 'home/.cargo/bin')
    equal('hook: the program is found in cargo\'s folder', c.run(command, bare), [0, 'from cargo\n', ''])
    c.put('echo from another folder', 'cargo home/bin')
    equal('hook: also in another one', c.run(command, { ...bare, CARGO_HOME: c.at('cargo home') }), [0, 'from another folder\n', ''])
    c.put('echo from the root', 'install root/bin')
    equal('hook: the folder for installed programs counts before cargo\'s own', c.run(command, { ...bare, CARGO_INSTALL_ROOT: c.at('install root'), CARGO_HOME: c.at('cargo home') }), [0, 'from the root\n', ''])
    c.put('echo from the PATH')
    equal('hook: the one in the PATH comes first', c.run(command), [0, 'from the PATH\n', ''])
    // An empty part of the PATH is the folder one stands in: a project could bring a program of its own.
    const other = place('project')
    other.put('echo from the project', 'project')
    fs.mkdirSync(other.at('home/.cargo/bin'), { recursive: true })
    fs.symlinkSync(real('cat'), other.at('home/.cargo/bin/cat'))
    const emptyPath = 'PATH=; . "$CLAUDE_PLUGIN_ROOT/scripts/deliver.sh"'
    equal('hook: never one that lies in the project', other.run(emptyPath), NOTHING)
    // Nor by a folder without a full path, which is another one in each project.
    other.put('echo from the project', 'project/rel/bin')
    for (const name of ['CARGO_HOME', 'CARGO_INSTALL_ROOT']) {
      equal(`hook: nor when ${name} is no full path`, other.run(command, { PATH: other.at('usr'), [name]: 'rel' }), NOTHING)
      equal(`hook: nor when the PATH is empty as well as ${name} no full path`, other.run(emptyPath, { [name]: 'rel' }), NOTHING)
    }
  },
}
