// Wadhu Connect onboard page.
//
// Dev = local, release = production (docs/DEV.md): the server's build mode
// (/api/config `mode`) picks the SDK (`sdkUrl`: Meta's in production, the local
// stub /dev/fb-sdk-stub.js in development) and which window may post the
// Embedded Signup result; the page's own host picks the wadhu.com links (a
// loopback or private-network page links the local site preview on :8020).

const statusEl = document.getElementById('status');
const logEl = document.getElementById('log');
const readyMsg = document.getElementById('ready-msg');
const launchBtn = document.getElementById('launch');
const refreshBtn = document.getElementById('refresh');
const sendForm = document.getElementById('send-form');
const sendResult = document.getElementById('send-result');
const templateSelect = document.getElementById('template-select');
const sendTemplateBtn = document.getElementById('send-template');
const createTemplateBtn = document.getElementById('create-template');
const pathLabel = document.getElementById('path-label');
const modeBadge = document.getElementById('mode-badge');
const opsTokenInput = document.getElementById('ops-token');
const opsTokenSave = document.getElementById('ops-token-save');
const opsTokenClear = document.getElementById('ops-token-clear');
const opsTokenMsg = document.getElementById('ops-token-msg');

/** Local wadhu.com preview (sites/wadhu/scripts/preview-web.sh) on the page's host. */
const LOCAL_SITE_PORT = 8020;
const OPS_TOKEN_KEY = 'wadhuConnectOpsToken';

let config = null;
let lastSession = null;

function opsToken() {
  try {
    return (sessionStorage.getItem(OPS_TOKEN_KEY) || '').trim();
  } catch {
    return '';
  }
}

function setOpsToken(value) {
  const v = (value || '').trim();
  try {
    if (v) sessionStorage.setItem(OPS_TOKEN_KEY, v);
    else sessionStorage.removeItem(OPS_TOKEN_KEY);
  } catch {
    // private mode / blocked storage — still use in-memory for this page load
  }
  if (opsTokenInput && document.activeElement !== opsTokenInput) {
    opsTokenInput.value = v ? '••••••••' : '';
  }
  if (opsTokenMsg) {
    opsTokenMsg.textContent = v
      ? 'Token set for this browser session. Status / send / onboard will send it as X-Wadhu-Ops-Token.'
      : 'No token in this session. Protected API calls return 401 until you paste one.';
  }
}

/** Never paint phone numbers or tokens into the on-page dumps. */
function redact(value) {
  const json = JSON.parse(JSON.stringify(value ?? null));
  const phoneKeys = new Set([
    'displayPhoneNumber',
    'phoneE164',
    'phone_number',
    'phoneNumber',
    'to',
    'wa_id',
    'recipient',
  ]);
  const secretKeys = new Set([
    'businessToken',
    'accessToken',
    'token',
    'code',
    'appSecret',
  ]);
  const walk = (node) => {
    if (!node || typeof node !== 'object') return;
    if (Array.isArray(node)) {
      node.forEach(walk);
      return;
    }
    for (const [k, v] of Object.entries(node)) {
      if (phoneKeys.has(k) && v != null && v !== '') {
        node[k] = '[redacted]';
      } else if (secretKeys.has(k) && v != null && v !== '') {
        node[k] = '[redacted]';
      } else if (typeof v === 'string' && /^\+?\d{8,15}$/.test(v.replace(/[\s-]/g, ''))) {
        node[k] = '[redacted]';
      } else {
        walk(v);
      }
    }
  };
  walk(json);
  return json;
}

function showStatus(value) {
  statusEl.textContent = JSON.stringify(redact(value), null, 2);
}

function log(label, value) {
  const line = `[${new Date().toISOString()}] ${label}\n${
    typeof value === 'string' ? value : JSON.stringify(redact(value), null, 2)
  }\n\n`;
  logEl.textContent = line + logEl.textContent;
}

/**
 * True for a loopback or private-network host name. The same rule as
 * isLocalHost in sites/_shared/client/dev-mode.js — keep the two in step.
 */
