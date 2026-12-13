# Agent guide — Wadhu

Read this file first. If `CLAUDE.md` or a `.cursor/rules` file disagrees, **this file wins**.

## Commands

- Gate: `./scripts/check.sh`
- Independence: `./scripts/check-independence.sh`
- Warnings: `./scripts/check-warnings.sh`

**Agents never run deploy scripts** (`sites/*/scripts/deploy-firebase.sh`, `apps/wadhu-connect/scripts/deploy-cloudrun.sh`). The deploy lock refuses agent sessions.

## Never

- Python in this workspace
- Edit `vendor/makepad` (patches only under `patches/makepad/`)
- Read `apps/wadhu-connect/.env`, `.env.production`, `*.jks`, `*.password`, `Internal/stripe`, `Internal/paddle`
- Put brand product/business logic in Wadhu crates
- Treat old Internal handovers as the work queue — open items: local `Internal/STATUS.md`

## Done means

Evidence on the PR, green `./scripts/check.sh`, fresh review, owner verifies the list row. Session end is not done.

## Internal

`/home/four/Gotigin/Internal/` is local-only. Promote sanitized twins into this repo when clones/CI must change behaviour.
