(() => {
  const back = document.querySelector('.back a')
  const params = new URLSearchParams(location.search)
  const page = params.get('from') === 'open' ? 'open' : 'index'
  if (page === 'open') back.textContent = '← Open problems'
  const state = new URLSearchParams(params.get('filters') || '')
  back.href = '../' + page + '.html' + (state.size ? '#' + state : '')
})()
