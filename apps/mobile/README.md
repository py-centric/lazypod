# LazyPod Mobile (Android client scaffold)

Flutter (Android-only) client for the LazyPod remote monitoring initiative.
It consumes an existing axum server over the v1 REST contract documented in
[contracts/api/v1/openapi.yaml](../../contracts/api/v1/openapi.yaml).

## Features

- Pairing flow (server URL + bearer token) verified against `GET /version`
  and persisted via `flutter_secure_storage` (Android Keystore backed).
  Tokens never touch shared preferences.
- Dashboard with server identity, capability badge and snapshot count cards
  from `GET /api/v1/snapshot`.
- Container list with offset/limit infinite scroll, all/running/stopped
  filter chips and pull-to-refresh. Status dots follow engine state colors:
  running green, exited grey, paused/restarting amber, dead red.
- Container detail with Overview and Inspect tabs (raw JSON pretty printed;
  secrets are pre-redacted server-side).
- Virtualized log tail viewer (`ListView.builder`) with a follow toggle stub,
  ready to adopt the WebSocket scaffold in `lib/core/ws/stream_socket.dart`.
- Start/stop action buttons rendered ONLY when `/version.capabilities`
  contains `"actions"`, always behind a confirmation dialog before dispatch.
- Three theme modes out of the box: light, dark and platform high contrast.
- Zero hardcoded user-facing strings: everything lives in
  `lib/l10n/app_en.arb` (flutter gen-l10n).

## Prerequisites

- Flutter stable (developed against 3.47.x) with Android SDK and platform tools.
- An Android arm64 device or emulator.
- A reachable LazyPod axum server.

## Run

```bash
cd apps/mobile
flutter pub get
flutter run --android-arch arm64
```

For a release-flavored smoke test on a connected device:

```bash
flutter run --release --android-arch arm64
```

## Environment / server address

There is no `.env` file by design. The server address is entered during the
in-app pairing step:

1. Launch the app; you are redirected to the pairing screen.
2. Enter your server URL, for example `http://192.168.1.50:8080`
   (plain http LAN addresses are allowed for development via
   `android:usesCleartextTraffic` in `android/app/src/main/AndroidManifest.xml`;
   remove that flag and add a network security config for hardened builds).
3. Enter the bearer token issued by your LazyPod server.
4. Tap "Verify and connect". The app calls `GET {url}/version` with the token
   and only persists credentials after a successful response.

Tips for local development:

- Emulator reaching a host-side server: use `http://10.0.2.2:<port>` or run
  `adb reverse tcp:<port> tcp:<port>` and target `http://127.0.0.1:<port>`.
- Physical device: use the LAN address of the machine running the server.

## Capability gating

The dashboard and container detail screens read `capabilities` from
`GET /version`. When it contains `actions`, start/stop buttons appear on the
detail tab and dispatch `POST /api/v1/containers/{id}/actions/{start|stop}`
after confirmation. Without the capability the buttons are replaced by an
explanatory notice, matching the server behavior of answering 404 on those
routes.

## Project layout

```
apps/mobile/
├── contracts link: ../../contracts/api/v1/openapi.yaml (API truth)
├── lib/
│   ├── main.dart                     # bootstrap: load credentials, ProviderScope
│   ├── app.dart                      # MaterialApp.router + tri-theme setup
│   ├── core/
│   │   ├── api/api_client.dart       # dio factory, bearer interceptor, error envelopes
│   │   ├── auth/auth_state.dart      # observable pairing state (router refreshListenable)
│   │   ├── auth/token_store.dart     # secure storage boundary (+ memory impl for tests)
│   │   ├── models/models.dart        # tolerant models for the v1 contract
│   │   ├── providers/                # riverpod codegen providers + containers pager
│   │   ├── router/app_router.dart    # go_router routes + redirect-to-pairing guard
│   │   └── ws/stream_socket.dart     # reconnect/backoff(0.5s*2^n cap30s full jitter)/15s watchdog stubs
│   ├── features/
│   │   ├── pairing/pairing_screen.dart
│   │   ├── dashboard/dashboard_screen.dart
│   │   ├── containers/containers_screen.dart
│   │   ├── containers/container_detail_screen.dart
│   │   ├── logs/log_viewer_screen.dart
│   │   ├── servers/settings_screen.dart
│   │   └── widgets/                  # status dot + capability-gated action buttons
│   └── l10n/                         # app_en.arb + generated bindings
└── test/                             # backoff math, bearer injection, pairing validation
```

## Tests

```bash
flutter test       # unit + widget tests
flutter analyze    # static analysis (must stay clean)
```

Covered today:

- Backoff math bounds, exponential growth, 30 s cap, jitter determinism.
- Bearer injection and 401-to-AuthFailure mapping using a Dio adapter mock.
- Pairing form validation, verification success/failure paths and secure
  storage persistence via widget tests.

## Logout semantics

Signing out on the Servers screen deletes the stored token and server URL
from secure storage ("revokes local token"). Server-side token revocation is
out of scope for this contract revision.