function isLocalHost(host) {
  const h = String(host || '').toLowerCase().replace(/^\[|\]$/g, '');
  if (h === 'localhost' || h.endsWith('.localhost')) return true;
  if (h === '::1') return true;
  if (/^127\.\d{1,3}\.\d{1,3}\.\d{1,3}$/.test(h)) return true;
  if (/^10\.\d{1,3}\.\d{1,3}\.\d{1,3}$/.test(h)) return true;
  if (/^192\.168\.\d{1,3}\.\d{1,3}$/.test(h)) return true;
  const m = /^172\.(\d{1,3})\.\d{1,3}\.\d{1,3}$/.exec(h);
  if (m) {
    const second = Number(m[1]);
    return second >= 16 && second <= 31;
  }
  return false;
}

/** This page's host for a URL on the same machine ("" on a production page). */
function localPageHost() {
  const h = String(location.hostname || '');
  if (!isLocalHost(h)) return '';
  const bare = h.replace(/^\[|\]$/g, '');
  return bare.includes(':') ? `[${bare}]` : bare;
}

/** Meta's windows (the Embedded Signup popup): facebook.com and its subdomains, https only. */
function isMetaOrigin(origin) {
  return /^https:\/\/([a-z0-9-]+\.)*facebook\.com$/i.test(String(origin || ''));
}

/** A local page links the local site preview and this local Connect, never production. */
function setLocalLinks() {
  const host = localPageHost();
  if (!host) return;
  const site = `http://${host}:${LOCAL_SITE_PORT}/`;
  for (const id of ['back-wadhu', 'footer-wadhu']) {
    const a = document.getElementById(id);
    if (a) a.href = site;
  }
  const footerWadhu = document.getElementById('footer-wadhu');
  if (footerWadhu) footerWadhu.textContent = `${host}:${LOCAL_SITE_PORT} (local wadhu.com)`;
  const footerConnect = document.getElementById('footer-connect');
  if (footerConnect) {
    footerConnect.href = `${location.origin}/onboard`;
    footerConnect.textContent = `${location.host} (local Connect)`;
  }
}

function setPathLabel() {
  if (!pathLabel) return;
  const host = location.host;
  const path = location.pathname === '/' ? '/onboard' : location.pathname;
  pathLabel.textContent = `${host}${path}`;
  // Keep the address bar on /onboard when opened at /
  if (location.pathname === '/' || location.pathname === '') {
    history.replaceState(null, '', '/onboard');
    pathLabel.textContent = `${host}/onboard`;
  }
  setLocalLinks();
}

/** Development build: say so on the page and drop the production-number hints. */
function showMode(json) {
  if (json.mode !== 'development') return;
  if (modeBadge) {
    modeBadge.hidden = false;
    modeBadge.textContent = 'DEV · fake Meta (local only)';
  }
  const onboardHint = document.getElementById('onboard-hint');
  if (onboardHint) {
    onboardHint.textContent =
      'Development build: Launch runs a local stub of Embedded Signup (no Meta popup), ' +
      'and every Graph call goes to the local fake Graph. Nothing reaches Meta.';
  }
  const sendHint = document.getElementById('send-hint');
  if (sendHint) {
    sendHint.textContent =
      'Development build: sends go to the fake Graph and reach nobody. Use a test ' +
      'number such as 15555550199.';
  }
}

/** Load the SDK the server names (Meta's or the development stub) once FB.init is ready. */
function loadSdk(json) {
  if (!json.sdkUrl) return;
  window.fbAsyncInit = function fbAsyncInit() {
    window.FB.init({
      appId: json.appId,
      autoLogAppEvents: true,
      xfbml: true,
      version: json.graphVersion,
    });
    launchBtn.disabled = false;
  };
  if (window.FB) {
    window.fbAsyncInit();
    return;
  }
  const script = document.createElement('script');
  script.async = true;
  script.defer = true;
  script.crossOrigin = 'anonymous';
  script.src = json.sdkUrl;
  script.addEventListener('error', () => {
    readyMsg.textContent = 'Could not load the Embedded Signup SDK. Reload to try again.';
  });
  document.body.append(script);
}

