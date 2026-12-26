#!/bin/sh
# Claude Code runs this after every tool call of every session that has the plugin, and before an agent of a workflow hands
# in its report (hooks/hooks.json). Whether there is a message for that agent, `wave-factory talk deliver` finds out.
#
# Exit code 2 of a hook blocks the tool call and shows the hook's errors to the agent. A wave-factory of an earlier version
# does not know `talk` and ends with just that, and no agent could hand in its report any more. So this always ends with 0,
# says no error, and passes on what was printed only when the program ended with 0.
exec 2>/dev/null

# A session that no shell has started may lack cargo's folder in its PATH. Last, so that it changes nothing for the others. A
# folder without a full path, or an empty PATH, would mean the folder that the session works in, and a program of that
# project would run.
bin=${CARGO_INSTALL_ROOT:-${CARGO_HOME:-$HOME/.cargo}}/bin
case $bin in
  /*) PATH=${PATH:+$PATH:}$bin ;;
  *) PATH=${PATH:-/bin} ;;
esac

if said=$(wave-factory talk deliver) && [ -n "$said" ]; then
  printf '%s\n' "$said"
fi
# Whoever writes the call to us shall not meet a closed pipe when no program has read it.
cat >/dev/null
exit 0
