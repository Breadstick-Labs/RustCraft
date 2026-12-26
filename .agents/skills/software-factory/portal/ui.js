const el = id => document.getElementById(id)
const escapeText = value => String(value ?? '').replace(/[&<>"']/g, c =>
  ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c])
const repo = 'https://github.com/Breadstick-Labs/RustCraft'
const link = (kind, n) => Number.isSafeInteger(n) ? '<a target="_blank" rel="noopener noreferrer" href="' +
  repo + '/' + kind + '/' + n + '">#' + n + '</a>' : ''
const stages = { implement: 'Implementation', review: 'Review', test: 'Testing', pr: 'PR queue' }
const symbols = [
  'M4 5h16v14H4zM4 10h16M10 10v9',
  'M15 20v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2M12 7a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0M16 4q6 3 0 7M18 14q4 1 4 6',
  'M4 10a8 8 0 1 1 2 8M4 4v6h6M12 8v5l3 2',
  'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M8 12l3 3 5-6',
]
const date = value => value ? new Date(value).toLocaleString() : '—'
const time = value => new Date(value).toLocaleTimeString([], { hour12: false })
const empty = text => '<div class="empty">' + text + '</div>'
const parameters = new URLSearchParams(location.search)
const selected = parameters.get('run') || ''
let source = parameters.get('source') || ''
let demo = parameters.has('demo')
let current, data, focused, tag, changed = new Set()

function sample() {
  const tasks = [
    ['implement', 'drops', 'Restore crop drops at maturity', 'Willow'],
    ['implement', 'saves', 'Preserve seeds after reconnect'],
    ['implement', 'loot', 'Check village chest loot'],
    ['review', 'hunger', 'Match hunger and saturation costs', 'Rowan'],
    ['review', 'tools', 'Review harvest tool durability'],
    ['test', 'browser', 'Replay the first day in survival', 'Sage'],
    ['pr', 'baking', 'Fix bread crafting quantities'],
    ['pr', 'cooking', 'Verify furnace cooking times'],
  ]
  const stamp = minutes => new Date(Date.now() - minutes * 60000).toISOString()
  const cards = tasks.map(([stage, id, task, owner], i) => ({
    stage, id, task, owner, locks: [id], blockedBy: i === 1 ? ['drops'] : [], after: i === 1 ? ['drops'] : [],
    accept: 'Verify the behavior in a fresh survival world and cover it with a regression test.',
    claimedAt: owner ? stamp(i + 1) : undefined,
    history: i === 0 ? [{ stage: 'test', action: 'return', proof: 'Immature plants yielded mature crops.', actor: 'Sage', at: stamp(11) }]
      : i < 3 ? [] : [{ stage: i > 5 ? 'test' : 'implement', action: 'pass', proof: 'Seeded regression passed.', actor: 'Ash', at: stamp(i + 5) }],
  }))
  return { goal: 'Food & farming', updatedAt: stamp(1), cards, ready: ['loot', 'tools'], layers: [] }
}
const example = sample()

function label(c) {
  if (c.stage === 'implement' && c.history.some(h => h.action === 'return')) return 'Rework'
  if (c.owner) return 'Active'
  if (c.blockedBy.length) return 'Blocked'
  if (c.stage !== 'pr') return 'Ready'
  if (!data.bound) return 'Tested'
  const pr = data.layers.find(l => l.ids.includes(c.id))?.pr
  return data.poll?.results.find(g => g.pr === pr)?.state === 'green' ? 'Green' : 'Checking'
}

function history(c) {
  const all = [...c.history]
  for (const h of c.history) {
    if (h.claimedAt) all.push({ action: 'claim', stage: h.stage, actor: h.actor, at: h.claimedAt })
  }
  if (c.claimedAt) all.push({ action: 'claim', stage: c.stage, actor: c.owner, at: c.claimedAt })
  return all.map(h => ({ ...h, card: c, text: ({
    note: 'Progress', return: 'Returned from ' + stages[h.stage], pass: stages[h.stage] + ' passed',
    release: 'Released', claim: 'Started ' + stages[h.stage].toLowerCase(),
  })[h.action] })).sort((a, b) => b.at.localeCompare(a.at))
}

