const { invoke } = window.__TAURI__.core;

const fields = {
  input: document.getElementById('field-input'),
  concurrency: document.getElementById('field-concurrency'),
  timeout: document.getElementById('field-timeout'),
};
const inputs = {
  file: document.getElementById('input-file'),
  concurrency: document.getElementById('input-concurrency'),
  timeout: document.getElementById('input-timeout'),
};
const btnStart = document.getElementById('btn-start');
const errorMsg = document.getElementById('error-msg');
const judgeEndpointsEl = document.getElementById('judge-endpoints');

// Must match the URLs in engine/judge.rs's default_judges() — arbitrary
// URLs aren't supported since each built-in has its own response parser.
const KNOWN_JUDGES = [
  { url: 'http://httpbin.org/get', label: 'httpbin.org' },
  { url: 'https://postman-echo.com/get', label: 'postman-echo.com' },
  { url: 'https://api.ipify.org?format=json', label: 'api.ipify.org' },
];

let judgeConfig = null;

function renderJudgeEndpoints() {
  const enabled = new Set(judgeConfig.judge_endpoints);
  judgeEndpointsEl.innerHTML = KNOWN_JUDGES.map(
    (j) => `
    <div style="display:flex; align-items:center; gap:8px; font-size:12px;">
      <div class="checkbox ${enabled.has(j.url) ? 'checked' : ''}" data-url="${j.url}">${enabled.has(j.url) ? '✓' : ''}</div>
      <span>${j.label}</span>
    </div>`
  ).join('');

  judgeEndpointsEl.querySelectorAll('.checkbox').forEach((el) => {
    el.addEventListener('click', async () => {
      const url = el.dataset.url;
      const set = new Set(judgeConfig.judge_endpoints);
      if (set.has(url)) set.delete(url);
      else set.add(url);
      judgeConfig.judge_endpoints = KNOWN_JUDGES.map((j) => j.url).filter((u) => set.has(u));
      renderJudgeEndpoints();
      try {
        await invoke('set_judge_endpoints', { enabledUrls: judgeConfig.judge_endpoints });
      } catch (err) {
        showError(String(err));
      }
    });
  });
}

async function loadJudgeConfig() {
  judgeConfig = await invoke('load_config');
  renderJudgeEndpoints();
}

function showError(msg) {
  errorMsg.textContent = msg;
  errorMsg.style.display = msg ? 'block' : 'none';
}

function parseDurationToSecs(text) {
  // Accepts forms like "8s", "500ms", "2m" — mirrors Go's time.ParseDuration
  // closely enough for the values this field realistically holds.
  const trimmed = text.trim().toLowerCase();
  const match = trimmed.match(/^(\d+(?:\.\d+)?)(ms|s|m|h)$/);
  if (!match) return null;
  const value = parseFloat(match[1]);
  const unit = match[2];
  const multipliers = { ms: 0.001, s: 1, m: 60, h: 3600 };
  return value * multipliers[unit];
}

async function startCheck() {
  showError('');

  const concurrency = parseInt(inputs.concurrency.value.trim(), 10);
  if (!Number.isFinite(concurrency) || concurrency < 1) {
    showError('concurrency должен быть положительным целым числом');
    return;
  }

  const timeoutSecs = parseDurationToSecs(inputs.timeout.value);
  if (timeoutSecs === null || timeoutSecs <= 0) {
    showError('timeout должен быть длительностью вида 8s или 500ms');
    return;
  }

  const file = inputs.file.value.trim();
  if (!file) {
    showError('укажите файл со списком прокси');
    return;
  }

  btnStart.disabled = true;
  try {
    const timeoutSecsInt = Math.max(1, Math.round(timeoutSecs));
    await invoke('start_check', {
      file,
      concurrency,
      timeoutSecs: timeoutSecsInt,
    });
    // Remembered so the results screen's Start/Stop button can restart a
    // check without navigating back here.
    sessionStorage.setItem(
      'nullroute.lastCheckParams',
      JSON.stringify({ file, concurrency, timeoutSecs: timeoutSecsInt })
    );
    window.location.href = 'results.html';
  } catch (err) {
    showError(String(err));
    btnStart.disabled = false;
  }
}

btnStart.addEventListener('click', startCheck);

for (const input of Object.values(inputs)) {
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') startCheck();
  });
}

document.addEventListener('keydown', (e) => {
  const activeIsInput = document.activeElement && document.activeElement.tagName === 'INPUT';
  if (e.key === 's' && !activeIsInput) {
    window.location.href = 'sources.html';
  } else if (e.key === 'h' && !activeIsInput) {
    window.location.href = 'history.html';
  }
});

inputs.file.focus();
loadJudgeConfig();
