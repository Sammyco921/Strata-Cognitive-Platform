# Strata

**Strata is a desktop assistant that actually does things on your Mac — and shows its work.**

Ask it to check your system, look at your files, or run a task, and it acts. Everything it does is recorded, replayable, and verifiable, so you can trust the result instead of just hoping it worked.

---

## What it can do

- **System tasks** — check CPU, memory, battery, disk, and uptime; list running apps.
- **Files** — read, list, create, move, and delete files (within the access you grant).
- **Apps** — launch and quit applications.
- **Natural language + a connected model** — connect OpenAI, Anthropic, or a local Ollama model in **Settings → Models** and ask in plain language. Simple commands still run locally and deterministically.
- **Verify** — a one-click trust check that replays the system's core and confirms nothing drifted.
- **Policy simulator** — dry-run a request to see what would be allowed, blocked, or changed before anything runs.
- **Persistent chats** — your conversations are saved and waiting when you come back.

---

## Quick start

You'll need the Rust toolchain. From this folder:

```bash
cd SCE
cargo run --release -- ui
```

That launches the desktop app. (No arguments, or `ui` / `--gui`, all open the app.)

Prefer the terminal? Run a single command and exit:

```bash
cd SCE
cargo run --release -- "cpu"
```

Or start the interactive CLI:

```bash
cd SCE
cargo run --release -- --cli
```

### Connect a model (optional)

1. Open **Settings → Models**.
2. Pick a provider, paste your API key (or point at a local Ollama endpoint), and hit **Connect**.
3. Ask away in the chat. Recognized commands (`cpu`, `memory`, `help`, …) still run locally; everything else goes to your connected model.

---

## How it works

Strata is built around a simple idea: **the core is deterministic, and anything that isn't is kept clearly separate.**

- **A deterministic core.** The same input always produces the same result. Every action is recorded as a sequence of events that can be replayed byte-for-byte.
- **A control layer.** Nothing runs directly. Requests become structured intents, pass through a policy and permission layer, and only then execute. Risky actions can be confirmed first.
- **Models are external.** When you connect a model, those responses are treated as outside the deterministic core — they never alter the replayable history. That's what lets Strata be both flexible and trustworthy.
- **Verify + replay.** The Verify panel re-runs the core and checks a set of invariants (ordering, snapshot equivalence, replay reproducibility, and more). If anything is off, it tells you exactly what.
- **A local service.** A small local server powers the optional dashboard and the native Swift shell, but the desktop app runs on its own.

---

## What's in the box

| Folder | What it is |
| --- | --- |
| `SCE/` | The core, the desktop app (egui), the CLI, and the native SwiftUI shell (`StrataApp/`). |
| `strata-platform/` | The local service: HTTP API, web dashboard, session import/export, and verification endpoints. |

---

## Development

Run the test suites from each crate:

```bash
cd SCE
cargo test

cd ../strata-platform
cargo test
```

The desktop app and the service are both warning-free and fully tested.

---

## License

MIT — see [LICENSE](https://github.com/Sammyco921/Strata-Cognitive-Platform/blob/main/LICENSE) for details.
