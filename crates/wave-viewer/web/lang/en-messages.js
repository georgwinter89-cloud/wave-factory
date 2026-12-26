// The words of the messages in English.
'use strict';
Object.assign(WV.words.en, {
  'part.talk': 'Messages', 'part.talk.sub': 'what lanes and desk write to each other',
  'talk.count': '{n} messages', 'talk.count.one': '1 message',
  'talk.waits': '{n} questions wait, the first for {time}: {who} asks {whom}', 'talk.waits.one': '1 question waits: {who} asks {whom}, for {time}',
  'talk.wait_count': '{n} questions wait', 'talk.wait_count.one': '1 question waits',
  'talk.unanswered': '{n} questions never got an answer', 'talk.unanswered.one': '1 question never got an answer',
  'talk.quiet': 'Nobody waits for an answer.', 'talk.nothing': 'Nobody has written anything yet.',
  'line.asks': '{who} asks {whom}: {what}', 'line.answers': '{who} answers {whom}: {what}', 'line.tells': '{who} to {whom}: {what}',
  'line.allows': '{who} allows {whom}: {what}',

  'talk.title': 'Messages of this wave', 'talk.tab.messages': 'Messages', 'talk.tab.files': 'Files',
  'talk.show': 'Show', 'talk.show.all': 'All', 'talk.show.open': 'Waiting for an answer', 'talk.show.ask': 'Questions',
  'talk.show.tell': 'Information', 'talk.show.allow': 'Leaves', 'talk.with': 'From or to', 'talk.everybody': 'all',
  'talk.course': 'Course, the newest first', 'talk.left': 'Never answered', 'talk.no_fit': 'No message fits this choice.',
  'talk.asks': 'asks', 'talk.answers': 'answers', 'talk.tells': 'to', 'talk.allows': 'gives leave to',
  'talk.told': 'information', 'talk.answer': 'answer', 'talk.answered': 'answered', 'talk.no_answer': 'not answered', 'talk.allowed': 'files allowed',
  'talk.leave': 'Leave:', 'talk.may': '{who} may change {files}.',
  'talk.after': 'after {time}', 'talk.since': 'waiting for {time}',
  'talk.lost': 'It answers question {id}, which is not in the record.',
  'talk.missing': 'This wave has no messages: nobody wrote one, or its Wave Factory did not know them yet.',
  'talk.unreadable': 'The record of the messages cannot be read.',
  'talk.skipped': '{n} lines of the record cannot be read and are left out.', 'talk.skipped.one': '1 line of the record cannot be read and is left out.',
  'talk.more': 'The record goes on; only its first 500 messages are shown.',

  'talk.leaves': '{n} leaves', 'talk.leaves.one': '1 leave', 'talk.owned': 'Belongs to the lane', 'talk.shared': 'Shared, small changes only',
  'talk.allowed_files': 'Allowed by the desk', 'talk.shared_with': 'with {who}', 'talk.changed': 'changed', 'talk.to_message': '{t} · to the message',
  'talk.unknown': 'No plan says which files belong here.', 'talk.owns_none': 'The plan gives this lane no files.',
  'talk.foreign': 'Changed without belonging to the lane or being allowed',
  'talk.foreign.none': 'Changed without belonging to the lane or being allowed: nothing',
  'talk.foreign.unknown': 'Whether a lane changed files that are not its own is not known.',
  'talk.files_cut': 'Not everything is listed: git had more to tell than is read here, or it could not be read.',
});
