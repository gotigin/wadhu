# Integrating Wadhu Connect (Kumkaj / brand products)

**Audience:** agents and developers wiring Khaynjo, Moklanjo, Tabiyat, or
Kirano (or any Gotigin brand product) to WhatsApp via Wadhu Connect.

**Host:** https://connect.wadhu.com  
**Wadhu status:** [`STATUS.md`](STATUS.md) · Meta permissions: [`ALLOWED_USAGE_CHECKLIST.md`](ALLOWED_USAGE_CHECKLIST.md)

Related doctrine:

- [`IDENTITY_AND_MONETIZATION_ALIGNMENT.md`](../../../docs/IDENTITY_AND_MONETIZATION_ALIGNMENT.md) — cloud vs free LAN/BT SMS
- [`LOCAL_SMS.md`](../../../docs/LOCAL_SMS.md) — SMS is a separate channel; Connect is WhatsApp only
- [`WADHU_VISION_AND_PRINCIPLES.md`](../../../docs/WADHU_VISION_AND_PRINCIPLES.md) §3 — product apps never depend on the Connect crate

------------------------------------------------------------------------

## What Connect is

Wadhu Connect is Gotigin’s WhatsApp Cloud API **Tech Provider pipe**. It is
not a Kumkaj product and not a messaging brand. A business keeps its own
WhatsApp Business number; after Embedded Signup, a **product server** sends
and receives through Meta’s Cloud API using the token Connect stores.

| Layer | Who owns it | Pays |
| --- | --- | --- |
| Product UI + billing / order / clinic copy | Khaynjo, Moklanjo, Tabiyat, or Kirano | That product’s pricing |
| Send / receive decision + purchase check | **That product’s server** | — |
| Cloud API token store + Graph + Meta webhook | Wadhu Connect | Wadhu / platform (when billed) |
| WABA + phone number | The business (our customer) | Meta / carrier as usual |

------------------------------------------------------------------------

## The intended use (locked)

There are always three parties:

| Party | Role |
| --- | --- |
| **Gotigin** | Sells the four products |
| **Client** | Business that purchased a product (shop, clinic, agency, …) |
| **End customer** | The client’s customer (diner, patient, buyer, …) |

### Job 1 — client → end customer (primary for the four products)

Each product **allows its paying clients** to use WhatsApp **inside that
product** so they can send billing, order updates, appointments, and similar
to **their** customers.

- The **product server** decides whether to send (valid purchase / entitlement,
  client has connected a valid WhatsApp number, message type allowed).
- The message goes out as **the client’s** WhatsApp Business number, not
  Gotigin’s.
- Khaynjo only sends Khaynjo-shaped traffic; Moklanjo, Tabiyat, and Kirano
  each own their own copy, templates, and customer lists.
- Clients who do not want WhatsApp simply never connect it.

```text
Client (Rani)  --(Rani’s number via Connect)-->  End customer (Arif)
                 ↑
        Product server (e.g. Khaynjo) called Connect
```

### Job 2 — Gotigin → client (optional, separate sender)

Gotigin may also message **its** customers (the businesses) from Gotigin’s
own Cloud API number (**+91 75740 67702**) for support, renewal, and similar.
Same Connect API, **different connection slot**. That is not a shared button
inside the four products, and those products must never send Gotigin’s words
to a client’s end customers as if they were the client.

```text
Gotigin  --(+91 75740 67702 via Connect)-->  Client (Rani)
```

------------------------------------------------------------------------

## How a product must integrate

1. **Product owns the UX.** Connect WhatsApp from inside Khaynjo / Moklanjo /
   Tabiyat / Kirano (settings / billing channel), not by sending paying
   clients to the public operator page as the finished product flow.
2. **Product server owns send.** After a client is entitled and has a linked
   WABA, the **product backend** calls Connect over HTTPS. Never put
   `META_APP_SECRET`, Connect ops tokens, or long-lived Cloud API tokens in
   an APK / desktop binary.
3. **One connection per client business.** Sends for client A must use A’s
   token / phone id. A must not be able to send as B, and a client signup
   must not overwrite Gotigin’s slot.