async function api(path, options) {
  const headers = {
    'Content-Type': 'application/json',
    ...((options && options.headers) || {}),
  };
  // /api/config stays public. Everything else under /api and /v1/messages needs the ops token.
  const needsOps =
    path !== '/api/config' &&
    (path.startsWith('/api/') || path === '/v1/messages');
  const token = opsToken();
  if (needsOps && token) {
    headers['X-Wadhu-Ops-Token'] = token;
  }
  const { headers: _ignore, ...rest } = options || {};
  const res = await fetch(path, {
    ...rest,
    headers,
  });
  const json = await res.json().catch(() => ({}));
  if (res.status === 401 && needsOps && opsTokenMsg) {
    opsTokenMsg.textContent =
      'Unauthorized (401). Paste the current WEBHOOK_VERIFY_TOKEN and click Use for this session.';
  }
  return { ok: res.ok, status: res.status, json };
}

async function refreshStatus() {
  const { json } = await api('/api/status');
  showStatus(json);
}

async function init() {
  setPathLabel();
  document.title = 'Wadhu Connect · Onboard';

  // Restore ops token from sessionStorage (value not painted back into the input).
  const existing = opsToken();
  setOpsToken(existing);
  if (opsTokenInput && existing) {
    opsTokenInput.placeholder = 'Token set for this session (paste to replace)';
  }
  opsTokenSave?.addEventListener('click', async () => {
    setOpsToken(opsTokenInput?.value || '');
    if (opsTokenInput) opsTokenInput.value = '';
    await refreshStatus();
    loadTemplates().catch(() => {});
  });
  opsTokenClear?.addEventListener('click', async () => {
    setOpsToken('');
    if (opsTokenInput) {
      opsTokenInput.value = '';
      opsTokenInput.placeholder = 'Paste verify token';
    }
    showStatus({ ok: false, error: 'ops token cleared' });
  });

  const { json } = await api('/api/config');
  config = json;
  showStatus(json);
  showMode(json);

  if (!json.ready) {
    const where = json.mode === 'development' ? '.env.development' : 'the server env';
    readyMsg.textContent = `Server needs ${(json.missing || []).join(', ')} in ${where} before launch.`;
    launchBtn.disabled = true;
    return;
  }

  const coexistence =
    new URLSearchParams(location.search).get('coexistence') === '1';
  if (json.mode === 'development') {
    readyMsg.textContent = coexistence
      ? 'Ready (development). Launch runs the local stub of coexistence Embedded Signup.'
      : 'Ready (development). Launch runs the local stub of Embedded Signup against the fake Graph.';
  } else {
    readyMsg.textContent = coexistence
      ? 'Ready. Launch opens coexistence Embedded Signup (WhatsApp Business app number).'
      : 'Ready. Launch opens Cloud API Embedded Signup. Use business number +91 75740 67702 — not the personal WhatsApp Business app number.';
  }
  config.coexistenceEnabled = coexistence;
  // Enabled by fbAsyncInit once the SDK is up.
  launchBtn.disabled = true;
  loadTemplates().catch((err) => {
    sendResult.textContent = String(err);
  });
  loadSdk(json);
}

/** Production: only Meta's popup. Development: the stub posts from this page's own origin. */
function trustedSignupOrigin(origin) {
  if (config?.mode === 'development') return origin === location.origin;
  return isMetaOrigin(origin);
}

window.addEventListener('message', async (event) => {
  if (!trustedSignupOrigin(event.origin)) return;
  let data = event.data;
  try {
    data = typeof data === 'string' ? JSON.parse(data) : data;
  } catch {
    // keep raw
  }
  if (!data || data.type !== 'WA_EMBEDDED_SIGNUP') return;

  lastSession = data;
  log('WA_EMBEDDED_SIGNUP session', data);
  await api('/api/session', { method: 'POST', body: JSON.stringify(data) });
  await refreshStatus();
});

