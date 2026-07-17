const { invoke } = window.__TAURI__.core;

const historyBody = document.getElementById('history-body');
const btnClear = document.getElementById('btn-clear');

function formatWhen(ts) {
  const d = new Date(ts * 1000);
  return d.toLocaleString();
}

function renderRows(entries) {
  historyBody.innerHTML = entries
    .map(
      (e) => `<tr>
        <td>${formatWhen(e.timestamp)}</td>
        <td>${e.file}</td>
        <td>${e.total}</td>
        <td style="color: var(--accent);">${e.alive}</td>
        <td class="dim">${e.dead}</td>
        <td>${e.avg_latency_ms}</td>
        <td>${e.concurrency}</td>
      </tr>`
    )
    .join('');
}

async function loadHistory() {
  const entries = await invoke('load_history');
  renderRows(entries);
}

btnClear.addEventListener('click', async () => {
  await invoke('clear_history');
  await loadHistory();
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' || e.key === 'h') {
    window.location.href = 'settings.html';
  }
});

loadHistory();