4. **HTTP only.** Brand apps **must not** path-depend on the `wadhu-connect`
   crate. Call `https://connect.wadhu.com` (or a self-hosted Connect).
5. **Each product keeps its own** privacy URLs, customer emails, APIs, and
   billing messaging. Do not collapse WhatsApp receipts into a generic
   Kumkaj or Wadhu mailer.

------------------------------------------------------------------------

## Meta Advanced Access (done)

WhatsApp Tech Provider permissions are **approved** and the Meta app is
**Published**. Detail: [`ALLOWED_USAGE_CHECKLIST.md`](ALLOWED_USAGE_CHECKLIST.md).

| Permission | Result |
| --- | --- |
| `whatsapp_business_messaging` | Approved |
| `whatsapp_business_management` | Approved |
| `public_profile` | Approved |
| `email` | Approved |
| `pages_show_list` | Not approved — **not required** for Connect messaging |

Do **not** treat App Review as an open blocker for product integration work.
`pages_show_list` must not be requested again unless a product gains a real
Page-list UI. Leave Login for Business configuration as operators set it;
unapproved permissions stay standard-access only.

**Coexistence** (Cloud API on a number that already lives in the WhatsApp
Business **mobile app**) is still gated on Meta Tech Provider clearance
(#3441107). Default Embedded Signup is a **Cloud API** number. Do not turn
`?coexistence=1` on for customers until that clears.

------------------------------------------------------------------------

## What Connect does today (runtime)

Live host answers `GET /v1/health` and `GET /v1/capabilities`.

| Capability | State |
| --- | --- |
| Embedded Signup UI + server-side code exchange | Live |
| Subscribe WABA, register phone, optional history sync | Live |
| Webhook verify + `X-Hub-Signature-256`; append JSONL | Live |
| Gotigin own-business Cloud API slot (`+91 75740 67702`), operator console `/onboard` | Connected; ops token on every call |
| **Per-client connection slots** (one per product client, apart from Gotigin's) | Built 2026-12-20 — § Client API |
| **Product credentials** (`CONNECT_PRODUCT_KEYS`, Bearer) | Built 2026-12-20 |
| **Client sign-up page** `/signup?t=<one-time token>` | Built 2026-12-20 |
| **Send as the client** (text, template, document, image) + media upload + templates | Built 2026-12-20 |
| **Webhook relay** to products (statuses, inbound messages) — polled `GET /v1/events` | Built 2026-12-20 |
| Product entitlement checks | **Product servers** — not Connect |

### Public operator page — not the client path

https://connect.wadhu.com/onboard is the **operator / Tech Provider console**
for Gotigin's own number; every call it makes needs the ops token. Products
never send their clients there: they ask Connect for a one-time
`/signup?t=…` link (below), which connects **that client's** number into
**that client's** slot and never touches Gotigin's.

------------------------------------------------------------------------

## Client API (product servers)

Every call: `Authorization: Bearer <product key>`. The key names the product
(`CONNECT_PRODUCT_KEYS=khaynjo=<key>,moklanjo=<key>` on Connect, Secret
Manager in production; at least 32 characters, never a `dev-fake` key). A
product only ever reaches its own clients. `{ref}` is the product's own id
for the client (Khaynjo: the shop id), 1–128 of `A-Z a-z 0-9 . _ : -`.

| Call | Body | Answer |
| --- | --- | --- |
| `POST /v1/clients/{ref}/signup-link` | `{ "label": "Rani Stores" }` (shown on the page) | `{ url, expires_at }` — one use, 30 minutes |
| `GET /v1/clients/{ref}` (`?refresh=1` asks Meta) | — | `{ connected, status, display_phone_number, verified_name, quality_rating, phone_status, connected_at }` |
| `DELETE /v1/clients/{ref}` | — | `{ removed }` — forgets the token, unsubscribes the WABA when no other client uses that number |
| `POST /v1/clients/{ref}/messages` | Cloud API message: `{ to, type, <type>: {…} }`, type `text` / `template` / `document` / `image` | `{ ok, message_id }` or `{ ok:false, error_code, error_message }` (Meta's code, e.g. `131047` outside the 24-hour window, `132001` unknown template) |
| `POST /v1/clients/{ref}/media` | `{ filename, mime_type, data_base64 }` — pdf, png, jpeg; ≤ 1.4 MB | `{ ok, media_id }` |
| `POST /v1/clients/{ref}/template-example` | `{ filename, mime_type, data_base64 }` — a sample for a media header | `{ ok, header_handle }` (Meta's resumable upload, for `example.header_handle`) |
| `GET /v1/clients/{ref}/templates` | — | `{ templates: [{ name, language, status, category }] }` |
| `POST /v1/clients/{ref}/templates` | Graph template: `{ name, language, category, components }` | `{ ok, template_id }` (Meta then reviews it; status in the list) |
| `GET /v1/events?after={seq}&limit=200` | — | `{ events: [...], last_seq }` |

Errors: `401` no or wrong key; `400` bad input; `409 not_connected`; `502`
Meta refused (Meta's code in the body); `504` Meta not reached (the outcome
is unknown: do not resend blindly).

Events (per product, numbered from 1; keep the last `seq` and poll after it):

```json
{ "seq": 7, "kind": "connected",    "client_ref": "…" }
{ "seq": 8, "kind": "status",       "client_ref": "…", "message_id": "wamid…", "status": "sent|delivered|read|failed", "error_code": 131047 }
{ "seq": 9, "kind": "message",      "client_ref": "…", "message_id": "wamid…", "from": "9198…", "type": "text", "text": "…" }
{ "seq": 10, "kind": "disconnected", "client_ref": "…" }
```

### Client sign-up (what the person sees)

1. The product's app asks its own server for a link; the server calls
   `signup-link` and returns the `url`; the app opens it in the browser.
2. `/signup` names the product and the label, runs Meta's Embedded Signup
   (Cloud API number, not coexistence), and posts the result to
   `/api/signup/{token}/complete`. Connect exchanges the code, subscribes the
   WABA, registers the number with a random PIN it keeps, and stores the
   connection under `(product, ref)`.
3. The page says "connected"; the product sees it in `GET /v1/clients/{ref}`
   and as a `connected` event.

On disk (`DATA_DIR`): `clients/<product>/<sha256(ref)>.json`,
`signups/<sha256(token)>.json` (the live token is never stored) and
`events/<product>.jsonl`. Cloud Run runs one instance for that reason.

------------------------------------------------------------------------

## Receive

Meta webhooks stay pointed at `https://connect.wadhu.com/webhook` (one
endpoint). Connect verifies the signature, logs the event, and relays what
concerns a client's number to that client's product as events (above).
Brand products must **not** each register as Meta's webhook URL.

## Capabilities probe

```bash
curl -s https://connect.wadhu.com/v1/health
curl -s https://connect.wadhu.com/v1/capabilities
```

## Local Connect (Wadhu workspace)

```bash
cargo wadhu-connect-dev
# → http://127.0.0.1:3847/
```

------------------------------------------------------------------------

## Checklist for a Kumkaj product agent

1. Read this file + [`STATUS.md`](STATUS.md). Do not re-open Meta App Review
   for messaging/management.
2. Plan product UX: optional WhatsApp for **paying clients** → their end
   customers; product server gates purchase + linked number.
3. Do **not** ship a client button that completes signup onto the current
   single public Gotigin connection.
4. Ask Gotigin for a product key, then use § Client API: sign-up link,
   status, send, events. The product server still gates purchase and consent.
5. Keep SMS (LAN/BT gateway) as a separate optional channel; Connect ≠ SMS.
6. Independence: HTTP to Connect only; no `wadhu-connect` path dependency.

## Privacy / store listings

| Wadhu (Connect / SMS Gateway listings) | URL |
| --- | --- |
| Privacy | https://wadhu.com/privacy |
| Terms | https://wadhu.com/terms |
| Data deletion | https://wadhu.com/data-deletion |
| Support | https://wadhu.com/support |

Brand apps keep **their** product privacy URLs. Mention WhatsApp only where
that product actually uses Connect.
