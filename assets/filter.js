// Keep the selection in the link, including when the board runs inside oklo.org.
(() => {
  const controls = document.querySelector('.board-controls')
  const outside = document.querySelector('#outside')
  if (outside && self !== top) outside.hidden = false
  if (!controls) return
  controls.hidden = false
  const search = document.getElementById('rung-search')
  const toggle = document.getElementById('open-filter')
  const tabs = [...document.querySelectorAll('[data-filter]')]
  const rows = [...document.querySelectorAll('[data-rank]')]
  const groups = [...document.querySelectorAll('.difficulty-group')]
  const links = [...document.querySelectorAll('a[href^="s/"]')]
  for (const a of links) a.dataset.path = a.getAttribute('href')
  let group = ''
  const page = tabs.length ? 'open' : 'index'
  function read() {
    const state = new URLSearchParams(location.hash.slice(1))
    group = tabs.some(b => b.dataset.filter === state.get('group')) ? state.get('group') : ''
    search.value = state.get('q') || ''
    if (toggle) toggle.setAttribute('aria-pressed', String(state.has('open')))
    for (const row of rows) {
      if (row.tagName === 'DETAILS') row.open = state.getAll('show').includes(row.dataset.rank)
    }
    update(false)
  }
  function update(save = true) {
    const raw = search.value.trim()
    const query = raw.toLowerCase()
    const rank = /^#?0*(\d+)$/.exec(query)
    const onlyOpen = toggle?.getAttribute('aria-pressed') === 'true'
    const state = new URLSearchParams()
    if (raw) state.set('q', raw)
    if (onlyOpen) state.set('open', '1')
    if (group) state.set('group', group)
    let shown = 0
    for (const row of rows) {
      const match = rank ? Number(rank[1]) === Number(row.dataset.rank) :
        (row.textContent + ' ' + row.dataset.id).toLowerCase().includes(query)
      row.hidden = !match || (onlyOpen && row.dataset.open !== 'true') ||
        (group && group !== row.closest('.difficulty-group').id)
      if (!row.hidden) {
        shown++
        if (row.open) state.append('show', row.dataset.rank)
      }
    }
    for (const tab of tabs) tab.setAttribute('aria-pressed',String(tab.dataset.filter === group))
    for (const section of groups) {
      section.hidden = !section.querySelector('[data-rank]:not([hidden])')
      const jump = document.querySelector('.band-nav a[href="#' + section.id + '"]')
      if (jump) jump.hidden = section.hidden
    }
    document.getElementById('filter-count').textContent = shown+' shown'
    document.getElementById('no-results').hidden = shown !== 0
    const fragment = state.size ? '#' + state : ''
    if (save && location.hash !== fragment) {
      try { history.replaceState(null, '', location.pathname + location.search + fragment) }
      catch { location.hash = fragment }
    }
    if (outside) outside.href = 'https://oklo.github.io/malbolge-rungs/' + page + '.html' + fragment
    for (const a of links) {
      const [path, section] = a.dataset.path.split('#')
      const q = new URLSearchParams()
      if (state.size || page === 'open') {
        q.set('from', page)
        q.set('filters', state.toString())
      }
      a.href = path + (q.size ? '?' + q : '') + (section ? '#' + section : '')
    }
  }
  search.addEventListener('input', () => update())
  toggle?.addEventListener('click', () => {
    toggle.setAttribute('aria-pressed', String(toggle.getAttribute('aria-pressed') !== 'true'))
    update()
  })
  for (const tab of tabs) tab.addEventListener('click', () => {
    group = tab.dataset.filter
    search.value = ''
    update()
  })
  for (const el of document.querySelectorAll('details[data-rank]')) el.addEventListener('toggle', () => update())
  for (const jump of document.querySelectorAll('.band-nav a')) jump.addEventListener('click', e => {
    if (e.ctrlKey || e.metaKey || e.shiftKey) return
    e.preventDefault()
    document.getElementById(jump.hash.slice(1)).scrollIntoView()
  })
  window.addEventListener('hashchange',read)
  read()
})()
