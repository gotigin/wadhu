# Allowed usage — App Review status

## Result (current)

Meta App Review for Wadhu Connect closed after the 2026-11-16 submission
(~20 days). The app is **Published**. WhatsApp Tech Provider Advanced Access
needed for Connect messaging is **approved**.

Receipt of submission:
[`assets/app-review/Meta_App_Review_Submitted_2026-11-16.pdf`](../assets/app-review/Meta_App_Review_Submitted_2026-11-16.pdf).

| Permission | In submission | Result |
| --- | --- | --- |
| `whatsapp_business_messaging` | Yes | **Approved** |
| `whatsapp_business_management` | Yes | **Approved** |
| `public_profile` | Yes | **Approved** |
| `email` | Yes | **Approved** |
| `pages_show_list` | Yes | **Not approved** — not required for Connect send/receive/ES |
| `business_management` | No (deferred) | Still out of scope |
| `pages_read_engagement` | No (deferred) | Still out of scope |

Do **not** click **Request again** for `pages_show_list` unless a product
gains a live Page-list screen. Messaging, Embedded Signup, webhooks, and
templates do not need it. Login for Business configuration should leave
unapproved permissions at standard access only (Meta asks those only of
people with an app role).

Why BM / Pages engagement were omitted from the submission:
[`APP_REVIEW_ANSWERS.md`](APP_REVIEW_ANSWERS.md) § Deferred.

## Optional follow-up (only if a product needs it)

1. Add `business_management` + `pages_read_engagement` only if product needs
   portfolio/Page Graph beyond Embedded Signup session fields.
2. New Allowed usage + videos + App Review for those two alone.
3. Do **not** block Khaynjo / Moklanjo / Tabiyat / Kirano WhatsApp work on
   those two. See [`INTEGRATOR.md`](INTEGRATOR.md).

## Historical notes (WhatsApp testing)

WhatsApp Try-it-out path (for messaging) used Cloud API `+91 75740 67702`,
never the personal WhatsApp Business app number.

Connect can still run Graph probes after ES via
`POST /api/ops/graph-precheck` (`X-Wadhu-Ops-Token`) when a connection token
exists — useful for a future BM/Pages follow-up, not required for messaging.
