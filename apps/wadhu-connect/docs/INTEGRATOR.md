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
| Send text / approved template (`POST /v1/messages`) | Live |
| List / create templates | Live |
| Gotigin own-business Cloud API slot (`+91 75740 67702`) | Connected |
| Per-client connection slots | **Not built** — single `connection.json` |
| Caller auth on send / complete / templates | **Not built** (ops precheck only) |
| Webhook relay into Khaynjo / Moklanjo / Tabiyat / Kirano | **Not built** |
| Product entitlement checks | **Product servers** — not Connect |

### Public operator page — do not use as the client product path

https://connect.wadhu.com/onboard is an **operator / Tech Provider console**.
It is on the public internet and today can send as the **single stored**
connection (Gotigin’s number) without a product credential. Product agents
must **not** point paying clients at that page as the finished integration,
and must **not** call open `POST /v1/messages` from a product as if it were
multi-tenant.

Until Connect issues per-product credentials and per-client slots:

- Gotigin own-number experiments stay operator-only.
- Product “Connect WhatsApp” for clients waits on authenticated multi-tenant
  APIs (or an agreed interim that never overwrites Gotigin’s slot).

------------------------------------------------------------------------

## Target call shape (for product servers)

After Connect exposes authenticated, per-connection send (not yet the open
public route):

```http
POST https://connect.wadhu.com/v1/messages
Authorization: Bearer <product-or-org credential>
Content-Type: application/json

{
  "connection_id": "<client WABA / connection id>",
  "to": "9198XXXXXXXX",
  "text": "Your bill is ready"
}
```

or a template send (required to start a chat outside the 24-hour session
window):

```json
{
  "connection_id": "<…>",
  "to": "9198XXXXXXXX",
  "template": "order_ready",
  "language": "en_US"
}
```

**Today’s** open curl (single Gotigin connection, no auth) is for operator
testing only:

```bash
curl -s -X POST https://connect.wadhu.com/v1/messages \
  -H 'Content-Type: application/json' \
  -d '{"to":"9198XXXXXXXX","text":"operator test only"}'
```

Templates listed on a WABA must be **APPROVED** in Meta before send.
Session text replies only work inside WhatsApp’s 24-hour customer-care window.

## Receive

Meta webhooks stay pointed at `https://connect.wadhu.com/webhook` (one
endpoint). Connect verifies the signature. Brand products must **not** each
register as Meta’s webhook URL. Inbound delivery into a product is a future
Connect → product relay (or poll); until then events only live in Connect’s
data store.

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
4. Coordinate with Wadhu for: auth on send, per-client connection ids, inbound
   relay. Product work (screens, copy, entitlement) can proceed in parallel.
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
