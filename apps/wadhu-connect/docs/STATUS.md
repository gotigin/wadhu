# Wadhu Connect — status

| | |
| --- | --- |
| Product | **Wadhu Connect** (under brand **Wadhu**) |
| Folder | `apps/wadhu-connect` only |
| Company | GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED |
| Trademark | Gotigin |
| Brand site | https://wadhu.com |
| Privacy | https://wadhu.com/privacy ← `docs/legal/PRIVACY.md` |
| Data deletion | https://wadhu.com/data-deletion |
| Cancellation | https://wadhu.com/cancellation |
| Connect host | https://connect.wadhu.com |
| Local | `cargo wadhu-connect-dev` → `:3847` |
| Naming | [`docs/BRAND.md`](../../../docs/BRAND.md) |
| **Brand / Kumkaj integration** | [`INTEGRATOR.md`](INTEGRATOR.md) ← start here for product agents |

### Operator contacts (do not mix)

| Role | Value |
| --- | --- |
| Support (public) | support@gotigin.com |
| Director — official | mearaj@gmail.com |
| Director — personal | mearajbhagad@gmail.com |
| Personal mobile | +91 99677 17702 |
| **Business mobile (WABA / Cloud API)** | **+91 75740 67702** |

There is **no** `apps/gotigin-connect`. Meta display name must be **Wadhu Connect**.

## Integration picture (summary)

- **Four products** (Khaynjo, Moklanjo, Tabiyat, Kirano): each **product server**
  sends WhatsApp for **paying clients** who connected a valid number; messages
  go to **that client’s** end customers as **that client’s** WhatsApp identity.
- **Gotigin** may separately message those businesses from **+91 75740 67702**.
- Connect is the shared Cloud API pipe over HTTP. Full rules:
  [`INTEGRATOR.md`](INTEGRATOR.md).

## Runtime today

| Item | State |
| --- | --- |
| Host `connect.wadhu.com` | Live (`/v1/health` ready) |
| Gotigin Cloud API connection | Connected (`platform_type=CLOUD_API`, phone id `1436067426258883`, WABA `1592532032562448`) |
| `connection.json` | Gotigin's own operator slot only; `/onboard` needs the ops token |
| Per-client slots, product keys, `/signup` link, send/media/templates, event relay | **Built 2026-12-20, not deployed yet** — [`INTEGRATOR.md`](INTEGRATOR.md) § Client API |
| Deploy step for the client API | Owner: add `CONNECT_PRODUCT_KEYS=khaynjo=<random 32+ chars>` to `.env`, run `scripts/deploy-cloudrun.sh` (now one instance) |

## Meta checklist (operator)

1. App settings → Basic: display name **Wadhu Connect**; Site URL → `https://wadhu.com`
2. Privacy → `https://wadhu.com/privacy`; data deletion → `https://wadhu.com/data-deletion`;
   cancellation (if asked) → `https://wadhu.com/cancellation`
3. Webhook → `https://connect.wadhu.com/webhook` (verify token from `.env` / Secret Manager)
4. **Facebook Login for Business → Settings** (no ngrok):
   - Valid OAuth Redirect URIs → `https://connect.wadhu.com/onboard`
   - Deauthorize callback URL → `https://connect.wadhu.com/deauthorize`
   - Data Deletion Request URL → `https://wadhu.com/data-deletion`
   - Login with JavaScript SDK → Yes; Allowed Domains → `connect.wadhu.com`
5. Cloud Run: `DATA_DIR=/data` on `gs://wadhu-ac8dc-connect-data` (survives redeploy).
   Current WABA `1592532032562448`, phone `1436067426258883`, Page `1233972929807232`.
   Default ES is Cloud API (not coexistence). Coexistence: `?coexistence=1` after Tech Provider clears #3441107.
6. Allowed usage / App Review detail:
   [`ALLOWED_USAGE_CHECKLIST.md`](ALLOWED_USAGE_CHECKLIST.md),
   [`APP_REVIEW_ANSWERS.md`](APP_REVIEW_ANSWERS.md),
   [`DATA_HANDLING_AND_REVIEWER.md`](DATA_HANDLING_AND_REVIEWER.md)
7. **App Review result (live):** Tech Provider WhatsApp permissions **approved**;
   app **Published**. Submitted 2026-11-16
   ([PDF](../assets/app-review/Meta_App_Review_Submitted_2026-11-16.pdf));
   decision after ~20 days. Approved:
   `whatsapp_business_messaging`, `whatsapp_business_management`,
   `public_profile`, `email`. **Not** approved: `pages_show_list` (not needed
   for Connect messaging — do not re-request without a Page-list UI).
   Deferred / never required for current pipe: `business_management`,
   `pages_read_engagement` — see [`APP_REVIEW_ANSWERS.md`](APP_REVIEW_ANSWERS.md) § Deferred.

## Docs in this folder

| File | Role |
| --- | --- |
| `INTEGRATOR.md` | **Kumkaj / brand-product agents** — intended use, Meta status, gaps |
| `DEPLOY.md` | Hosting connect.wadhu.com |
| `DATA_HANDLING_AND_REVIEWER.md` | Meta form paste |
| `APP_REVIEW_*.md` | Permission text + video notes |
| `ALLOWED_USAGE_CHECKLIST.md` | Permission approval table |
| `PRIVACY.md` / `TERMS.md` | Pointers → `docs/legal/` |
