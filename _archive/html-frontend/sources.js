const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const srcRowsEl = document.getElementById('src-rows');
const enabledCountEl = document.getElementById('enabled-count');
const totalFetchedEl = document.getElementById('total-fetched');
const totalUniqueEl = document.getElementById('total-unique');
const toggleAutoEl = document.getElementById('toggle-auto-refresh');
const intervalValueEl = document.getElementById('interval-value');
const nextRefreshEl = document.getElementById('next-refresh');
const btnMinus = document.getElementById('btn-minus');
const btnPlus = document.getElementById('btn-plus');
const btnFetch = document.getElementById('btn-fetch');
const btnTelegram = document.getElementById('btn-telegram');
const errorMsg = document.getElementById('error-msg');

let config = null;
let nextRefreshAt = null; // epoch seconds, or null when auto-refresh is off

function showError(msg) {
  errorMsg.textContent = msg;
  errorMsg.style.display = msg ? 'block' : 'none';
}

function badgeFor(type) {
  if (type === 'api') return '<span class="badge badge-api">API</span>';
  if (type === 'github') return '<span class="badge badge-github">GITHUB</span>';
  return '<span class="badge badge-scrape">SCRAPE</span>';
}

function renderRows() {
  const enabledCount = config.sources.filter((s) => s.enabled).length;
  enabledCountEl.textContent = `sources · ${enabledCount} enabled`;

  srcRowsEl.innerHTML = config.sources
    .map(
      (s, i) => `
      <div class="src-row" data-index="${i}">
        <div class="src-name-cell">
          <div class="checkbox ${s.enabled ? 'checked' : ''}" data-index="${i}">${s.enabled ? '✓' : ''}</div>
          <span class="name">${s.name}</span>
        </div>
        <div>${badgeFor(s.source_type)}</div>
        <div class="dim" data-lastfetch="${s.name}">—</div>
        <div class="src-found" data-found="${s.name}">—</div>
      </div>`
    )
    .join('');

  srcRowsEl.querySelectorAll('.checkbox').forEach((el) => {
    el.addEventListener('click', async () => {
      const idx = parseInt(el.dataset.index, 10);
      const src = config.sources[idx];
      const newEnabled = !src.enabled;
      try {
        await invoke('toggle_source', { name: src.name, enabled: newEnabled });
        src.enabled = newEnabled;
        renderRows();
      } catch (err) {
        showError(String(err));
      }
    });
  });
}

function formatCountdown() {
  if (nextRefreshAt === null) return '--:--';
  const remaining = Math.max(0, nextRefreshAt - Math.floor(Date.now() / 1000));
  const mins = Math.floor(remaining / 60);
  const secs = remaining % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

function updateAutoRefreshUI() {
  toggleAutoEl.classList.toggle('on', config.auto_refresh);
  intervalValueEl.textContent = `${config.interval_minutes} min`;
  nextRefreshEl.textContent = `next: ${formatCountdown()}`;
}

async function loadConfig() {
  config = await invoke('load_config');
  if (config.auto_refresh) {
    nextRefreshAt = Math.floor(Date.now() / 1000) + config.interval_minutes * 60;
  }
  renderRows();
  updateAutoRefreshUI();
}

async function doFetch() {
  showError('');
  btnFetch.textContent = 'fetching...';
  btnFetch.disabled = true;
  try {
    const summary = await invoke('fetch_sources');
    totalFetchedEl.textContent = summary.total_fetched;
    totalUniqueEl.textContent = summary.unique;
    if (config.auto_refresh) {
      nextRefreshAt = Math.floor(Date.now() / 1000) + config.interval_minutes * 60;
    }
  } catch (err) {
    showError(String(err));
  } finally {
    btnFetch.textContent = 'fetch now';
    btnFetch.disabled = false;
  }
}

btnFetch.addEventListener('click', doFetch);
btnTelegram.addEventListener('click', () => {
  window.location.href = 'telegram.html';
});

toggleAutoEl.addEventListener('click', async () => {
  const newEnabled = !config.auto_refresh;
  try {
    await invoke('set_auto_refresh', { enabled: newEnabled, intervalMinutes: config.interval_minutes });
    config.auto_refresh = newEnabled;
    nextRefreshAt = newEnabled ? Math.floor(Date.now() / 1000) + config.interval_minutes * 60 : null;
    updateAutoRefreshUI();
  } catch (err) {
    showError(String(err));
  }
});

async function changeInterval(delta) {
  const next = Math.min(60, Math.max(1, config.interval_minutes + delta));
  if (next === config.interval_minutes) return;
  config.interval_minutes = next;
  try {
    await invoke('set_auto_refresh', { enabled: config.auto_refresh, intervalMinutes: next });
    if (config.auto_refresh) {
      nextRefreshAt = Math.floor(Date.now() / 1000) + next * 60;
    }
    updateAutoRefreshUI();
  } catch (err) {
    showError(String(err));
  }
}

btnMinus.addEventListener('click', () => changeInterval(-1));
btnPlus.addEventListener('click', () => changeInterval(1));

listen('fetch-progress', (event) => {
  const { name, count, last_fetch, error } = event.payload;
  const lastFetchCell = document.querySelector(`[data-lastfetch="${CSS.escape(name)}"]`);
  const foundCell = document.querySelector(`[data-found="${CSS.escape(name)}"]`);
  if (error) {
    if (foundCell) foundCell.textContent = 'error';
    if (lastFetchCell) lastFetchCell.textContent = '—';
    return;
  }
  if (foundCell) foundCell.textContent = count;
  if (lastFetchCell && typeof last_fetch === 'number') {
    lastFetchCell.textContent = 'just now';
  }
});

listen('scheduler-tick', () => {
  if (config) nextRefreshEl.textContent = `next: ${formatCountdown()}`;
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' || e.key === 's') {
    window.location.href = 'settings.html';
  } else if (e.key === 'f') {
    doFetch();
  } else if (e.key === 't') {
    window.location.href = 'telegram.html';
  }
});

loadConfig();