function drawCards() {
  if (!data) return
  const query = el('search').value.trim().toLowerCase()
  const visible = data.cards.filter(c => [c.id, c.task, c.owner, c.issue, c.sha].join(' ').toLowerCase().includes(query) &&
    ({ active: c.owner, ready: data.ready.includes(c.id), blocked: c.blockedBy.length, rework: label(c) === 'Rework', '': true })[el('filter').value])
  const scroll = [...document.querySelectorAll('.items')].map(node => node.scrollTop)
  el('lanes').innerHTML = Object.entries(stages).map(([stage, title]) => {
    const cards = visible.filter(c => c.stage === stage)
    const content = cards.map(c => {
      const status = label(c)
      const latest = c.owner && history(c).find(h => h.action === 'note' && h.at >= c.claimedAt && h.actor === c.owner)
      const style = ['Blocked','Rework'].includes(status) ? 'warn' : status === 'Active' ? 'good' : ''
      const sub = c.owner || (c.blockedBy.length ? 'Waiting on ' + c.blockedBy.join(', ') :
        c.stage === 'pr' ? c.sha?.slice(0, 8) || 'Local checks passed' : 'Unassigned')
      return '<button class="card ' + (changed.has(c.id) ? 'flash' : '') + '" data-id="' + escapeText(c.id) +
        '"><span class="line"><span class="mini">' + escapeText(c.issue ? '#' + c.issue : c.id) +
        '</span><span class="tag ' + style + '">' + status + '</span></span><b>' + escapeText(c.task) +
        '</b><small>' + escapeText(sub) + '</small>' +
        (latest ? '<span class="note">' + escapeText(latest.proof) + '</span>' : '') + '</button>'
    }).join('')
    return '<section class="lane ' + stage + '"><h3>' + title + '<span>' + cards.length +
      '</span></h3><div class="items">' + (content || empty('No cards')) + '</div></section>'
  }).join('')
  document.querySelectorAll('.items').forEach((node, i) => { node.scrollTop = scroll[i] || 0 })
  changed.clear()
}

function details() {
  const c = data.cards.find(c => c.id === focused)
  if (!c) return el('detail').close()
  const layer = data.layers?.find(l => l.ids.includes(c.id))
  const records = history(c).map(h => '<div class="record"><b>' + h.text + '</b> · ' + escapeText(h.actor) +
    '<br><small>' + date(h.at) + '</small><p>' + escapeText(h.proof) + '</p></div>').join('')
  const fields = [['Stage', stages[c.stage] + ' · ' + label(c)], ['Owner', c.owner || 'Unassigned'],
    ['Card', c.id], ['Dependencies', c.after.join(', ')], ['Blocked by', c.blockedBy.join(', ')],
    ['Locks', c.locks.join(', ')], ['Worktree', c.workspace], ['Last revision', c.sha],
    ['Stack branch', layer?.branch], ['Integrated revision', layer?.head], ['Integration proof', layer?.proof]]
  el('content').innerHTML = '<h2 id="detailTitle">' + escapeText(c.task) + '</h2><p>' + escapeText(c.accept) +
    '</p><p>' + link('issues', c.issue) + ' ' + link('pull', layer?.pr) + '</p><dl>' +
    fields.filter(([, v]) => v).map(([k, v]) => '<dt>' + k + '</dt><dd>' + escapeText(v) + '</dd>').join('') +
    '</dl><h3>History & evidence</h3>' + (records || empty('Awaiting assignment'))
}

function metrics(counts) {
  el('metrics').innerHTML = counts.map(([title, n], i) => '<div class="metric"><span>' + title +
    '</span><strong>' + n + '</strong><svg viewBox="0 0 24 24" aria-hidden="true"><path d="' + symbols[i] + '"/></svg></div>').join('')
}

const route = f => '?run=' + encodeURIComponent(f.run) + '&source=' + encodeURIComponent(f.source)
function title(f) {
  const others = current.factories.filter(other => other.run === f.run && other.source !== f.source)
  if (!others.length) return f.run
  const suffix = others.some(o => o.checkout === f.checkout) ? ' / ' + f.source.slice(0, 6) : ''
  return f.run + ' · ' + f.checkout + suffix
}

function phase(f) {
  if (f.recovery) return 'Recovery copy'
  if (f.paused) return 'Paused'
  if (f.questions) return 'Awaiting input'
  if (f.questions === 0) return 'Planning'
  if (f.rework) return 'Rework'
  if (f.bound) return f.gate === 'green' ? 'Checks passed' : 'Watching gates'
  if (f.stack) return 'Repairing stack'
  if (!f.total) return 'Standby'
  return f.total === f.tested ? 'Ready to stack' : 'In progress'
}

