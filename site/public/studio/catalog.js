// The worker owns the desktop registries and WebGPU. Keep independent selection
// state for each tab, and only request frames for the visible inspector.
const items = {
  All: 'All stacks', Blocks: 'Blocks', States: 'Placed states', Items: 'Items only',
  Armor: 'Wearable armor', Meals: 'Food and drinks', Creative: 'Creative palette', Extra: 'Outside Creative',
}
const actors = { All: 'All actors', mobs: 'Mobs', projectiles: 'Projectiles' }
const sizes = [[448, 252], [320, 240], [144, 256], [448, 192]]
const pageSize = 40

function options(select, names) {
  select.replaceChildren(...Object.entries(names).map(([key, label]) => new Option(label, key)))
}

function field(parent, title, values, value) {
  const label = document.createElement('label')
  const control = document.createElement(values ? 'select' : 'input')
  if (values) {
    options(control, Array.isArray(values) ? Object.fromEntries(values.map(v => [v, v])) : values)
    if (value !== undefined) control.value = value
  } else control.type = 'checkbox'
  label.append(title + ' ', control)
  parent.append(label)
  return control
}

function actorControls(parent, actor) {
  const choice = (label, values) => values && field(parent, label, values)
  const young = actor.young && field(parent, actor.young_name || 'Young')
  const appearance = choice('Appearance', actor.appearances && { '': 'Normal',
    ...Object.fromEntries(actor.appearances.map(s => [s, s])) })
  const motions = { '': actor.name === 'Dragon' ? 'Fly' : 'Turntable' }
  for (const key of ['walk', 'swim', 'hover', 'curing', 'shoot', 'melee', 'thrust', 'throw', 'volley', 'drink', 'cast', 'watch', 'tempt', 'flee', 'prime', 'cancel', 'hop', 'ignite', 'sit', 'feign', 'deliver', 'dance', 'roost', 'breach', 'ram', 'curl', 'shake', 'beg', 'bite', 'pounce', 'nap', 'hiss', 'flight', 'mimic', 'lift', 'offer', 'rear', 'leap']) {
    if (actor[key]) motions[key] = key[0].toUpperCase() + key.slice(1)
  }
  if (actor.feign) motions.feign = 'Play dead'
  const motion = field(parent, 'Motion', motions)
  const scenery = field(parent, 'Stage', { '': 'Isolated', field: 'Field' })
  const gear = (label, values, none = 'None') => choice(label, values && { '': none,
    ...Object.fromEntries(values.map(v => [v, v.replace(/([a-z])([A-Z])/g, '$1 $2')])) })
  const weapon = gear('Weapon', actor.weapons, 'Automatic')
  const left = actor.left && field(parent, 'Left-handed')
  const selects = {
    weapon, helmet: gear('Helmet', actor.materials), chest: gear('Chestplate', actor.materials),
    legs: gear('Leggings', actor.materials), boots: gear('Boots', actor.materials),
    variant: choice('Variant', actor.variants), voice: choice('Voice', actor.voices),
    carrying: gear('Carrying', actor.carrying),
    carpet: gear('Carpet', actor.carpet),
    biome: choice('Region', actor.biomes), job: choice('Job', actor.professions),
    coat: choice('Coat', actor.coats), marking: choice('Marking', actor.markings),
    armor: choice('Armor', actor.armor && { '': 'None', ...Object.fromEntries(actor.armor.map(s => [s, s])) }),
    size: choice('Size', actor.sizes), puff: choice('Inflation', actor.puffs),
  }
  const bonded = actor.bonded && field(parent, 'Bonded')
  const collar = actor.collars && field(parent, 'Collar', actor.collars, 'Red')
  const scutes = gear('Wolf armor', actor.scutes)
  const dyed = scutes && field(parent, 'Dyed scutes')
  const scuteTint = scutes && field(parent, 'Armor color')
  if (scuteTint) {
    scuteTint.type = 'color'
    scuteTint.value = '#2c9b9d'
  }
  const saddle = actor.saddle && field(parent, 'Saddle')
  const packChest = actor.chest && field(parent, 'Pack chest')
  const harness = gear('Harness', actor.harness)
  const goggles = actor.goggles && field(parent, 'Lower goggles')
  const offhand = actor.shell && field(parent, 'Nautilus shell')
  const tint = actor.armor && field(parent, 'Leather dye')
  if (tint) {
    tint.type = 'color'
    tint.value = '#9f5734'
  }
  const shorn = actor.fleece && field(parent, 'Shorn')
  const rainbow = actor.rainbow_frames && field(parent, 'Rainbow (jeb_)')
  const dye = actor.fleece && field(parent, 'Wool', actor.colors)
  const shell = actor.shell_dyes && field(parent, 'Shell', ['Undyed', ...actor.shell_dyes])
  const preset = actor.presets && field(parent, 'Preset', [...actor.presets, 'Custom'])
  const pattern = choice('Pattern', actor.patterns)
  const base = pattern && field(parent, 'Base', actor.colors)
  const accent = pattern && field(parent, 'Accent', actor.colors, actor.colors[7])
  return () => {
    if (actor.name === 'Frog') {
      const gait = motion.options[1]
      gait.value = young.checked ? 'swim' : 'walk'
      gait.text = young.checked ? 'Swim' : 'Walk'
    }
    // Young piglins cannot equip the adult kit. Preserve it for switching back.
    const youngPiglin = actor.name === 'Piglin' && young.checked
    if (left) left.disabled = youngPiglin
    for (const key of ['shoot', 'volley', 'drink', 'cast', 'ram', 'rear', 'melee', 'thrust']) {
      if (!actor[key]) continue
      const action = motion.querySelector('[value=' + key + ']')
      const canSpit = key === 'volley' && ['Llama', 'TraderLlama'].includes(actor.name)
      const canRam = key === 'ram' && actor.name === 'Goat'
      action.disabled = key === 'melee' || key === 'thrust'
        ? youngPiglin
        : !!young?.checked && !canSpit && !canRam
      if (action.disabled && motion.value === key) motion.value = ''
    }
    // The inspector and the CLI use the same compatibility lists and default
    // weapons. Never submit the weapon from an incompatible previous pose.
    if (weapon) {
      const allowed = actor[motion.value + '_weapons'] || actor.weapons
      for (const option of weapon.options) {
        option.disabled = option.value !== '' && !allowed.includes(option.value)
      }
      if (weapon.selectedOptions[0].disabled) weapon.value = ''
    }
    if (actor.name === 'SulfurCube') {
      const carried = young.checked ? '' : selects.carrying.value
      for (const key of ['hop', 'ignite']) {
        const action = motion.querySelector('[value=' + key + ']')
        action.disabled = key === 'hop' ? !!carried : carried !== 'Tnt'
        if (action.disabled && motion.value === key) motion.value = ''
      }
    }
    const args = [motion.value, scenery.value].filter(Boolean)
    if (left?.checked && !left.disabled) args.push('left')
    if (offhand?.checked) args.push('shell')
    if (young?.checked) args.push('young')
    if (bonded) {
      const sit = motion.value === 'sit'
      bonded.disabled = sit || (!!young?.checked && !actor.young_bond)
      if (sit || (!bonded.disabled && bonded.checked)) args.push('bonded')
      if (collar) {
        collar.disabled = !sit && (bonded.disabled || !bonded.checked)
        if (!collar.disabled) args.push('collar', collar.value)
      }
    }
    if (scutes) {
      scutes.disabled = collar.disabled || young.checked
      dyed.disabled = scutes.disabled || !scutes.value
      scuteTint.parentElement.hidden = dyed.disabled || !dyed.checked
      if (!dyed.disabled) args.push('scutes', scutes.value)
      if (!scuteTint.parentElement.hidden) args.push('tint', scuteTint.value.slice(1))
    }
    if (appearance?.value) args.push(...appearance.value.split(' '))
    if (shell && shell.selectedIndex > 0) args.push('dye', String(shell.selectedIndex - 1))
    for (const [key, control] of Object.entries(selects)) {
      if (!control) continue
      control.disabled = !!young?.checked && (key === 'job' || key === 'armor' || key === 'carrying' || key === 'carpet' ||
        (youngPiglin && ['weapon', 'helmet', 'chest', 'legs', 'boots'].includes(key)) ||
        (key === 'variant' && actor.adult_variants))
      if (!control.disabled && control.value) {
        args.push(key, key === 'carpet' ? String(control.selectedIndex - 1) : control.value)
      }
    }
    if (tint) {
      tint.parentElement.hidden = selects.armor.disabled || selects.armor.value !== 'Leather'
      if (!tint.parentElement.hidden) args.push('tint', tint.value.slice(1))
    }
    for (const [control, key] of [[saddle, 'saddle'], [packChest, 'chest']]) {
      if (!control) continue
      control.disabled = !!young?.checked
      if (control.checked && !control.disabled) args.push(key)
    }
    if (harness) {
      harness.disabled = !!young?.checked
      if (!harness.disabled && harness.value) args.push('harness', String(harness.selectedIndex - 1))
    }
    if (goggles) {
      goggles.disabled = harness.disabled || !harness.value
      if (!harness.value) goggles.checked = false
      if (goggles.checked && !goggles.disabled) args.push('goggles')
    }
    if (dye) {
      dye.disabled = shorn.checked && !!young?.checked
      args.push('dye', String(dye.selectedIndex))
      if (shorn.checked) args.push('shorn')
      if (rainbow?.checked) args.push('jeb_')
    }
    if (preset) {
      for (const control of [pattern, base, accent]) control.disabled = preset.value !== 'Custom'
      if (pattern.disabled) args.push('preset', preset.value)
      else args.push('pattern', pattern.value, 'base', String(base.selectedIndex), 'accent', String(accent.selectedIndex))
    }
    const length = rainbow?.checked ? actor.rainbow_frames : (actor[motion.value + '_frames'] ?? actor.frames)
    return { actor: actor.key, args, length }
  }
}

