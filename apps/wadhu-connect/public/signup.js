// Wadhu Connect — client sign-up page (/signup?t=<token>).
//
// A product (Khaynjo, …) asked Connect for this one-time link for one of its
// clients. The page runs Meta's Embedded Signup and posts the result to
// /api/signup/<token>/complete; the token is the only credential and works
// once. Nothing here needs, shows or stores the operator token.
//
// Dev = local, release = production: the server's build mode picks the SDK
// (Meta's, or the local stub in a development build) and which window may
// post the Embedded Signup result.

const params = new URLSearchParams(location.search);
const token = (params.get('t') || '').trim();
// Keep the token out of the address bar (history, screenshots) once read.
if (token) {
  const rest = new URLSearchParams(location.search);
  rest.delete('t');
  const q = rest.toString();
  history.replaceState(null, '', q ? `/signup?${q}` : '/signup');
}

const titleEl = document.getElementById('title');
const ledeEl = document.getElementById('lede');
const stepsEl = document.getElementById('steps');
const launchBtn = document.getElementById('launch');
const readyMsg = document.getElementById('ready-msg');
const resultEl = document.getElementById('result');
const resultTitle = document.getElementById('result-title');
const resultText = document.getElementById('result-text');
const modeBadge = document.getElementById('mode-badge');
const pathLabel = document.getElementById('path-label');
if (pathLabel) pathLabel.textContent = location.host;

let config = null;
let session = null;
let busy = false;

function show(title, text) {
  resultEl.hidden = false;
  resultTitle.textContent = title;
  resultText.textContent = text;
}

function isMetaOrigin(origin) {
  return /^https:\/\/([a-z0-9-]+\.)*facebook\.com$/i.test(String(origin || ''));
}

function trustedSignupOrigin(origin) {
  if (config?.mode === 'development') return origin === location.origin;
  return isMetaOrigin(origin);
}

async function call(path, options) {
  const res = await fetch(path, {
    ...(options || {}),
    headers: { 'Content-Type': 'application/json' },
    referrerPolicy: 'no-referrer',
  });
  const json = await res.json().catch(() => ({}));
  return { ok: res.ok, status: res.status, json };
}

function loadSdk() {
  window.fbAsyncInit = function fbAsyncInit() {
    window.FB.init({
      appId: config.appId,
      autoLogAppEvents: true,
      xfbml: true,
      version: config.graphVersion,
    });
    launchBtn.disabled = false;
    readyMsg.textContent = '';
  };
  if (window.FB) {
    window.fbAsyncInit();
    return;
  }
  const script = document.createElement('script');
  script.async = true;
  script.defer = true;
  script.crossOrigin = 'anonymous';
  script.src = config.sdkUrl;
  script.addEventListener('error', () => {
    readyMsg.textContent = "Could not load Meta's sign-up. Check the connection and reload.";
  });
  document.body.append(script);
}

window.addEventListener('message', (event) => {
  if (!trustedSignupOrigin(event.origin)) return;
  let data = event.data;
  try {
    data = typeof data === 'string' ? JSON.parse(data) : data;
  } catch {
    return;
  }
  if (!data || data.type !== 'WA_EMBEDDED_SIGNUP') return;
  if (data.event === 'CANCEL') {
    show('Not connected yet', 'Meta\'s window was closed before the end. Press Connect WhatsApp to try again.');
    return;
  }
  if (data.event === 'ERROR') {
    show('Meta reported a problem', String(data.data?.error_message || 'Try again in a moment.'));
    return;
  }
  session = data;
});

async function complete(code) {
  busy = true;
  launchBtn.disabled = true;
  show('Connecting…', 'Setting up your number. This takes a few seconds; keep this page open.');
  const { ok, json } = await call(`/api/signup/${encodeURIComponent(token)}/complete`, {
    method: 'POST',
    body: JSON.stringify({
      code,
      phoneNumberId: session?.data?.phone_number_id,
      wabaId: session?.data?.waba_id,
      businessId: session?.data?.business_id,
      finishEvent: session?.event,
    }),
  });
  busy = false;
  if (ok && json.connected) {
    stepsEl.hidden = true;
    const name = json.verified_name ? ` as ${json.verified_name}` : '';
    show(
      'WhatsApp connected',
      `Your number is connected${name}. You can close this page and go back to ${json.product || 'the app'}.`,
    );
    return;
  }
  if (ok) {
    stepsEl.hidden = true;
    show(
      'Almost there',
      `Meta accepted the sign-up, but the number is not ready yet. Go back to ${json.product || 'the app'}; it shows when the number is ready.`,
    );
    return;
  }
  // A used or expired link cannot work again; anything else may be retried.
  launchBtn.disabled = json.error === 'used' || json.error === 'expired';
  show('Not connected', json.message || 'Something went wrong. Try again.');
}

launchBtn.addEventListener('click', () => {
  if (busy || !config?.configId || !window.FB) return;
  resultEl.hidden = true;
  session = null;
  window.FB.login(
    (response) => {
      const code = response?.authResponse?.code;
      if (code) {
        complete(code);
      } else if (resultEl.hidden) {
        show('Not connected yet', 'Meta\'s window was closed before the end. Press Connect WhatsApp to try again.');
      }
    },
    {
      config_id: config.configId,
      response_type: 'code',
      override_default_response_type: true,
      extras: { setup: {}, sessionInfoVersion: '3' },
    },
  );
});

async function init() {
  if (!token) {
    ledeEl.textContent = 'This page needs the link from your app. Open WhatsApp settings in the app and press Connect again.';
    return;
  }
  const { ok, json } = await call(`/api/signup/${encodeURIComponent(token)}`);
  if (!ok) {
    ledeEl.textContent = json.message || 'This link does not work. Ask for a new one from the app.';
    return;
  }
  config = json;
  if (json.mode === 'development' && modeBadge) {
    modeBadge.hidden = false;
    modeBadge.textContent = 'DEV · fake Meta (local only)';
  }
  const who = json.label ? ` for ${json.label}` : '';
  titleEl.textContent = `Connect WhatsApp${who}`;
  ledeEl.textContent = `${json.product} sends bills and updates to your customers from your own WhatsApp Business number, through Wadhu Connect.`;
  for (const el of document.querySelectorAll('.product-name')) el.textContent = json.product;
  stepsEl.hidden = false;
  if (!json.ready) {
    readyMsg.textContent = 'Connect is not set up yet. Try again later.';
    return;
  }
  readyMsg.textContent = "Loading Meta's sign-up…";
  loadSdk();
}

init().catch(() => {
  ledeEl.textContent = 'Could not reach Wadhu Connect. Check the connection and reload.';
});
