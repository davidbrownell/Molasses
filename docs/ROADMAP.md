# Molasses Roadmap

| Status | Version | Architecture |
|---|---|---|
| Draft | 0.1.0 | [ARCHITECTURE.md](ARCHITECTURE.md) 0.1.0 |

This roadmap splits the implementation of [ARCHITECTURE.md](ARCHITECTURE.md) into small steps. Each step is one pull request that a person can review in one sitting. Requirement ids (R-, NFR-) refer to [REQUIREMENTS.md](REQUIREMENTS.md); decision ids (D-) and open questions (OQ-) refer to ARCHITECTURE.md.

## Conventions
Every step:
- Leaves `main` buildable, with CI passing on Windows, macOS, and Linux.
- Adds automated tests for the behavior it introduces. Where possible, tests script the acceptance criteria against the test configuration in REQUIREMENTS.md.
- Lists in the pull request description the requirement ids it implements fully or in part.
- Leaves input interception unable to swallow events until [Step 21](#step-21), so no earlier build can slow or block the developer's own input.

## Milestones

```mermaid
flowchart LR
    m0["M0 Scaffolding<br/>1"] --> m1["M1 Phase Engine<br/>2–8"]
    m1 --> m2["M2 Store<br/>9–10"]
    m2 --> m3["M3 Runtime<br/>11–12"]
    m3 --> m4["M4 Windows observe<br/>13–15"]
    m4 --> m5["M5 UI<br/>16–19"]
    m5 --> m6["M6 Windows slowdown<br/>20–21"]
    m3 --> m7["M7 macOS<br/>22–25"]
    m6 --> m7
    m7 --> m8["M8 Release<br/>26–27"]
```

M1 and M2 contain no OS code and can be reviewed without a Windows or macOS machine. M7 depends on M6 only for the shared release queue ([Step 19](#step-19)).

## M0: Scaffolding

### Step 1
**Hello world with CI/CD.** Establishes the technology stack ([D-002](ARCHITECTURE.md#d-002), [D-007](ARCHITECTURE.md#d-007)) and the build pipeline before any product code exists.

- `Cargo.toml` workspace and `rust-toolchain.toml` pinning a stable toolchain.
- `crates/molasses-ui`: a Slint component that displays "Hello, world".
- `crates/molasses` (bin): opens the component in a window.
- Automated test: a headless test (Slint testing backend) that instantiates the component and asserts the displayed text.
- `deny.toml`: license and advisory checks, and bans on HTTP, TLS, and socket crates (e.g. `reqwest`, `hyper`, `ureq`, `rustls`, `native-tls`, `openssl`) to enforce NFR-005 from the first commit. Slint is configured without network-capable features.
- CI workflow (pull requests and `main`): matrix of `windows-latest`, `macos-latest`, `ubuntu-latest` running `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, and `cargo build --release`; one job running `cargo deny check`.
- CD workflow (tags `v*`): builds release binaries for Windows x86_64, macOS aarch64, and macOS x86_64 and attaches them to a GitHub Release. Binaries are unsigned until [Step 27](#step-27).
- `README.md` with build and test commands.

**Done when:** CI passes on all three runners, a deliberately added banned crate fails `cargo deny check`, and pushing a test tag produces a release with three binaries.

## M1: Phase Engine (`molasses-core`)
All steps in this milestone are pure Rust with no OS or I/O dependencies. Tests drive the engine with a fake `Clock`.

### Step 2
**Settings model and clock.** Adds `molasses-core` with:
- `Settings` covering every R-020 Setting, defaults, and validation (positive durations, Maximum Slowdown 0–100%, non-negative limits).
- `Settings::test_configuration()` matching REQUIREMENTS.md, reused by all later engine tests.
- `Clock` trait and `FakeClock`.

Requirements: R-020 (model only).

### Step 3
**Slowdown curve.** `level = M × max(0.05, min(1, r / R))` and the [D-004](ARCHITECTURE.md#d-004) mapping to key delay and pointer speed, with the 800 ms and 20% caps.

Tests: level is non-zero at 1 s, lower at 1:00 than at 2:00, and equal to Maximum Slowdown at 2:00 of the ramp; caps hold at 100%.

Requirements: R-005, NFR-001 (caps).

### Step 4
**Time-driven state machine.** Ready, Work, Warning, and Slowdown with absolute UTC deadlines; `next_wakeup()` returning the earliest pending deadline; `StateSnapshot` including time remaining in the Warning Phase; History events emitted as engine outputs for every Phase change.

Tests: first Input leaves Ready ([D-010](ARCHITECTURE.md#d-010)); Warning at 2:00 regardless of Input; Slowdown at 4:00; snapshot shows 1:00 remaining at 3:00.

Requirements: R-001, R-002, R-003 (data), R-004 (without Postpone), R-021 (Phase changes).

### Step 5
**Idle Periods and Breaks.** `ActivitySample` handling, the 60-second sliding window, Incidental Input classification, Break completion with its start time and starting Phase, level reset to 0 with a flush signal, and transition to Ready.

Tests: a 2-minute Idle Period completes a Break in each of Work, Warning, and Slowdown; a 5 px movement and one key press at 1:00 do not delay the Break; a 100 px movement ends the Idle Period.

Requirements: R-007, R-008 (engine signal), R-009, R-021 (Breaks).

### Step 6
**Exempt Activity and session events.** `ExemptStatus` pauses the ramp clock and holds the level, forces level 0 while active, and keeps `idle_since` at the current time. `SessionEvent` lock, sleep, and shutdown count as idle.

Tests: R-012 level 0 during Exempt Activity; R-013 resume at the held level after a call from 5:00 to 20:00; R-014 call from 1:00 to 5:00 enters Slowdown immediately; R-010 a 2-minute lock completes a Break.

Requirements: R-010, R-012 (engine), R-013, R-014.

### Step 7
**Postpone and Skip.** Commands with their acceptance rules, the weekly Skip count over local Sunday–Saturday weeks, refusal carrying the following Sunday's date, and History events.

Tests: Postpone available at 3:00 only; one Postpone moves Slowdown to 5:00; Skip at 5:00 sets level 0 and the next Warning appears 2 minutes after the next Input; third Skip in a week refused with the correct date, including across a time-zone change.

Requirements: R-004, R-015, R-017, R-018, R-021 (Postpones, Skips).

### Step 8
**Settings changes and catch-up.** `UpdateSettings` accepted in Ready and Work only, stored as pending, applied on Ready → Work. Catch-up evaluation when several deadlines have passed, Break completion first, recording each transition. Serializable engine state for persistence.

Tests: changes accepted at 1:00 and refused at 3:00 and 5:00; each Setting takes effect from the next Work Phase; restoring state at 3:00 after a sub-2-minute gap resumes the Warning Phase with elapsed time intact; a long gap completes a Break.

Requirements: R-011 (engine), R-019, R-020.

## M2: Store (`molasses-store`)

### Step 9
**Schema and engine state.** SQLite in WAL mode, migrations, `ENGINE_STATE` and `SETTINGS` (active and pending) round-trip, platform database paths. Tests use temporary databases.

Requirements: R-011, NFR-004 (no Input content columns).

### Step 10
**History.** `EVENTS` writes with `utc_offset_min`; queries for a date range, per-day "all Breaks before Slowdown", and per-week Skip counts; current-week Skip count used by the engine at startup; pruning of events older than 365 days.

Tests: a sample week's aggregates match the inserted events; week boundaries are correct across a time-zone change; events 30 days old are returned and events 366 days old are pruned.

Requirements: R-018 (persisted count), R-021, R-022 (data), R-023 (data).

## M3: Runtime

### Step 11
**Engine thread.** Message loop that sleeps until the earliest of `next_wakeup()`, the Break deadline, the 1 s ramp tick, or an incoming message. Publishes `SlowdownParams` atomics, writes state on each transition and as a 15 s heartbeat, and writes History events.

Tests: an integration test with the fake clock and a temporary database runs a full Work → Warning → Slowdown → Break cycle and verifies persisted state and History.

Requirements: R-011, NFR-006 (no polling outside Slowdown).

### Step 12
**Platform traits and application wiring.** `molasses-platform` with the four traits, fake implementations for tests, and no-op Linux stubs ([OQ-001](ARCHITECTURE.md#oq-001)). The `molasses` binary gains the single-instance lock, the [Startup and Recovery](ARCHITECTURE.md#startup-and-recovery) flow, and the panic hook. The hello-world window is removed.

Tests: a second instance exits; startup after a long gap records a Break and enters Ready.

Requirements: R-010, R-011, NFR-003 (panic hook).

## M4: Windows observation
These steps observe the system only; no input is delayed.

### Step 13
**Windows Session Monitor and Autostart.** `WTSRegisterSessionNotification`, `WM_POWERBROADCAST`, `WM_QUERYENDSESSION`, and the `Run` key.

Requirements: R-010, R-011.

### Step 14
**Windows Exempt Detector.** Full-screen detection via `SHQueryUserNotificationState`, microphone use via the `CapabilityAccessManager` consent store, and the Windows entries of the dictation exclusion list ([D-006](ARCHITECTURE.md#d-006)). Registry parsing is unit tested against captured key layouts.

Requirements: R-012.

### Step 15
**Windows pass-through interceptor.** Low-level keyboard and mouse hooks on a high-priority thread that always pass events through and emit `ActivitySample`s. Injected events without the Molasses tag count as Input ([D-005](ARCHITECTURE.md#d-005)). Adds the latency harness that injects input and measures added delay.

**Done when:** the harness shows ≤ 5 ms added delay at the 95th percentile, and a manual run shows Phases advancing from real Input.

Requirements: R-009 (real input), NFR-004 (samples carry no key codes), NFR-007, NFR-009 (Work Phase).

## M5: User Interface (`molasses-ui`)
Each step includes a keyboard-only and screen-reader check of the new surface, recorded in the pull request.

### Step 16
**Tray icon and menu.** Phase-specific icon and accessible name, status and Warning countdown in the tooltip and menu, Exit shown only during Work ([D-012](ARCHITECTURE.md#d-012)). Snapshots arrive through `slint::invoke_from_event_loop`; commands go back over a channel.

Requirements: R-003 (tray), NFR-008.

### Step 17
**Warning window.** Always-on-top, non-focusing window with countdown and Postpone and Skip buttons, a single live-region announcement, and suppression during Exempt Activity ([D-011](ARCHITECTURE.md#d-011)).

Requirements: R-003, NFR-008.

### Step 18
**Postpone and Skip confirmation.** Typed word or sentence ([D-008](ARCHITECTURE.md#d-008)), case- and whitespace-insensitive comparison, no time limit, typed text discarded after comparison, remaining Skips or the date Skip returns.

Tests: comparison logic unit tests; headless UI tests that one click or keystroke never completes either action.

Requirements: R-015, R-016, R-017, R-018, NFR-004, NFR-008.

### Step 19
**Settings and History windows.** Settings editable in Ready and Work and read-only with an explanation otherwise. History tables for a selectable range, per-day Break results, and per-week Skip counts, paginated. Both windows are destroyed on close.

Requirements: R-019, R-020, R-022, R-023, NFR-006, NFR-008.

## M6: Windows Slowdown

### Step 20
**Release queue.** Platform-independent queue in `molasses-platform`: `release_at` computation, pointer scaling with sub-pixel remainder, motion coalescing that never merges or drops keys and buttons, and immediate flush at level 0.

Tests: 1,000 queued key events at maximum level release complete and in order; no event waits more than 800 ms after its predecessor; motion never overtakes a queued click; flush releases everything at once.

Requirements: R-006, R-008, NFR-001, NFR-002.

### Step 21
**Windows replay.** Hooks swallow and enqueue events while Slowdown is active or the queue is non-empty; `SendInput` replays tagged events on a waitable-timer schedule; tagged events pass through uncounted; elevated foreground windows pass through ([OQ-002](ARCHITECTURE.md#oq-002)); the panic hook flushes the queue.

**Done when:** the harness verifies NFR-002 at maximum level, killing the process restores direct input within 1 s, and a manual run at maximum level saves a file, closes an application, and locks the computer within 60 s each.

Requirements: R-006, R-008, R-012, R-017, NFR-001–NFR-003, NFR-009.

## M7: macOS

### Step 22
**macOS Session Monitor, Autostart, and permissions.** `NSWorkspace` and screen-lock notifications, `SMAppService` login item, and detection of missing Accessibility and Input Monitoring permissions with a window explaining how to grant them. Without permissions Molasses runs with no Slowdown.

Requirements: R-010, R-011, NFR-001, NFR-008.

### Step 23
**macOS Exempt Detector.** Full-screen detection via `CGWindowListCopyWindowInfo`, microphone use via Core Audio process objects, and the macOS dictation exclusion list.

Requirements: R-012.

### Step 24
**macOS pass-through event tap.** `CGEventTapCreate` on a dedicated run loop, timeout re-enable, `ActivitySample` emission, tag recognition. Latency harness ported to macOS.

Requirements: NFR-004, NFR-007, NFR-009 (Work Phase).

### Step 25
**macOS replay.** Swallow and replay through the release queue with `CGEventPost`, pointer delta and location rewriting, and pass-through under Secure Event Input. Same done-when criteria as [Step 21](#step-21).

Requirements: R-006, R-008, R-012, R-017, NFR-001–NFR-003, NFR-009.

## M8: Release

### Step 26
**Acceptance verification.** Documented procedures and recorded results, on both Windows and macOS, for the checks that cannot run in CI: 24-hour network monitoring (NFR-005), 1-hour CPU and memory measurement (NFR-006), the accessibility audit with screen readers, an on-screen keyboard, and voice control in every Phase (NFR-008, NFR-009), and the R-016 median-time comparison. Failures become new roadmap steps.

### Step 27
**Signed distribution.** The CD workflow produces a signed Windows installer and a signed, notarized macOS app bundle distributed outside the Mac App Store. Signing keeps macOS permission grants stable across updates.

## Requirements Coverage
| Requirement | Steps |
|---|---|
| R-001, R-002 | 4 |
| R-003 | 4, 16, 17 |
| R-004 | 4, 7 |
| R-005 | 3 |
| R-006 | 20, 21, 25 |
| R-007 | 5 |
| R-008 | 5, 20, 21, 25 |
| R-009 | 5, 15 |
| R-010 | 6, 12, 13, 22 |
| R-011 | 8, 9, 11, 12, 13, 22 |
| R-012 | 6, 14, 21, 23, 25 |
| R-013, R-014 | 6 |
| R-015 | 7, 18 |
| R-016 | 18, 26 |
| R-017 | 7, 18, 21, 25 |
| R-018 | 7, 10, 18 |
| R-019 | 8, 19 |
| R-020 | 2, 8, 19 |
| R-021 | 4, 5, 7, 10, 11 |
| R-022, R-023 | 10, 19 |
| NFR-001 | 3, 20, 21, 22, 25 |
| NFR-002 | 20, 21, 25 |
| NFR-003 | 12, 21, 25 |
| NFR-004 | 9, 15, 18, 24 |
| NFR-005 | 1, 26 |
| NFR-006 | 11, 19, 26 |
| NFR-007 | 15, 24 |
| NFR-008 | 16–19, 22, 26 |
| NFR-009 | 15, 21, 24, 25, 26 |

## Out of Scope
- Linux backend, pending [OQ-001](ARCHITECTURE.md#oq-001). Linux builds compile and run with no-op platform stubs.
- [OQ-002](ARCHITECTURE.md#oq-002), [OQ-003](ARCHITECTURE.md#oq-003), and [OQ-004](ARCHITECTURE.md#oq-004). Each becomes a step once decided.