async function completeOnboarding(code) {
  const payload = {
    code,
    phoneNumberId: lastSession?.data?.phone_number_id,
    wabaId: lastSession?.data?.waba_id,
    businessId: lastSession?.data?.business_id,
    finishEvent: lastSession?.event,
  };
  log('Exchanging code (server-side)', {
    ...payload,
    code: '[redacted]',
    codeLength: code?.length,
  });
  const { ok, json } = await api('/api/complete', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
  log(ok ? 'Onboarding complete' : 'Onboarding failed', json);
  await refreshStatus();
}

function launchWhatsAppSignup() {
  if (!config?.configId) return;
  if (!window.FB) {
    log('Embedded Signup SDK not loaded yet', { sdkUrl: config?.sdkUrl });
    return;
  }
  window.FB.login(
    (response) => {
      if (response?.authResponse?.code) {
        log('FB.login authResponse received', { hasCode: true });
        completeOnboarding(response.authResponse.code);
      } else {
        log('FB.login without code', {
          status: response?.status,
          hasAuthResponse: Boolean(response?.authResponse),
        });
      }
    },
    {
      config_id: config.configId,
      response_type: 'code',
      override_default_response_type: true,
      extras: (() => {
        const extras = {
          setup: {},
          sessionInfoVersion: '3',
        };
        // Only when ?coexistence=1 — Meta #3441107 until Tech Provider clears biz-app numbers.
        if (config?.coexistenceEnabled) {
          extras.featureType = 'whatsapp_business_app_onboarding';
        }
        return extras;
      })(),
    },
  );
}

launchBtn.addEventListener('click', launchWhatsAppSignup);
refreshBtn.addEventListener('click', refreshStatus);

function recipientDigits() {
  const fd = new FormData(sendForm);
  return String(fd.get('to') || '').replace(/\D/g, '');
}

async function loadTemplates() {
  const { json } = await api('/api/templates');
  const rows = Array.isArray(json.templates) ? json.templates : [];
  const approved = rows.filter((row) => row.status === 'APPROVED');
  templateSelect.replaceChildren();
  if (!json.ok) {
    const option = document.createElement('option');
    option.value = '';
    option.textContent = 'Could not load templates';
    templateSelect.append(option);
    sendResult.textContent = JSON.stringify(redact(json), null, 2);
    return;
  }
  if (approved.length === 0) {
    const option = document.createElement('option');
    option.value = '';
    option.textContent = 'No approved template on this WhatsApp account';
    templateSelect.append(option);
    return;
  }
  for (const row of approved) {
    const option = document.createElement('option');
    const language = typeof row.language === 'string' ? row.language : 'en_US';
    option.value = row.name;
    option.dataset.language = language;
    option.textContent = `${row.name} (${language})`;
    templateSelect.append(option);
  }
}

createTemplateBtn.addEventListener('click', async () => {
  createTemplateBtn.disabled = true;
  const { json } = await api('/api/templates', { method: 'POST', body: '{}' });
  sendResult.textContent = JSON.stringify(redact(json), null, 2);
  await loadTemplates();
  createTemplateBtn.disabled = false;
});

sendTemplateBtn.addEventListener('click', async () => {
  const selected = templateSelect.selectedOptions[0];
  const template = selected?.value || '';
  if (!template) {
    sendResult.textContent = 'No approved template to send.';
    return;
  }
  const body = {
    to: recipientDigits(),
    template,
    language: selected.dataset.language || 'en_US',
  };
  const { json } = await api('/api/send-test', {
    method: 'POST',
    body: JSON.stringify(body),
  });
  sendResult.textContent = JSON.stringify(redact(json), null, 2);
});

sendForm.addEventListener('submit', async (e) => {
  e.preventDefault();
  const fd = new FormData(sendForm);
  const body = {
    to: recipientDigits(),
    text: String(fd.get('text') || ''),
  };
  const { json } = await api('/api/send-test', {
    method: 'POST',
    body: JSON.stringify(body),
  });
  sendResult.textContent = JSON.stringify(redact(json), null, 2);
});

init().catch((err) => {
  statusEl.textContent = String(err);
});
