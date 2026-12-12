# SMS Relay

**Product** under the Wadhu brand (*more* — Tools · Apps · More). Optional
self-hostable **remote control plane** for [SMS Gateway](../wadhu-sms-gateway/README.md)
devices. Internet clients submit SMS here; the relay pushes jobs to paired
Android phones over an outbound WebSocket. LAN and Bluetooth on the phone
never require this service.

```bash
cargo wadhu-sms-relay-dev
# → http://127.0.0.1:9876
# admin token (dev): dev-admin-token
```

Env:

| Variable | Default (dev shim) | Purpose |
|---|---|---|
| `SMS_RELAY_BIND` | `127.0.0.1:9876` (binary alone: `0.0.0.0:9876`) | Listen address |
| `SMS_RELAY_DATA` | `target/sms-relay-data` | Durable state directory |
| `SMS_RELAY_ADMIN_TOKEN` | `dev-admin-token` | Admin API auth |

Reaching a development relay from a gateway (dev = local: never point a dev gateway at a
hosted relay):

| Gateway runs on | Relay URL in the gateway | Start the relay with |
|---|---|---|
| this PC (desktop dry-run gateway) | `http://127.0.0.1:9876` | `cargo wadhu-sms-relay-dev` |
| the Android emulator | `http://10.0.2.2:9876` (the emulator's name for this PC) | `cargo wadhu-sms-relay-dev` |
| a USB phone | `http://127.0.0.1:9876`, after `adb reverse tcp:9876 tcp:9876` | `cargo wadhu-sms-relay-dev` |
| a Wi-Fi phone or another PC | `http://<this PC's LAN IP>:9876` | `SMS_RELAY_BIND=0.0.0.0:9876 cargo wadhu-sms-relay-dev` |

The last row opens the relay to the whole LAN with the public dev admin token — use it on
a trusted network only, and only while testing.

Docs: [`docs/SMS_RELAY.md`](docs/SMS_RELAY.md) ·
[`docs/openapi-v1.yaml`](docs/openapi-v1.yaml) ·
[`docs/SELF_HOST.md`](docs/SELF_HOST.md)