export function catalog(root, request, save, openScript) {
  const isActor = root.id === 'actors'
  const isSite = root.id === 'structures'
  const isItem = root.id === 'items'
  root.append(document.getElementById('inspector').content.cloneNode(true))
  const ui = Object.fromEntries([...root.querySelectorAll('[data-id]')].map(el => [el.dataset.id, el]))
  const { filter, query, model, rows, frame, variants, view, info } = ui
  let matches, selected, listing, params, pin, task, playing = false
  let yaw = 0, pitch = 0
  let iconPage, iconData, paintedPage
  let motion, lid
  options(filter, isSite ? { All: 'All realms', Overworld: 'Overworld', Nether: 'Nether', End: 'End', Pieces: 'Pieces' }
    : isActor ? actors : items)
  options(view, isSite ? { 0: 'Global', 1: 'Outside', 2: 'Inside', 3: 'Special' }
    : isActor ? { '': 'Angle', front: 'Front', side: 'Side', back: 'Back', iso: 'Iso' }
    : { 0: 'Placed / model', 1: 'Ground pickup', 2: 'First person', 3: 'Explorer' })
  query.placeholder = isSite ? 'Find a structure…' : isActor ? 'Mob or projectile…' : 'Name, 35:9, #301…'

  if (isSite) {
    model.setAttribute('aria-label', 'Structure preview')
    frame.setAttribute('aria-label', 'Orbit frame')
    root.querySelector('.note').textContent = 'Global frames the whole structure. Outside shows the facade. Inside and Special cut through the roof to reveal the interior and a landmark. Choose Pieces to inspect an individual template. Drag to orbit or use Play for a full turn.'
    const angles = document.createElement('div')
    angles.setAttribute('role', 'group')
    angles.setAttribute('aria-label', 'Structure view')
    angles.className = 'site-angles'
    for (const option of view.options) {
      const button = document.createElement('button')
      button.textContent = option.text
      button.setAttribute('aria-pressed', option.selected)
      button.onclick = () => {
        view.value = option.value
        for (const angle of angles.children) angle.setAttribute('aria-pressed', angle === button)
        reset()
      }
      angles.append(button)
    }
    view.hidden = true
    root.querySelector('.screen').before(angles)
    variants.className = 'row'
    root.querySelector('.camera').append(variants)
    info.setAttribute('aria-live', 'polite')
  }

  function siteControls(row) {
    const layer = field(variants, 'Layers above', Array.from({ length: 7 }, (_, i) => String(i)), '1')
    return () => {
      variants.hidden = view.selectedIndex < 2
      return { structure: row.index, view: view.selectedIndex, layer: Number(layer.value) }
    }
  }

  function pause() {
    motion = null
    task?.abort()
    playing = false
    ui.play.textContent = 'Play'
  }
  function begin() {
    task?.abort()
    task = new AbortController()
    ui.save.disabled = true
    return task.signal
  }
  function message(text) {
    model.hidden = true
    ui.message.textContent = text
    ui.message.hidden = false
    ui.save.disabled = true
  }
  function error(reason, signal) {
    if (signal.aborted) return
    pause()
    message(reason.message || String(reason))
  }
  function jump(key, scope) {
    query.value = key
    filter.value = scope
    search()
  }
  function link(label, action) {
    const button = document.createElement('button')
    button.textContent = label
    button.onclick = action
    info.append(button)
    return button
  }
  function chestControls(chest) {
    const panel = document.createElement('div')
    panel.className = 'lid-controls'
    variants.append(panel)
    const angle = field(panel, 'Lid')
    angle.type = 'range'
    angle.max = 90
    angle.value = 0
    const value = document.createElement('output')
    const open = document.createElement('button')
    const close = document.createElement('button')
    open.textContent = 'Open'
    close.textContent = 'Close'
    const buttons = document.createElement('span')
    buttons.append(open, close)
    panel.append(value, buttons)
    const large = chest.pair && field(panel, 'Large chest')
    if (large) large.checked = chest.large
    function update(degrees) {
      angle.value = Math.round(degrees)
      value.textContent = angle.value + '°'
      open.disabled = degrees >= 90
      close.disabled = degrees <= 0
    }
    angle.oninput = () => {
      motion = null
      update(angle.valueAsNumber)
      draw()
    }
    function play(opening) {
      pause()
      const start = performance.now()
      const phase = 1 - Math.cbrt(1 - angle.valueAsNumber / 90)
      motion = () => {
        const elapsed = (performance.now() - start) / (1000 * chest.duration)
        const t = Math.min(1, Math.max(0, phase + (opening ? elapsed : -elapsed)))
        const degrees = 90 * (1 - (1 - t) ** 3)
        update(degrees)
        if (t === (opening ? 1 : 0)) motion = null
        return degrees
      }
      draw()
    }
    open.onclick = () => play(true)
    close.onclick = () => play(false)
    update(0)
    return {
      reset() { motion = null; update(0); if (large) large.checked = chest.large },
      params(visible) {
        panel.hidden = !visible
        if (!visible) { motion = null; return {} }
        return { lid: motion ? motion() : angle.valueAsNumber, large: large ? large.checked : undefined }
      },
    }
  }
  const riders = [0, 0]
  let moving = false
  function vehicleControls(vehicle) {
    const { count, choices, scripts, boat } = vehicle
    const panel = document.createElement('div')
    panel.className = 'row'
    variants.append(panel)
    if (!count) panel.append('Utility cart · no passenger seats')
    const labels = Object.fromEntries(choices.map(([name], i) => [i, name]))
    const inputs = riders.map((choice, i) => {
      const title = i ? 'Seat 1 · passenger' : boat ? 'Seat 0 · driver' : 'Seat 0 · rider'
      const input = field(panel, title, labels, choice)
      input.onchange = () => { riders[i] = Number(input.value) }
      return input
    })
    const swap = count === 2 && link('Swap seats', () => {
      riders.reverse()
      inputs.forEach((input, i) => { input.value = riders[i] })
      draw()
    })
    const motion = count && field(panel, 'Moving ride')
    if (motion) {
      motion.checked = moving
      motion.onchange = () => { moving = motion.checked }
    }
    const allowed = (choice, i) => !choice || (i < count && choices[choice][3])
    const unavailable = () => riders.some((choice, i) => !allowed(choice, i))
    const open = count && link('Open ride in Scripts', () => {
      if (unavailable()) return
      openScript(scripts[Number(moving)] + riders.map((choice, i) => choices[choice][i + 1]).join(''))
    })
    if (open) open.disabled = true
    const warning = document.createElement('span')
    panel.append(warning)
    return visible => {
      panel.hidden = !visible
      const invalid = unavailable()
      inputs.forEach((input, i) => {
        input.parentElement.hidden = i >= count && !riders[i]
        for (const option of input.options) option.disabled = !allowed(option.index, i)
      })
      warning.textContent = invalid ? 'Seat unavailable for this rider. Choose Empty or change vehicle to keep this rider.' : ''
      if (swap) swap.hidden = !visible
      if (open) {
        open.hidden = !visible
        open.disabled = invalid
      }
      return visible ? { riders: riders.map((choice, i) => allowed(choice, i) ? choice : 0), rowing: moving } : {}
    }
  }
  function itemControls(row, { item, block, tiles, layouts, chest, pot, vehicle }) {
    const ride = vehicle && vehicleControls(vehicle)
    lid = chest && chestControls(chest)
    const states = filter.value === 'States'
    const layout = layouts.length && field(variants, 'Layout', ['solo', ...layouts])
    const underside = block && field(variants, 'Underside')
    const grip = (block || vehicle) && item && field(variants, 'Grip model')
    const ratio = field(variants, 'Aspect', ['16:9', '4:3', '9:16', '21:9'])
    const armor = item?.armor && field(variants, 'Matching set')
    const pose = item?.pose && field(variants, item.pose)
    const meal = item?.meal && field(variants, 'Eat / drink')
    if (meal) meal.onchange = () => {
      if (meal.checked) frame.value = item.meal / 2
    }
    if (block && !states) link('Placed states', () => jump(pot?.plain ?? item.key, 'States'))
    if (pot) link('Plain pot', () => jump(pot.plain, 'All'))
    if (states && item) link('Stack ' + item.key, () => jump(item.key, 'All'))
    if (block) link('Pin ' + block, () => {
      pin = block
      view.value = '2'
      jump(item?.key || '', 'All')
    })
    if (pin) link('Unpin ' + pin, () => { pin = null; select(selected) })
    if (item) {
      info.append(item.limit == null ? 'Preview only' : 'Stack limit ' + item.limit)
      if (item.durability) info.append(' · Durability ' + item.durability)
      if (item.fuel) info.append(' · Fuel ticks ' + item.fuel)
      if (item.effectTicks != null) {
        info.append(item.effectTicks === 1 ? ' · Instant effect' : ' · Base duration ' + item.effectTicks + ' ticks')
      }
      info.append(item.creative ? ' · Creative' : ' · Outside Creative')
      if (pot) {
        for (const label of pot.faces.split('\n')) {
          const face = document.createElement('span')
          face.textContent = label
          info.append(face)
        }
      }
      for (const [kind, ids] of Object.entries({
        sprite: [tiles.sprite, tiles.worn], terrain: [...(tiles.terrain || []), ...Object.values(tiles.parts || {}).flat(), tiles.water],
        variant: tiles.variant || [],
      })) {
        for (const n of new Set(ids)) {
          if (n != null) link(kind + ':' + n, () => jump(kind + ':' + n, 'All'))
        }
      }
    }
    for (const option of view.options) option.disabled = !item && option.value !== '0'
    if (!item) view.value = '0'
    return () => {
      const mode = Number(view.value)
      for (const control of [layout, underside, grip]) if (control) control.parentElement.hidden = mode !== 0
      ratio.parentElement.hidden = mode !== 2
      if (armor) armor.parentElement.hidden = mode !== 3
      if (meal) meal.parentElement.hidden = mode < 2
      if (pose) pose.parentElement.hidden = mode !== 2
      return {
        ...ride?.(mode === 0 && !grip?.checked),
        ...lid?.params(mode === 0 && !grip?.checked),
        states, index: row.index, view: mode, ratio: ratio.selectedIndex, pin,
        grip: !!grip?.checked, underside: !!underside?.checked, layout: layout?.value || '',
        armor: !!armor?.checked, pose: !!pose?.checked, meal: !!meal?.checked,
      }
    }
  }

  async function draw() {
    if (!params || root.hidden) return
    const signal = begin()
    try {
      if (isItem) await icons(signal)
      signal.throwIfAborted()
      do {
        const start = performance.now()
        const { length = 80, ...opts } = params()
        if (frame.max !== String(length - 1)) frame.max = String(length - 1)
        if (isActor && view.value) opts.args.push(view.value)
        const inspect = { ...opts, yaw, pitch, zoom: ui.zoom.valueAsNumber / 100,
          look: ui.look.value, night: ui.night.checked, frame: frame.valueAsNumber }
        ui.number.textContent = inspect.frame + ' / ' + frame.max
        const result = await request({ inspect }, signal)
        signal.throwIfAborted()
        const bytes = isSite ? result.pixels : result
        if (isSite && info.textContent !== result.location) info.textContent = result.location
        const [w, h] = isItem && opts.view === 2 ? sizes[opts.ratio] : [640, 480]
        if (model.width !== w || model.height !== h) { model.width = w; model.height = h }
        model.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(bytes.buffer), w, h), 0, 0)
        model.hidden = false
        ui.message.hidden = true
        ui.save.disabled = playing || !!motion
        if (!playing && !motion) return
        await new Promise(resolve => setTimeout(resolve, Math.max(0, 50 - (performance.now() - start))))
        signal.throwIfAborted()
        if (playing) frame.value = (inspect.frame + 1) % length
      } while (playing || motion)
    } catch (reason) { error(reason, signal) }
  }
  async function icons(signal) {
    const first = Math.floor(selected / pageSize) * pageSize
    const indices = matches.slice(first, first + pageSize).map(r => r.index)
    const states = filter.value === 'States'
    const storybook = ui.look.value === 'storybook'
    const page = JSON.stringify([states, storybook, indices])
    if (paintedPage === page) return
    if (iconPage !== page) {
      const bytes = await request({ icons: indices, states, storybook }, signal)
      signal.throwIfAborted()
      iconPage = page
      iconData = new Uint8ClampedArray(bytes.buffer)
    }
    paintedPage = page
    rows.querySelectorAll('canvas').forEach((icon, i) => {
      const offset = i * 32 * 32 * 4
      icon.getContext('2d').putImageData(new ImageData(iconData.subarray(offset, offset + 4096), 32, 32), 0, 0)
    })
  }
  function results() {
    const focused = rows.contains(document.activeElement)
    rows.replaceChildren()
    paintedPage = null
    ui.count.textContent = (matches.length ? selected + 1 : 0) + ' of ' + matches.length
    ui.next.disabled = ui.prev.disabled = matches.length < 2
    const first = Math.floor(selected / pageSize) * pageSize
    const page = (label, index) => {
      const button = document.createElement('button')
      button.textContent = label
      button.onclick = () => select(index)
      rows.append(button)
    }
    if (first) page('↑ Previous results', first - 1)
    matches.slice(first, first + pageSize).forEach(({ title, name, key, realm }, offset) => {
      const button = document.createElement('button')
      const code = document.createElement('code')
      code.textContent = realm || key
      if (isItem) {
        const icon = document.createElement('canvas')
        icon.width = icon.height = 32
        icon.setAttribute('aria-hidden', 'true')
        button.append(icon)
      }
      button.append(title || name, code)
      button.setAttribute('aria-pressed', offset + first === selected)
      button.onclick = () => select(offset + first)
      rows.append(button)
    })
    if (first + pageSize < matches.length) page('More results ↓', first + pageSize)
    const active = rows.querySelector('[aria-pressed=true]')
    if (active) {
      if (focused) active.focus({ preventScroll: true })
      const top = active.offsetTop
      if (top < rows.scrollTop || top + active.offsetHeight > rows.scrollTop + rows.clientHeight) rows.scrollTop = top
    }
  }
  async function select(index) {
    pause()
    const signal = begin()
    selected = index
    params = null
    lid = null
    variants.replaceChildren()
    info.replaceChildren()
    results()
    const row = matches[index]
    ui.title.textContent = row?.title || row?.name || 'No matches'
    ui.key.textContent = row?.realm || row?.key || ''
    ui.play.disabled = true
    message(row ? 'Loading preview…' : 'Try a different name or filter.')
    if (!row) return
    try {
      if (isSite) params = siteControls(row)
      else if (isActor) params = actorControls(variants, row)
      else {
        const detail = await request({ detail: row.index, states: filter.value === 'States' }, signal)
        signal.throwIfAborted()
        params = itemControls(row, detail)
        if (filter.value !== 'States') ui.title.textContent = detail.item.name
      }
      ui.play.disabled = false
      if (isSite) reset()
      else draw()
    } catch (reason) { error(reason, signal) }
  }
  async function search() {
    pause()
    params = null
    const signal = begin()
    ui.prev.disabled = ui.next.disabled = ui.play.disabled = true
    rows.replaceChildren()
    message('Searching…')
    const text = query.value.trim()
    try {
      if (isSite) {
        const pieces = filter.value === 'Pieces'
        if (!listing || (listing[0]?.realm === 'Pieces') !== pieces) {
          const result = await request({ filter: 'Structures', query: pieces ? 'pieces' : '' }, signal)
          signal.throwIfAborted()
          listing = result
        }
        signal.throwIfAborted()
        matches = listing.filter(row => (filter.value === 'All' || row.realm === filter.value) &&
          row.key.toLowerCase().includes(text.toLowerCase()))
      } else if (isActor) {
        listing ??= await request({ filter: 'Actors', query: '' }, signal)
        signal.throwIfAborted()
        const list = listing[filter.value] || [...listing.mobs, ...listing.projectiles]
        const normalize = s => s.toLowerCase().replaceAll(' ', '')
        const term = normalize(text)
        matches = list.filter(a => normalize(a.key).includes(term) || normalize(a.title).includes(term) ||
          normalize(a.young_name || '').includes(term))
      } else {
        if (text.startsWith('#')) filter.value = 'States'
        const found = await request({ filter: filter.value, query: text }, signal)
        signal.throwIfAborted()
        matches = found.map(([index, name, key]) => ({ index, name, key }))
      }
      rows.scrollTop = 0
      select(0)
    } catch (reason) { error(reason, signal) }
  }
  function reset() {
    lid?.reset()
    if (isSite) {
      pause()
      const layer = variants.querySelector('select')
      if (layer) layer.value = '1'
    }
    yaw = pitch = 0
    ui.zoom.value = frame.value = 0
    draw()
  }
  query.oninput = search
  filter.onchange = () => {
    if (query.value.startsWith('#')) query.value = ''
    search()
  }
  ui.prev.onclick = () => select((selected + matches.length - 1) % matches.length)
  ui.next.onclick = () => select((selected + 1) % matches.length)
  variants.onchange = ui.night.onchange = ui.zoom.oninput = draw
  ui.look.onchange = draw
  ui.reset.onclick = model.ondblclick = reset
  view.onchange = () => { yaw = pitch = 0; draw() }
  frame.oninput = () => { pause(); draw() }
  ui.play.onclick = () => {
    playing = !playing
    ui.play.textContent = playing ? 'Pause' : 'Play'
    draw()
  }
  ui.save.onclick = () => {
    const row = matches[selected]
    const name = isSite ? row.name + '-' + view.selectedOptions[0].text : row.key
    save(model, name.replace(/[^a-z0-9-]+/gi, '-') + '-' + frame.value + '.png')
  }
  model.onpointerdown = e => model.setPointerCapture(e.pointerId)
  model.onpointermove = e => {
    if (!model.hasPointerCapture(e.pointerId)) return
    yaw -= e.movementX * .012
    pitch = Math.max(-1.45, Math.min(1.45, pitch + e.movementY * .01))
    draw()
  }
  model.onwheel = e => {
    e.preventDefault()
    ui.zoom.value = ui.zoom.valueAsNumber - e.deltaY * .1
    draw()
  }
  root.onkeydown = e => {
    if (e.target.matches('input,select')) return
    if (isSite && !e.metaKey && !e.ctrlKey && !e.altKey && /^[1-4]$/.test(e.key)) {
      root.querySelectorAll('.site-angles button')[Number(e.key) - 1].click()
    }
    if (ui.next.disabled) return
    if (['ArrowLeft', 'ArrowUp', 'ArrowDown', 'ArrowRight'].includes(e.key)) {
      e.preventDefault()
      if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') ui.prev.click()
      else ui.next.click()
    }
  }
  return { pause, resume: () => params ? draw() : search() }
}
