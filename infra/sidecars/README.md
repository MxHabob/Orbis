# Orbis Sidecars (`infra/sidecars/`)

Heavy media and external runtime services live here so they never bloat `orbis-server` or `apps/desktop`.

## Available Sidecars
- `livekit/livekit.yaml`: LiveKit WebRTC media server configuration for **ORBIS LIVE**.
  - `orbis-live` (Rust crate) issues room tokens and schedules sessions via HTTP, while LiveKit handles all WebRTC media traffic independently.
