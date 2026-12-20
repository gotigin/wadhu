// Wadhu Connect — DEVELOPMENT stand-in for Meta's JS SDK (Embedded Signup).
//
// A development build serves this file at /dev/fb-sdk-stub.js and names it as
// `sdkUrl` in /api/config; a production build answers 404 there and the page
// loads Meta's SDK instead (src/config.rs). Nothing here talks to Meta.
//
// FB.login() plays the Embedded Signup popup: it posts the WA_EMBEDDED_SIGNUP
// message from this page's own origin (app.js accepts that origin only in a
// development build), then calls back with a fake authorization code that the
// fake Graph (wadhu-connect-fake-graph) exchanges for a fake business token.
//
// Outcome by query string: /onboard (finish) · /onboard?devstub=cancel ·
// /onboard?devstub=error. ?coexistence=1 posts the coexistence finish event.
// ?devphone=<id> finishes with that fake phone number id (the client sign-up page).
(() => {
  'use strict';

  // Fake ids; the fake Graph accepts them (no real WABA, number or business).
  const FAKE_SESSION = Object.freeze({
    phone_number_id: 'dev-phone-200',
    waba_id: 'dev-waba-100',
    business_id: 'dev-business-300',
  });

  let initOptions = null;

  /** ?devphone=<id> picks another fake number (several clients in one dev run). */
  function devSession() {
    const phone = new URLSearchParams(window.location.search).get('devphone');
    return phone && /^[A-Za-z0-9-]{1,40}$/.test(phone)
      ? { ...FAKE_SESSION, phone_number_id: phone }
      : { ...FAKE_SESSION };
  }

  function post(message) {
    window.postMessage(JSON.stringify(message), window.location.origin);
  }

  function fakeCode() {
    const rnd = Math.random().toString(36).slice(2, 10);
    return `dev-fake-code-${Date.now().toString(36)}-${rnd}`;
  }

  const FB = {
    /** Marker for tests and for anyone reading window.FB in the console. */
    __wadhuDevStub: true,

    init(options) {
      initOptions = { ...(options || {}) };
      console.info('[dev FB stub] FB.init', {
        appId: initOptions.appId,
        version: initOptions.version,
      });
    },

    getLoginStatus(callback) {
      callback({ status: 'unknown', authResponse: null });
    },

    login(callback, options) {
      if (!initOptions) console.warn('[dev FB stub] FB.login called before FB.init');
      const outcome = new URLSearchParams(window.location.search).get('devstub') || 'finish';
      const coexistence = options?.extras?.featureType === 'whatsapp_business_app_onboarding';
      console.info('[dev FB stub] FB.login', {
        config_id: options?.config_id,
        response_type: options?.response_type,
        sessionInfoVersion: options?.extras?.sessionInfoVersion,
        coexistence,
        outcome,
      });

      // The real popup takes a while; keep the order Meta uses: message first, then callback.
      setTimeout(() => {
        if (outcome === 'cancel') {
          post({
            type: 'WA_EMBEDDED_SIGNUP',
            event: 'CANCEL',
            data: { current_step: 'PHONE_NUMBER_SETUP' },
            version: '3',
          });
          setTimeout(() => callback({ status: 'unknown', authResponse: null }), 250);
          return;
        }
        if (outcome === 'error') {
          post({
            type: 'WA_EMBEDDED_SIGNUP',
            event: 'ERROR',
            data: { error_message: 'Dev stub: simulated Embedded Signup error', error_id: 'dev-0' },
            version: '3',
          });
          setTimeout(() => callback({ status: 'unknown', authResponse: null }), 250);
          return;
        }
        post({
          type: 'WA_EMBEDDED_SIGNUP',
          event: coexistence ? 'FINISH_WHATSAPP_BUSINESS_APP_ONBOARDING' : 'FINISH',
          data: devSession(),
          version: '3',
        });
        setTimeout(
          () =>
            callback({
              status: 'connected',
              authResponse: {
                code: fakeCode(),
                userID: 'dev-user-500',
                expiresIn: 0,
                graphDomain: 'facebook',
              },
            }),
          250,
        );
      }, 300);
    },

    logout(callback) {
      if (typeof callback === 'function') callback({ status: 'unknown' });
    },
  };

  window.FB = FB;
  console.info('[dev FB stub] loaded: Embedded Signup is simulated locally (development build)');
  if (typeof window.fbAsyncInit === 'function') window.fbAsyncInit();
})();
