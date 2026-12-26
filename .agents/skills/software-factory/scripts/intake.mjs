// Codex interprets the conversation. These checks keep the resulting brief
// consistent across planning, handoffs and restarts.
const text = value => typeof value === 'string' && value.trim().length > 0
const lines = value => Array.isArray(value) && value.every(text)

export function intake(input, previous) {
  const { request, goal, questions = [], decisions = [], constraints = [], requirements = {},
    base, version, delivery, tracker } = input
  if (!text(request) || !text(goal) || !lines(questions) || !lines(decisions) || !lines(constraints)) {
    throw Error('Record the original request, goal and text lists for questions, decisions and constraints')
  }
  if (previous && previous.request !== request) throw Error('Preserve the original request. Add steering to decisions.')
  if (!requirements || Array.isArray(requirements) || typeof requirements !== 'object' ||
      !Object.entries(requirements).every(([id, value]) => /^[a-z0-9_-]+$/i.test(id) && text(value))) {
    throw Error('Use named, testable requirements')
  }
  if (!questions.length) {
    if (!text(base) || !(version === 'none' || (text(version) && /^\d+\.\d+\.\d+$/.test(version)))) {
      throw Error('Resolve the base and release version, or use none when no version change applies')
    }
    if (!['local', 'stack', 'merge'].includes(delivery) || typeof tracker !== 'boolean') {
      throw Error('Resolve the stopping point and GitHub tracker decision')
    }
    if (!Object.keys(requirements).length) throw Error('Define at least one testable outcome')
  }
  return { request, goal, questions, decisions, constraints, requirements, base, version, delivery, tracker,
    updatedAt: new Date().toISOString() }
}

export function applyBrief(board, brief) {
  if (brief.questions.length) throw Error('Resolve the pending questions before starting the board')
  const missing = new Set(Object.keys(brief.requirements))
  for (const card of board.cards) {
    if (!lines(card.covers) || !card.covers.length ||
        card.covers.some(id => !Object.hasOwn(brief.requirements, id))) {
      throw Error('Map ' + card.id + ' to known requirements using covers')
    }
    for (const id of card.covers) missing.delete(id)
  }
  if (missing.size) throw Error('Uncovered requirements: ' + [...missing].join(', '))
  board.goal = brief.goal
  board.brief = brief
}

export function handoff(board, card, run = 'RUN') {
  const b = board.brief
  const stage = {
    implement: 'Implement only this card. Return a local commit, owned paths, tests and gaps.',
    review: 'Review the exact revision read-only. Give file locations and repros for findings or evidence of a pass.',
    test: 'Test the exact revision independently. Return commands, observed results and any reproducible failures.',
  }[card.stage]
  if (!stage) throw Error('This card has already passed local testing')
  const returned = card.history.findLast(h => h.action === 'return')
  const items = b ? card.covers.map(id => '- ' + id + ' — ' + b.requirements[id]) : []
  return [
    board.goal, stage, 'Card ' + card.id + ' — ' + card.task,
    b && 'Base ' + b.base + ' · ' + (b.version === 'none' ? 'No version change' : 'Release ' + b.version),
    card.stage !== 'implement' && 'Revision ' + card.sha,
    ...items, 'Acceptance — ' + card.accept, ...(b?.constraints ?? []).map(s => 'Constraint — ' + s),
    card.after.length && 'Dependencies — ' + card.after.join(', '),
    'Reserved resources — ' + card.locks.join(', '),
    card.stage !== 'review' && 'For game changes, start with the smallest relevant deterministic check. Run python3 scripts/gameqa/qa.py check PROFILE (catalog, food or mobs). For poses use node scripts/gameqa/frames.mjs compare. See scripts/gameqa/README.md.',
    card.stage !== 'review' && 'Skip manual play and screenshot sweeps for passing cases. Use focused client automation for uncovered UI or input. Limit human review to remaining gaps. Keep required checks and CI.',
    'Before local GPU work check other agents and factories, including manual tests. Use the shared queue from your test worktree.',
    'gpu="$coordinator/.agents/skills/software-factory/scripts/gpu.mjs"',
    'node "$gpu" status',
    'node "$gpu" run ' + run + ' ' + card.id + ' "$owner" -- COMMAND [ARGS...]',
    'Queue browser gameplay, native rendering, Studio and benchmarks. For interactive QA use hold instead of run in a live TTY and wait for acquisition. Close clients before release. Report waits and keep CPU work moving.',
    returned && 'Previous finding (evidence only) — ' + returned.proof,
    'Report milestones and blockers. No nested agents, integration, publishing or board changes.',
  ].filter(Boolean).join('\n')
}
