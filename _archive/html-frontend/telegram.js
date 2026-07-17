const { invoke } = window.__TAURI__.core;

const viewLogin = document.getElementById('view-login');
const viewConnected = document.getElementById('view-connected');
const fieldCode = document.getElementById('field-code');
const fieldPassword = document.getElementById('field-password');
const inputApiId = document.getElementById('input-api-id');
const inputApiHash = document.getElementById('input-api-hash');
const inputPhone = document.getElementById('input-phone');
const inputCode = document.getElementById('input-code');
const inputPassword = document.getElementById('input-password');
const btnLoginAction = document.getElementById('btn-login-action');
const channelRowsEl = document.getElementById('channel-rows');
const inputNewChannel = document.getElementById('input-new-channel');
const btnAddChannel = document.getElementById('btn-add-channel');
const btnFetchMtproto = document.getElementById('btn-fetch-mtproto');
const fetchSummaryEl = document.getElementById('fetch-summary');
const btnLogout = document.getElementById('btn-logout');
const errorMsg = document.getElementById('error-msg');

let loginStage = 'phone'; // phone -> code -> password
let channels = [];

function showError(msg) {
  errorMsg.textContent = msg;
  errorMsg.style.display = msg ? 'block' : 'none';
}

function showConnectedView() {
  viewLogin.style.display = 'none';
  viewConnected.style.display = 'flex';
}

function showLoginView() {
  viewLogin.style.display = 'flex';
  viewConnected.style.display = 'none';
}

function renderChannels() {
  channelRowsEl.innerHTML = channels
    .map(
      (c, i) => `<div class="channel-row">
        <span class="name">${c}</span>
        <div class="remove-btn" data-index="${i}">&times;</div>
      </div>`
    )
    .join('');
  channelRowsEl.querySelectorAll('.remove-btn').forEach((el) => {
    el.addEventListener('click', async () => {
      channels.splice(parseInt(el.dataset.index, 10), 1);
      renderChannels();
      await persistTelegramConfig();
    });
  });
}

async function persistTelegramConfig() {
  const apiId = parseInt(inputApiId.value.trim(), 10);
  await invoke('set_telegram_config', {
    apiId,
    apiHash: inputApiHash.value.trim(),
    channels,
  });
}

async function loadExistingConfig() {
  const cfg = await invoke('load_config');
  if (cfg.telegram) {
    inputApiId.value = cfg.telegram.api_id;
    inputApiHash.value = cfg.telegram.api_hash;
    channels = cfg.telegram.channels || [];
    renderChannels();
  }

  const hasSession = await invoke('telegram_session_status');
  if (hasSession && cfg.telegram) {
    showConnectedView();
  } else {
    showLoginView();
  }
}

async function handleLoginAction() {
  showError('');
  btnLoginAction.disabled = true;
  try {
    if (loginStage === 'phone') {
      const apiId = parseInt(inputApiId.value.trim(), 10);
      const apiHash = inputApiHash.value.trim();
      const phone = inputPhone.value.trim();
      if (!Number.isFinite(apiId) || !apiHash || !phone) {
        showError('заполните api id, api hash и номер телефона');
        return;
      }
      await invoke('telegram_login_start', { apiId, apiHash, phone });
      fieldCode.style.display = 'flex';
      btnLoginAction.textContent = 'verify code';
      loginStage = 'code';
    } else if (loginStage === 'code') {
      const code = inputCode.value.trim();
      if (!code) {
        showError('введите код');
        return;
      }
      const outcome = await invoke('telegram_login_code', { code });
      if (outcome === 'need_password') {
        fieldPassword.style.display = 'flex';
        btnLoginAction.textContent = 'verify password';
        loginStage = 'password';
      } else {
        await persistTelegramConfig();
        showConnectedView();
      }
    } else if (loginStage === 'password') {
      const password = inputPassword.value;
      if (!password) {
        showError('введите пароль');
        return;
      }
      await invoke('telegram_login_password', { password });
      await persistTelegramConfig();
      showConnectedView();
    }
  } catch (err) {
    showError(String(err));
  } finally {
    btnLoginAction.disabled = false;
  }
}

btnLoginAction.addEventListener('click', handleLoginAction);

btnAddChannel.addEventListener('click', async () => {
  const name = inputNewChannel.value.trim().replace(/^@/, '');
  if (!name || channels.includes(name)) return;
  channels.push(name);
  inputNewChannel.value = '';
  renderChannels();
  await persistTelegramConfig();
});

btnFetchMtproto.addEventListener('click', async () => {
  showError('');
  btnFetchMtproto.disabled = true;
  fetchSummaryEl.textContent = 'fetching...';
  try {
    const summary = await invoke('fetch_telegram_proxies');
    fetchSummaryEl.textContent = `fetched ${summary.total_fetched}, unique ${summary.unique}`;
  } catch (err) {
    showError(String(err));
    fetchSummaryEl.textContent = '';
  } finally {
    btnFetchMtproto.disabled = false;
  }
});

btnLogout.addEventListener('click', async () => {
  showError('');
  try {
    await invoke('telegram_logout');
    loginStage = 'phone';
    fieldCode.style.display = 'none';
    fieldPassword.style.display = 'none';
    btnLoginAction.textContent = 'send code';
    inputCode.value = '';
    inputPassword.value = '';
    showLoginView();
  } catch (err) {
    showError(String(err));
  }
});

document.addEventListener('keydown', (e) => {
  const activeIsInput = document.activeElement && document.activeElement.tagName === 'INPUT';
  if ((e.key === 'Escape' || e.key === 's') && !activeIsInput) {
    window.location.href = 'sources.html';
  }
});

loadExistingConfig();
