const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const tabsEl = document.querySelectorAll('.tab');
const progressText = document.getElementById('progress-text');
const progressFill = document.getElementById('progress-fill');
const totalCountEl = document.getElementById('total-count');
const btnToggleRun = document.getElementById('btn-toggle-run');
const resultsBody = document.getElementById('results-body');
const checksPerSecEl = document.getElementById('checks-per-sec');
const sparklineCanvas = document.getElementById('sparkline');
const sparklineCtx = sparklineCanvas.getContext('2d');

const statEls = {
  total: document.getElementById('stat-total'),
  alive: document.getElementById('stat-alive'),
  dead: document.getElementById('stat-dead'),
  checking: document.getElementById('stat-checking'),
  avgMs: document.getElementById('stat-avg-ms'),
};
const pctEls = { elite: document.getElementById('pct-elite'), anon: document.getElementById('pct-anon'), trans: document.getElementById('pct-trans') };
const barEls = { elite: document.getElementById('bar-elite'), anon: document.getElementById('bar-anon'), trans: document.getElementById('bar-trans') };

// rows: Map<proxy, {proxy, status, anonymity, latency_ms, error}>
const rows = new Map();
let filter = 'all';
let protocolFilter = 'all';
let searchQuery = '';
let sortKey = 'proxy';
let sortAsc = true;
let running = true;
let totalExpected = 0;
const sparklineSamples = new Array(30).fill(0);
let lastCheckedForRate = 0;

const searchBox = document.getElementById('search-box');
const protocolSelect = document.getElementById('protocol-select');
const btnExport = document.getElementById('btn-export');
const modalOverlay = document.getElementById('modal-overlay');
const modalBox = document.getElementById('modal-box');

function protocolOf(proxy) {
  const idx = proxy.indexOf('://');
  return idx === -1 ? 'http' : proxy.slice(0, idx).toLowerCase();
}

function statusClass(status) {
  if (status === 'alive') return 'status-alive';
  if (status === 'dead') return 'status-dead';
  return 'status-checking';
}

function latencyClass(ms) {
  if (ms == null || ms <= 0) return 'dim';
  if (ms < 150) return 'latency-fast';
  if (ms < 400) return 'latency-medium';
  return 'latency-slow';
}

function anonLabel(a) {
  if (a === 'elite') return 'ELITE';
  if (a === 'anonymous') return 'ANON';
  if (a === 'transparent') return 'TRANS';
  return '';
}

function passesFilter(row) {
  let ok;
  switch (filter) {
    case 'alive': ok = row.status === 'alive'; break;
    case 'dead': ok = row.status === 'dead'; break;
    case 'elite': ok = row.status === 'alive' && row.anonymity === 'elite'; break;
    case 'anon': ok = row.status === 'alive' && row.anonymity === 'anonymous'; break;
    case 'trans': ok = row.status === 'alive' && row.anonymity === 'transparent'; break;
    default: ok = true;
  }
  if (!ok) return false;
  if (protocolFilter !== 'all' && protocolOf(row.proxy) !== protocolFilter) return false;
  if (searchQuery && !row.proxy.toLowerCase().includes(searchQuery)) return false;
  return true;
}

function rankStatus(status) {
  if (status === 'alive') return 0;
  if (status === 'checking') return 1;
  return 2;
}

function compareRows(a, b) {
  let less;
  switch (sortKey) {
    case 'status':
      less = rankStatus(a.status) - rankStatus(b.status);
      break;
    case 'anon':
      less = (a.anonymity || '').localeCompare(b.anonymity || '');
      break;
    case 'latency':
      less = (a.latency_ms || 0) - (b.latency_ms || 0);
      break;
    default:
      less = a.proxy.localeCompare(b.proxy);
  }
  return sortAsc ? less : -less;
}

