# Molasses Architecture

| Status | Version | Requirements |
|---|---|---|
| Draft | 0.1.0 | [REQUIREMENTS.md](REQUIREMENTS.md) 0.1.0 |

This document describes how Molasses satisfies [REQUIREMENTS.md](REQUIREMENTS.md). Terms in *italics* (e.g. *Phase*, *Break*, *Slowdown*) have the meanings defined there.

## Decisions
Decisions made where the requirements are silent. Each is binding for this version of the architecture.

| Id | Decision | Rationale |
|---|---|---|
| <a id="d-001"></a>D-001 | Target Windows, macOS, and Linux. Windows and macOS backends are specified here; the Linux backend is deferred ([OQ-001](#oq-001)). | Cross-platform reach; Linux input interception needs a privileged design not yet settled. |
| <a id="d-002"></a>D-002 | Implement in Rust as a single user-mode process per platform (Windows, macOS). | No GC pauses in the input path; fits NFR-006/NFR-007 budgets. A single process keeps crash recovery (NFR-003) in the OS's hands. |
| <a id="d-003"></a>D-003 | *Slowdown* = added latency for key and button events (FIFO replay) plus scaling of pointer motion. | Delays without blocking (NFR-001) and preserves order (NFR-002). |
| <a id="d-004"></a>D-004 | *Maximum Slowdown* is a level from 0% to 100%. Level *L* gives key/button delay = *L* × 800 ms and pointer speed = 100% − *L* × 80%. | One Setting (R-020) drives both dimensions; hard caps (800 ms, 20% speed) keep NFR-001 true for every Setting value. |
| <a id="d-005"></a>D-005 | Input injected by other processes (assistive tools, automation) is treated as *Input*: it is slowed and ends *Idle Periods*. Only events Molasses itself replays are excluded. | Matches the *Input* definition literally; assistive tools still deliver input in every Phase (NFR-009). |
| <a id="d-006"></a>D-006 | "Active voice call" = a microphone in use by any process not on a built-in list of voice-control/dictation processes. | No cross-platform call API exists. The exclusion list prevents voice-control users from being permanently exempt. |
| <a id="d-007"></a>D-007 | UI built with Slint (AccessKit accessibility) plus a system tray icon. | Native accessibility tree on all platforms (NFR-008) within the memory budget (NFR-006). |
| <a id="d-008"></a>D-008 | *Postpone* requires typing a short displayed word; *Skip* requires typing a longer displayed sentence. Typed text is compared in memory and discarded. | More than one keystroke (R-016); Skip costs more; operable with on-screen keyboards and dictation without time limits (WCAG 2.2 AA); stores no Input content (NFR-004). |
| <a id="d-009"></a>D-009 | State, Settings, and *History* are stored in one local SQLite database. History older than 365 days is pruned at startup. | Atomic writes for crash safety (R-011); exceeds the 30-day minimum (R-022). |
| <a id="d-010"></a>D-010 | After a *Break*, after a *Skip*, and at first start, the engine waits in an internal **Ready** state until the next *Input*; the UI presents Ready as the Work *Phase*. | R-001 and R-017 start the Work Phase at the next Input, so a state without a running Work timer is needed. Settings are changeable in Ready (R-019). |
| <a id="d-011"></a>D-011 | During *Exempt Activity*, the *Warning* is shown only in the tray icon, not as an overlay window. | Avoids disruption in front of others (persona motivation); R-003 is still met through the tray. |
| <a id="d-012"></a>D-012 | Exit is offered in the tray menu only during the Work Phase. | Consistent with G-009; not a security boundary (NG-006). |

## Assumptions
- Minimum OS versions: Windows 10 22H2 and macOS 14.2 (needed for per-process microphone attribution in Core Audio).
- The process runs in the interactive user's session and starts at login (Windows `Run` key, macOS `SMAppService` login item).
- On macOS, the user grants Accessibility and Input Monitoring permissions. Without them, Molasses runs with no *Slowdown* and shows how to grant them; input is never blocked.
- Molasses is distributed outside the Mac App Store, because the App Sandbox does not allow event taps that modify input.

## System Context

```mermaid
flowchart LR
    user(["User"])
    at(["Assistive tools<br/>on-screen keyboard, voice control"])
    subgraph os["Operating system"]
        hid["Keyboard / pointer<br/>input stream"]
        audio["Audio subsystem<br/>microphone usage"]
        win["Window manager<br/>foreground / full-screen"]
        sess["Session & power events<br/>lock, sleep, shutdown"]
    end
    molasses["Molasses"]
    disk[("Local SQLite DB")]
    apps["Applications"]

    user -->|physical input| hid
    at -->|injected input| hid
    hid -->|intercept| molasses
    molasses -->|replayed, delayed input| hid
    hid --> apps
    audio -->|poll| molasses
    win -->|poll| molasses
    sess -->|notify| molasses
    molasses <-->|state, settings, history| disk
    molasses -->|tray, warning, dialogs| user
```

Molasses has no network-facing component (NFR-005).

## Components

```mermaid
flowchart TB
    subgraph proc["Molasses process"]
        direction TB
        subgraph main["Main thread"]
            ui["UI<br/>(molasses-ui: Slint + tray)"]
        end
        subgraph eng["Engine thread"]
            engine["Phase Engine<br/>(molasses-core)"]
            store["Store<br/>(molasses-store)"]
        end
        subgraph inp["Input thread (high priority)"]
            interceptor["Input Interceptor<br/>(molasses-platform)"]
            queue["Release Queue"]
        end
        subgraph mon["Monitor thread"]
            exempt["Exempt Detector"]
            session["Session Monitor"]
        end
        params[/"SlowdownParams<br/>(atomics)"/]
    end

    interceptor -- "ActivitySample<br/>(magnitudes only)" --> engine
    engine -- "level, flush" --> params
    params -. "lock-free read" .-> interceptor
    interceptor <--> queue
    exempt -- "ExemptStatus" --> engine
    session -- "SessionEvent" --> engine
    engine -- "StateSnapshot" --> ui
    ui -- "Command<br/>Postpone, Skip, UpdateSettings" --> engine
    engine <--> store
```

| Component | Crate | Responsibility | Requirements |
|---|---|---|---|
| Phase Engine | `molasses-core` | Pure state machine: *Phases*, *Idle Periods*, *Incidental Input* classification, ramp, *Postpone*/*Skip* rules, Settings validation. Depends only on a `Clock` trait; no OS or I/O code. | R-001–R-005, R-007, R-009–R-011, R-013–R-020 |
| Input Interceptor | `molasses-platform` | Intercepts keyboard and pointer events, emits content-free activity samples, delays and replays events per `SlowdownParams`. | R-006, R-008, R-012, R-017, NFR-001–NFR-004, NFR-007, NFR-009 |
| Exempt Detector | `molasses-platform` | Polls for full-screen foreground applications and microphone use every 2 s. | R-012 |
| Session Monitor | `molasses-platform` | Reports lock/unlock, sleep/wake, and shutdown. | R-010, R-011 |
| Store | `molasses-store` | SQLite persistence of engine state, Settings, and *History*; History queries. | R-011, R-021–R-023, NFR-004 |
| UI | `molasses-ui` | Tray icon and menu; Warning, Postpone/Skip confirmation, Settings, and History windows. | R-003, R-015–R-020, R-022, R-023, NFR-008 |
| Application | `molasses` (bin) | Wires components, single-instance lock, autostart registration, panic hook. | NFR-003 |

### Workspace Layout
```
Cargo.toml                 workspace
crates/
  molasses-core/           Phase Engine, Settings model, slowdown curve (no OS dependencies)
  molasses-platform/       traits + src/windows, src/macos, src/linux (stub)
  molasses-store/          SQLite schema, migrations, queries
  molasses-ui/             Slint components (ui/*.slint), tray integration
  molasses/                binary: wiring and startup
```

### Platform Abstraction
`molasses-platform` exposes one trait per OS capability; each OS module implements them. The engine and UI never use OS APIs directly.

```rust
pub trait InputInterceptor {
    fn start(&self, params: Arc<SlowdownParams>, activity: Sender<ActivitySample>) -> Result<InterceptorHandle>;
}
pub trait ExemptDetector { fn poll(&self) -> ExemptStatus; }
pub trait SessionMonitor { fn start(&self, events: Sender<SessionEvent>) -> Result<MonitorHandle>; }
pub trait Autostart { fn set_enabled(&self, enabled: bool) -> Result<()>; }
```

## Phase Engine

### State Machine

```mermaid
stateDiagram-v2
    [*] --> Ready : first start
    Ready --> Work : Input<br/>(pending Settings applied)
    Work --> Warning : Work Interval elapsed
    Warning --> Warning : Postpone<br/>(deadline += Postpone Duration)
    Warning --> Slowdown : Warning Duration + Postpones elapsed
    Warning --> Ready : Skip
    Slowdown --> Ready : Skip
    Work --> Ready : Break
    Warning --> Ready : Break
    Slowdown --> Ready : Break

    state Slowdown {
        [*] --> Ramping
        Ramping --> Paused : Exempt Activity starts
        Paused --> Ramping : Exempt Activity ends<br/>(resume at held level)
    }
```

- All deadlines are absolute UTC instants computed from the Phase start, so wall-clock time keeps counting through *Exempt Activity* (R-014), sleep, and restarts (R-011). Exempt Activity only pauses the ramp clock (R-013).
- When several deadlines have passed at once (e.g. after wake or restart), the engine evaluates *Break* completion first, then Phase deadlines in order, recording each transition.
- The engine thread sleeps until the earliest of: next Phase deadline, *Break* deadline (`idle_since + Break Duration`), next ramp step (1 s while ramping), or an incoming message. No periodic polling occurs outside the Slowdown Phase.

### Timeline (test configuration)

```mermaid
gantt
    title Acceptance-test configuration, no Postpone
    dateFormat mm:ss
    axisFormat %M:%S
    section Phase
    Work            :w, 00:00, 2m
    Warning         :wa, after w, 2m
    Slowdown        :s, after wa, 4m
    section Slowdown level
    Ramp to Maximum :r, 04:00, 2m
    Maximum         :m, after r, 2m
    section With one Postpone
    Warning extended :p, 02:00, 3m
```

### Idle Periods and Incidental Input
The engine keeps `idle_since`, the start of the current candidate *Idle Period*, and a 60-second sliding window of activity samples received since then.

1. On each `ActivitySample` at time *t*, add it to the window and drop samples older than *t* − 60 s.
2. If the window's total pointer movement exceeds the limit (default 20 px) or its press count exceeds the limit (default 2), the input is not *Incidental*: set `idle_since = t` and clear the window (R-009).
3. While *Exempt Activity* is in progress, `idle_since` tracks the current time; an *Idle Period* cannot include Exempt Activity.
4. While the computer is locked, asleep, or off, time counts as idle regardless of other signals (R-010, NG-008).
5. When `now − idle_since ≥ Break Duration`, a *Break* completes (R-007). The engine records it with its start time and the Phase at its start (for R-023), sets the Slowdown level to 0 and flushes the release queue (R-008), and enters Ready.

In Ready, any Input, incidental or not, starts the Work Phase, as R-001 specifies.

### Slowdown Curve
For ramp elapsed time *r* (excluding Exempt time), Ramp Duration *R*, and Maximum Slowdown *M*:

`level = M × max(0.05, min(1, r / R))`

The 5% floor makes Slowdown measurable within the first second (R-005). Level maps to effect per [D-004](#d-004): `key_delay_ms = level × 800`, `pointer_speed = 1 − level × 0.8`. The engine publishes `level` to `SlowdownParams` (atomics) on each change; a level of 0 also signals the Input Interceptor to flush.

### Postpone, Skip, and Settings
| Command | Accepted when | Effect |
|---|---|---|
| Postpone | Phase is Warning (R-015) | Slowdown deadline += Postpone Duration (R-004); History event. |
| Skip | Phase is Warning or Slowdown, and Skips in the current local Sunday–Saturday week < Skip Limit (R-018) | Level → 0 and flush (R-017); enter Ready; History event. Refusal returns the date of the following Sunday. |
| UpdateSettings | Phase is Ready or Work (R-019) | Validated values stored as *pending*; applied when Ready → Work (R-020). |

The engine enforces these rules; the UI disables unavailable actions as a convenience only.

## Input Pipeline

### Event Flow

```mermaid
sequenceDiagram
    autonumber
    participant HW as OS input stream
    participant H as Hook / event tap callback
    participant Q as Release queue (input thread)
    participant E as Phase Engine
    participant App as Foreground app

    HW->>H: event (key, button, motion)
    alt tagged as Molasses replay
        H-->>App: pass through
    else external event
        H->>E: ActivitySample {pointer_px, presses} (no key codes)
        alt pass-through (level 0, queue empty) or unsafe to replay
            H-->>App: pass through
        else Slowdown active or queue non-empty
            H->>Q: enqueue, release_at computed
            H-->>HW: swallow original
            Q->>HW: at release_at: re-inject, tagged
            HW-->>App: delayed / scaled event
        end
    end
```

### Release Queue
- `release_at(e) = max(release_at(previous), arrival(e) + delay(kind(e)))`, where delay is `key_delay_ms` for keys and buttons and 0 for motion. Motion therefore never overtakes a queued click, preserving order (NFR-002).
- Pointer motion is scaled by `pointer_speed` with a sub-pixel remainder accumulator, so slow movements still progress. Consecutive queued motion events may be coalesced; key and button events are never merged or dropped.
- When the level drops to 0 (Break, Skip, Exempt Activity), all queued events are released immediately, meeting the 1-second limits of R-008, R-012, and R-017.
- The queue is unbounded in count; at the 800 ms cap every event is released within 800 ms of the previous one, so input is never blocked (NFR-001).
- Outside the Slowdown Phase the callback does an atomic load, updates counters, and returns: well under the 5 ms budget (NFR-007).

### Windows Backend
| Concern | Approach |
|---|---|
| Interception | `WH_KEYBOARD_LL` and `WH_MOUSE_LL` on a dedicated high-priority thread with its own message loop. Callbacks return immediately (swallow = return 1), avoiding `LowLevelHooksTimeout` removal. |
| Replay | `SendInput` with `dwExtraInfo` set to a Molasses tag; the hook passes tagged events through and does not count them as Input. Release timing uses a high-resolution waitable timer in `MsgWaitForMultipleObjects`. |
| Assistive input | Events with `LLKHF_INJECTED` / `LLMHF_INJECTED` but without the Molasses tag are treated as Input ([D-005](#d-005)). |
| Elevated windows | `SendInput` cannot reach higher-integrity windows (UIPI). When the foreground process is elevated, events pass through unslowed rather than being lost ([OQ-002](#oq-002)). |
| Secure desktop | Ctrl+Alt+Del, UAC prompts, and the lock screen bypass low-level hooks, reinforcing NFR-001. |
| Full-screen | `SHQueryUserNotificationState` returning `QUNS_BUSY`, `QUNS_RUNNING_D3D_FULL_SCREEN`, or `QUNS_PRESENTATION_MODE`. |
| Microphone | `HKCU\...\CapabilityAccessManager\ConsentStore\microphone` (packaged and `NonPackaged` subkeys): `LastUsedTimeStop == 0` means in use; the key identifies the executable for the exclusion list. |
| Session | `WTSRegisterSessionNotification` (lock/unlock), `WM_POWERBROADCAST` (sleep/wake), `WM_QUERYENDSESSION` (shutdown). |

### macOS Backend
| Concern | Approach |
|---|---|
| Interception | `CGEventTapCreate` at `kCGHIDEventTap` on a dedicated thread's run loop. Returning `NULL` swallows; `kCGEventTapDisabledByTimeout` triggers re-enable. |
| Replay | `CGEventPost` with `kCGEventSourceUserData` set to the Molasses tag. |
| Pointer scaling | Rewrite `kCGMouseEventDeltaX/Y` and event location on replay. |
| Secure Event Input | While a password field enables Secure Event Input, key events are invisible to the tap and pass through unslowed. |
| Full-screen | Frontmost application has a layer-0 window whose bounds equal its display bounds (`CGWindowListCopyWindowInfo`). |
| Microphone | Core Audio process objects (`kAudioHardwarePropertyProcessObjectList`, `kAudioProcessPropertyIsRunningInput`, `kAudioProcessPropertyBundleID`), matched against the exclusion list. |
| Session | `NSWorkspace` sleep/wake/power-off notifications and the `com.apple.screenIsLocked` / `screenIsUnlocked` distributed notifications. |

### Dictation Exclusion List
A static table in `molasses-platform`, per OS, of processes whose microphone use is ignored ([D-006](#d-006)): e.g. Windows Voice Access, Windows Speech Recognition, Dragon, macOS Voice Control. It is data, not a Setting, so it adds nothing to R-020 and can be extended in releases.

## User Interface
| Surface | Behavior | Requirements |
|---|---|---|
| Tray icon | Always present. Icon and accessible name reflect Phase; during Warning, tooltip and menu show time remaining. Menu: status, Postpone, Skip, Settings, History, Exit (Work only, [D-012](#d-012)). | R-003, R-015, R-017 |
| Warning window | Small, always-on-top, does not take focus. Shows countdown to Slowdown and Postpone/Skip buttons. Announced once through an AccessKit live region. Not shown during Exempt Activity ([D-011](#d-011)). | R-003, R-015, R-017 |
| Confirmation dialog | Displays the word (Postpone) or sentence (Skip) to type ([D-008](#d-008)). No time limit; case- and whitespace-insensitive comparison; typed text discarded after comparison. Skip shows remaining Skips or the date Skip becomes available. | R-016, R-018, NFR-004 |
| Settings window | Editable in Ready/Work; read-only with an explanation otherwise. Shows that changes apply from the next Work Phase. | R-019, R-020 |
| History window | Tables (not charts) of events for the selected range, per-day "all Breaks before Slowdown", and per-week Skip counts. | R-022, R-023 |

- The Slint event loop and the tray run on the main thread (required on macOS). The engine pushes `StateSnapshot` via `slint::invoke_from_event_loop`; the UI sends `Command`s over a channel.
- Windows other than the tray are created on demand and destroyed on close to stay within the memory budget.
- Molasses' own dialogs receive slowed input like any other application, which adds friction during the Slowdown Phase without blocking (NFR-001).
- WCAG 2.2 AA: full keyboard operation, visible focus, 4.5:1 text contrast, respect for OS text scaling and high-contrast/reduced-motion settings, and no timed interactions (NFR-008).

## Persistence

```mermaid
erDiagram
    ENGINE_STATE {
        int id PK "always 1"
        text phase "Ready | Work | Warning | Slowdown"
        text work_started_at "UTC"
        text slowdown_at "UTC deadline incl. Postpones"
        int ramp_elapsed_ms
        text idle_since "UTC"
        text heartbeat_at "UTC"
    }
    SETTINGS {
        text slot PK "active | pending"
        text json "all R-020 Settings"
    }
    EVENTS {
        int id PK
        text at_utc
        int utc_offset_min "for local day/week grouping"
        text kind "PhaseChanged | Break | Postpone | Skip"
        text phase_from
        text phase_to
        text break_started_at "Break only"
        text phase_at_break_start "Break only"
    }
```

- Database location: `%LOCALAPPDATA%\Molasses\molasses.db` (Windows), `~/Library/Application Support/Molasses/molasses.db` (macOS). SQLite in WAL mode.
- `ENGINE_STATE` is written on every transition, on lock, sleep, and shutdown, and as a heartbeat every 15 s. A crash therefore loses at most 15 s of `idle_since` accuracy.
- No column holds key codes, characters, or user-typed text (NFR-004). `utc_offset_min` lets day and Sunday–Saturday week grouping use the local time in effect when each event occurred (R-018, R-023).

### Startup and Recovery

```mermaid
flowchart TD
    start(["Process start"]) --> lock{"Single-instance<br/>lock acquired?"}
    lock -- no --> exit(["Exit"])
    lock -- yes --> open["Open DB, run migrations,<br/>prune History > 365 days"]
    open --> load{"ENGINE_STATE<br/>exists?"}
    load -- no --> ready["Enter Ready"]
    load -- yes --> idle{"now − idle_since<br/>≥ Break Duration?"}
    idle -- yes --> brk["Record Break<br/>(off/asleep counted as idle, R-010)"] --> ready
    idle -- no --> catchup["Restore Phase; apply any<br/>passed deadlines in order (R-011)"]
    ready --> run["Start input, monitor, UI threads"]
    catchup --> run
```

## Cross-Cutting Concerns

### Safety (NFR-001–NFR-003)
- **Never blocking:** hard caps on delay and pointer speed ([D-004](#d-004)); pass-through whenever replay would be unsafe (elevated foreground on Windows, Secure Event Input or missing permissions on macOS).
- **Crash restoration:** low-level hooks and event taps belong to the process; the OS removes them as soon as it exits, so direct input resumes immediately (NFR-003). A panic hook flushes the release queue before exit.
- **Residual risk:** a hard crash (e.g. kill) loses events still in the queue, at most 800 ms of input. A lost key-up can leave a key logically held until it is pressed again ([OQ-003](#oq-003)).

### Privacy (NFR-004, NFR-005)
- The Input Interceptor emits only `ActivitySample { pointer_px, presses }`; key codes stay inside the release queue and are never logged or persisted.
- No networking crates are allowed: `cargo-deny` bans HTTP/TLS/socket crates in CI, and Slint is built without network-capable features. Molasses has no update checker or telemetry.

### Performance (NFR-006, NFR-007)
| Budget item | Approach |
|---|---|
| CPU < 1% | Event-driven engine; monitor polls every 2 s; ramp updates 1 per second only while ramping. |
| Memory < 50 MB | Native Rust, no runtime; UI windows destroyed when closed; History queries paginated. |
| ≤ 5 ms added delay outside Slowdown | Callback fast path: atomic load + counter update + return. |

### Testing
- `molasses-core` is deterministic over a fake `Clock`; every R-0xx acceptance criterion is scripted against the test configuration from REQUIREMENTS.md.
- `molasses-store` tests run against temporary databases, including R-023 aggregation and the Sunday week boundary across time-zone changes.
- Platform backends are verified on real OS instances with a harness that injects input and measures delivery latency, order, and completeness (NFR-002, NFR-007), and with a network monitor (NFR-005).
- Accessibility is verified by audit with screen readers, an on-screen keyboard, and voice control (NFR-008, NFR-009).

## Requirements Traceability
| Requirement | Satisfied by |
|---|---|
| R-001, R-002, R-004, R-005, R-007, R-009 | Phase Engine: [State Machine](#state-machine), [Idle Periods](#idle-periods-and-incidental-input), [Slowdown Curve](#slowdown-curve) |
| R-003 | UI: tray, Warning window |
| R-006, R-008 | Input Interceptor, [Release Queue](#release-queue) |
| R-010 | Session Monitor; idle rule 4; startup recovery |
| R-011 | Store `ENGINE_STATE`; [Startup and Recovery](#startup-and-recovery) |
| R-012–R-014 | Exempt Detector; ramp pause; absolute deadlines |
| R-015–R-018 | Phase Engine commands; confirmation dialog |
| R-019, R-020 | Phase Engine `UpdateSettings`; pending/active Settings |
| R-021–R-023 | Store `EVENTS`; History window |
| NFR-001–NFR-003 | [Safety](#safety-nfr-001nfr-003) |
| NFR-004, NFR-005 | [Privacy](#privacy-nfr-004-nfr-005) |
| NFR-006, NFR-007 | [Performance](#performance-nfr-006-nfr-007) |
| NFR-008, NFR-009 | [User Interface](#user-interface); [D-005](#d-005); Windows/macOS assistive input handling |

## Open Questions
| Id | Question |
|---|---|
| <a id="oq-001"></a>OQ-001 | Linux backend. X11 cannot delay events, and Wayland has no global input hook. The likely approach is a small privileged helper that grabs `/dev/input/event*` (evdev) and re-emits via `/dev/uinput` (the kernel releases grabs if it dies); exempt detection via PipeWire capture streams and the compositor. Permissions model, packaging, and IPC with the user process are undecided. |
| <a id="oq-002"></a>OQ-002 | Windows elevated foreground windows are currently unslowed. Signing the binary with `uiAccess=true` and installing to `Program Files` would allow replay into them, at the cost of a signed installer. |
| <a id="oq-003"></a>OQ-003 | Whether to mitigate stuck keys after a hard crash, e.g. delivering key-up events for keys whose key-down was already replayed when the process next starts. |
| <a id="oq-004"></a>OQ-004 | Wall-clock adjustments (manual clock changes, time-zone changes) shift absolute deadlines. Whether to detect large jumps and rebase deadlines, or treat them as elapsed time, is undecided. |