function overview() {
  const all = current.factories
  const visible = all.filter(f => !el('hidePaused').checked || !f.paused)
    .sort((a, b) => Number(!!a.paused) - Number(!!b.paused) || (b.updatedAt || '').localeCompare(a.updatedAt || ''))
  const sum = key => visible.reduce((total, f) => total + f[key], 0)
  const tested = sum('tested'), total = sum('total')
  el('phase').textContent = 'All factories'
  el('identity').textContent = 'Local dashboard'
  el('goal').textContent = visible.length ? visible.length + ' factory ' + (visible.length === 1 ? 'run' : 'runs') : 'Software factory'
  el('progressText').textContent = total ? tested + ' of ' + total + ' cards through local testing' :
    all.length && !visible.length ? 'All runs are paused' : all.length ? 'Waiting for work plans' : 'New runs will appear here automatically.'
  el('progress').value = total ? 100 * tested / total : 0
  metrics([['Total cards', total], ['Assigned', sum('assigned')], ['Rework', sum('rework')],
    ['Checks passed', visible.filter(f => f.bound && f.gate === 'green').length]])
  el('factories').innerHTML = visible.map(f => {
    const name = title(f)
    const tone = f.paused ? '' : f.questions || f.rework || f.recovery ? 'warn' : 'good'
    return '<a class="panel" href="' + escapeText(route(f)) + '"><div class="line"><span class="mini">' +
      escapeText(name) + '</span><span class="tag ' + tone + '">' + phase(f) + '</span></div>' +
      '<h3>' + escapeText(f.goal || 'Preparing the work plan') + '</h3><div>' +
      '<div class="line"><span>' + f.tested + ' / ' + f.total + ' tested</span><small>' + f.assigned + ' assigned' +
      (f.rework ? ' · ' + f.rework + ' rework' : '') + '</small></div><progress aria-label="Cards tested" max="' +
      (f.total || 1) + '" value="' + f.tested + '"></progress></div><small class="line"><span>' +
      escapeText([f.checkout, f.version !== 'none' && f.version].filter(Boolean).join(' · ')) + '</span>' +
      '<time>' + date(f.updatedAt) + '</time></small></a>'
  }).join('') || empty(all.length ? 'All runs are paused' : 'No factories yet · <a href="?demo=1">Explore a sample run</a>')
  el('updated').textContent = visible.length + ' of ' + all.length + ' runs shown'
}