function renderRows() {
  const visible = Array.from(rows.values()).filter(passesFilter).sort(compareRows);

  resultsBody.innerHTML = visible
    .map((row) => {
      const rowClass = row.status === 'dead' ? 'row-dead' : '';
      const statusText = row.status === 'alive' ? 'ALIVE' : row.status === 'dead' ? 'DEAD' : 'CHECKING';
      const anon = row.status === 'alive' ? anonLabel(row.anonymity) : row.status === 'checking' ? '&hellip;' : '&mdash;';
      const latency =
        row.status === 'alive' ? `${row.latency_ms}ms` : row.status === 'checking' ? '&hellip;' : '&mdash;';
      return `<tr class="${rowClass}" data-proxy="${row.proxy}">
        <td>${row.proxy}</td>
        <td class="${statusClass(row.status)}">${statusText}</td>
        <td class="dim">${anon}</td>
        <td class="col-latency ${latencyClass(row.status === 'alive' ? row.latency_ms : null)}">${latency}</td>
      </tr>`;
    })
    .join('');

  resultsBody.querySelectorAll('tr[data-proxy]').forEach((tr) => {
    tr.addEventListener('click', () => openDetails(tr.dataset.proxy));
  });
}

function openDetails(proxy) {
  const row = rows.get(proxy);
  if (!row) return;
  const statusText = row.status === 'alive' ? 'ALIVE' : row.status === 'dead' ? 'DEAD' : 'CHECKING';
  modalBox.innerHTML = `
    <h3>${row.proxy}</h3>
    <div class="modal-row"><span class="dim">protocol</span><span class="val">${protocolOf(row.proxy)}</span></div>
    <div class="modal-row"><span class="dim">status</span><span class="val ${statusClass(row.status)}">${statusText}</span></div>
    <div class="modal-row"><span class="dim">anonymity</span><span class="val">${row.anonymity || '&mdash;'}</span></div>
    <div class="modal-row"><span class="dim">latency</span><span class="val">${row.status === 'alive' ? row.latency_ms + 'ms' : '&mdash;'}</span></div>
    <div class="modal-row"><span class="dim">error</span><span class="val">${row.error || '&mdash;'}</span></div>
    <button class="btn btn-solid-accent small" id="modal-close" style="align-self: flex-end; margin-top: 6px;">close</button>
  `;
  document.getElementById('modal-close').addEventListener('click', closeDetails);
  modalOverlay.classList.add('open');
}

function closeDetails() {
  modalOverlay.classList.remove('open');
}

modalOverlay.addEventListener('click', (e) => {
  if (e.target === modalOverlay) closeDetails();
});

searchBox.addEventListener('input', () => {
  searchQuery = searchBox.value.trim().toLowerCase();
  renderRows();
});

protocolSelect.addEventListener('change', () => {
  protocolFilter = protocolSelect.value;
  renderRows();
});

function toCsv(list) {
  const header = 'proxy,status,anonymity,latency_ms\n';
  const body = list
    .map((r) => `${r.proxy},${r.status},${r.anonymity || ''},${r.status === 'alive' ? r.latency_ms : ''}`)
    .join('\n');
  return header + body;
}

async function exportResults() {
  const visible = Array.from(rows.values()).filter(passesFilter).sort(compareRows);
  const csv = toCsv(visible);
  const filename = `export_${Date.now()}.csv`;
  btnExport.disabled = true;
  const original = btnExport.textContent;
  try {
    const path = await invoke('write_export_file', { filename, content: csv });
    btnExport.textContent = 'saved!';
    setTimeout(() => {
      btnExport.textContent = original;
    }, 1500);
    console.log('exported to', path);
  } catch (err) {
    btnExport.textContent = 'error';
    setTimeout(() => {
      btnExport.textContent = original;
    }, 1500);
  } finally {
    btnExport.disabled = false;
  }
}

btnExport.addEventListener('click', exportResults);