function render() {
  const { board, run, factories, recovery } = current
  const chosen = factories.find(f => f.run === run && f.source === current.source)
  const home = !demo && !chosen
  el('overview').hidden = !home
  el('work').hidden = home
  el('runs').innerHTML = '<option value="/">All factories</option>' +
    factories.map(f => '<option value="' + escapeText(route(f)) + '">' + escapeText(title(f)) + '</option>').join('') +
    '<option value="?demo=1">Sample run</option>'
  el('runs').value = demo ? '?demo=1' : home ? '/' : route(chosen)
  const gpu = current.gpu
  const slot = job => escapeText(job.run + ' / ' + job.card + ' · ' + job.owner)
  const gpuPanel = el('gpu')
  gpuPanel.hidden = demo
  gpuPanel.innerHTML = '<strong>Local GPU</strong>' + (gpu == null ? 'Queue unavailable' :
    !gpu.length ? 'No reservations' : (gpu[0].started ? 'In use by ' : 'Starting ') + slot(gpu[0]) +
      (gpu.length > 1 ? '<span>Waiting (' + (gpu.length - 1) + ')</span> ' + gpu.slice(1).map(slot).join(' → ') : ''))
  if (home) {
    el('detail').close()
    el('notice').hidden = !run
    el('notice').textContent = current.ambiguous ? 'Multiple checkouts use this name. Choose a run below.' : 'This run is unavailable.'
    return overview()
  }
  const previous = data
  data = demo ? example : board || { goal: run ? 'Preparing the work plan' : 'Ready for a run', cards: [], ready: [] }
  const working = data.cards.filter(c => c.owner).length
  const tested = data.cards.filter(c => c.stage === 'pr').length
  const total = data.cards.length
  const gates = data.bound ? data.poll?.results ?? [] : []
  const green = gates.filter(g => g.state === 'green').length
  const warning = demo ? 'Sample data · Switch runs to follow real work.' : recovery ? 'Showing the recovery copy. Check the coordinator board.' :
    data.questions ? 'Waiting for your input in the factory chat.' :
    data.syncPending ? 'GitHub tracker update pending. Local progress is current.' : ''
  el('notice').textContent = warning
  el('notice').hidden = !warning
  el('phase').textContent = demo ? 'Sample run' : data.paused ? 'Paused' : data.bound ?
    (data.poll?.state === 'green' ? 'Checks passed' : 'Watching gates') : data.stack ? 'Repairing stack' :
    data.questions ? 'Awaiting input' : data.questions === 0 ? 'Planning' :
    !total ? 'Standby' : tested === total ? 'Ready to stack' : 'In progress'
  el('identity').textContent = demo ? 'food' : [title(chosen), data.version !== 'none' && data.version].filter(Boolean).join(' · ')
  el('goal').textContent = data.goal
  el('progressText').innerHTML = total ? '<b>' + tested + ' of ' + total + '</b> cards through local testing · ' +
    Math.round(100 * tested / total) + '%' : 'This page updates automatically when the coordinator starts a run.'
  el('progress').value = total ? 100 * tested / total : 0
  el('progress').setAttribute('aria-label', 'Cards through local testing')
  const counts = [['Total cards', total], ['Assigned', working], ['Rework', data.cards.filter(c => label(c) === 'Rework').length],
    ['PRs green', data.bound ? green + ' / ' + data.layers.length : '—']]
  metrics(counts)
  if (previous) {
    const old = new Map(previous.cards.map(c => [c.id, JSON.stringify(c)]))
    changed = new Set(data.cards.filter(c => old.get(c.id) !== JSON.stringify(c)).map(c => c.id))
  }
  drawCards()
  const events = data.cards.flatMap(history).sort((a, b) => b.at.localeCompare(a.at))
  el('eventsCount').textContent = events.length + ' events'
  el('events').innerHTML = events.slice(0, 80).map(h => '<button class="event" data-id="' + escapeText(h.card.id) +
    '"><time>' + time(h.at) + '</time><span>' + h.text + ' · ' + escapeText(h.card.id) + '<small>' +
    escapeText(h.actor) + (h.action === 'note' ? ' · ' + escapeText(h.proof) : '') + '</small></span></button>').join('') ||
    empty('Agent updates will appear here')
  el('tracker').innerHTML = data.issue ? 'Tracker ' + link('issues', data.issue) : ''
  el('gates').innerHTML = data.layers?.map(l => {
    const result = data.poll?.results.find(g => g.pr === l.pr)
    const status = !data.bound ? (result?.state === 'failed' ? 'Failed' : 'Recheck') : result?.state ?? 'waiting'
    return '<div class="gate">' + link('pull', l.pr) + '<div>' + escapeText(l.branch) + '<small>' + escapeText(l.head.slice(0, 8)) +
      ' · ' + escapeText(l.ids.join(', ')) + '</small></div><b class="' + (status === 'green' ? 'good' : 'warn') + '">' +
      escapeText(status) + '</b></div>'
  }).join('') || empty('Waiting for the first published stack')
  if (data.poll) el('gates').insertAdjacentHTML('beforeend', '<small>Last check · ' + date(data.poll.at) + '</small>')
  el('handoff').textContent = data.next ? 'Handoff · ' + data.next : ''
  const last = [data.updatedAt, events[0]?.at, data.poll?.at].filter(Boolean).sort().at(-1)
  el('updated').textContent = last ? 'Last activity · ' + date(last) : ''
  if (el('detail').open) details()
}

document.addEventListener('click', e => {
  const item = e.target.closest('[data-id]')
  if (!item) return
  focused = item.dataset.id
  details()
  el('detail').showModal()
  el('detail').scrollTop = 0
})
el('close').onclick = () => el('detail').close()
el('detail').onclick = e => { if (e.target === el('detail')) el('detail').close() }
el('search').oninput = el('filter').onchange = drawCards
el('runs').onchange = () => location.assign(el('runs').value)
el('hidePaused').onchange = overview

async function update() {
  const live = el('live')
  try {
    const headers = { 'X-Factory': 'local' }
    if (tag) headers['If-None-Match'] = tag
    const response = await fetch('/state?run=' + encodeURIComponent(selected) + '&source=' + encodeURIComponent(source), { headers, signal: AbortSignal.timeout(4000) })
    if (response.status !== 304) {
      if (!response.ok) throw Error()
      current = await response.json()
      if (selected && current.source) source = current.source
      render()
      tag = response.headers.get('etag')
    }
    live.textContent = demo ? 'Sample' : 'Live'
    live.className = ''
  } catch {
    live.textContent = 'Reconnecting'
    live.className = 'off'
  } finally { setTimeout(update, document.hidden ? 6000 : 1500) }
}
update()