function updateStatsAndSidebar() {
  let alive = 0;
  let dead = 0;
  let checking = 0;
  let elite = 0;
  let anon = 0;
  let trans = 0;
  let latencySum = 0;

  for (const row of rows.values()) {
    if (row.status === 'alive') {
      alive++;
      latencySum += row.latency_ms || 0;
      if (row.anonymity === 'elite') elite++;
      else if (row.anonymity === 'anonymous') anon++;
      else if (row.anonymity === 'transparent') trans++;
    } else if (row.status === 'dead') {
      dead++;
    } else {
      checking++;
    }
  }

  const total = rows.size;
  statEls.total.textContent = total;
  statEls.alive.textContent = alive;
  statEls.dead.textContent = dead;
  statEls.checking.textContent = checking;
  statEls.avgMs.textContent = alive > 0 ? Math.round(latencySum / alive) : 0;
  totalCountEl.textContent = total;

  const anonTotal = elite + anon + trans;
  const pct = (n) => (anonTotal > 0 ? Math.round((n / anonTotal) * 100) : 0);
  pctEls.elite.textContent = `${pct(elite)}%`;
  pctEls.anon.textContent = `${pct(anon)}%`;
  pctEls.trans.textContent = `${pct(trans)}%`;
  barEls.elite.style.width = `${pct(elite)}%`;
  barEls.anon.style.width = `${pct(anon)}%`;
  barEls.trans.style.width = `${pct(trans)}%`;
}

function drawSparkline() {
  const w = sparklineCanvas.width = sparklineCanvas.clientWidth;
  const h = sparklineCanvas.height = sparklineCanvas.clientHeight;
  sparklineCtx.clearRect(0, 0, w, h);
  const maxV = Math.max(1, ...sparklineSamples);
  const step = w / (sparklineSamples.length - 1);

  sparklineCtx.strokeStyle = '#5DCAA5';
  sparklineCtx.lineWidth = 1.2;
  sparklineCtx.beginPath();
  sparklineSamples.forEach((v, i) => {
    const x = i * step;
    const y = h - (v / maxV) * h;
    if (i === 0) sparklineCtx.moveTo(x, y);
    else sparklineCtx.lineTo(x, y);
  });
  sparklineCtx.stroke();
}

tabsEl.forEach((tab) => {
  tab.addEventListener('click', () => {
    tabsEl.forEach((t) => t.classList.remove('active'));
    tab.classList.add('active');
    filter = tab.dataset.filter;
    renderRows();
  });
});

document.querySelectorAll('th[data-sort]').forEach((th) => {
  th.addEventListener('click', () => {
    const key = th.dataset.sort;
    if (sortKey === key) {
      sortAsc = !sortAsc;
    } else {
      sortKey = key;
      sortAsc = true;
    }
    renderRows();
  });
});

async function toggleRun() {
  if (running) {
    await invoke('stop_check');
    running = false;
    btnToggleRun.textContent = 'Start';
    btnToggleRun.classList.remove('btn-solid-accent');
    btnToggleRun.classList.add('btn-solid-accent');
  } else {
    const raw = sessionStorage.getItem('nullroute.lastCheckParams');
    if (!raw) {
      window.location.href = 'settings.html';
      return;
    }
    const params = JSON.parse(raw);
    rows.clear();
    renderRows();
    updateStatsAndSidebar();
    await invoke('start_check', params);
    running = true;
    btnToggleRun.textContent = 'Stop';
  }
}

btnToggleRun.addEventListener('click', toggleRun);

listen('check-started', (event) => {
  rows.clear();
  for (const proxy of event.payload) {
    rows.set(proxy, { proxy, status: 'checking', anonymity: '', latency_ms: 0, error: null });
  }
  renderRows();
  updateStatsAndSidebar();
});

listen('proxy-result', (event) => {
  const { proxy, working, anonymity, latency_ms, error } = event.payload;
  rows.set(proxy, {
    proxy,
    status: working ? 'alive' : 'dead',
    anonymity,
    latency_ms,
    error,
  });
  renderRows();
  updateStatsAndSidebar();
});

listen('progress-update', (event) => {
  const { checked, total, checks_per_sec } = event.payload;
  totalExpected = total;
  const pct = total > 0 ? Math.round((checked / total) * 100) : 0;
  progressText.textContent = `${checked} / ${total} · ${pct}%`;
  progressFill.style.width = `${pct}%`;
  checksPerSecEl.textContent = checks_per_sec;

  sparklineSamples.shift();
  sparklineSamples.push(checks_per_sec);
  drawSparkline();

  if (checked >= total && total > 0) {
    running = false;
    btnToggleRun.textContent = 'Start';
  }
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    if (modalOverlay.classList.contains('open')) {
      closeDetails();
    } else {
      window.location.href = 'settings.html';
    }
  }
});

window.addEventListener('resize', drawSparkline);
drawSparkline();
