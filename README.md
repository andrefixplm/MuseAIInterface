# MUSE AI Interface by Andreunix

[Leia em português](README.pt-BR.md)

A free native Windows app to follow your muse.ai conversation, tasks,
approvals and usage in one window, with NEXO, an animated mascot, and the
BESTMIND Mini local notes globe built in.

There is still no exclusive official Windows app for this. This independent
community application fills that space: a real desktop window, keyboard
shortcuts, a guided start and a synthetic demo you can explore without
signing in.

> Independent community project by andreunix. It is not affiliated with,
> endorsed by, or sponsored by Meta. Muse and muse.ai belong to their
> respective owners. No official Meta logos are used.

The interface is in Brazilian Portuguese. Version 0.2.2, Windows x64.

## Download

- Installer: `MUSE-AI-Interface-0.2.2-Setup-x64.exe` (per-user, Inno Setup,
  no admin rights needed)
- Portable: `MUSE-AI-Interface-0.2.2-Portable.zip` (extract to a writable
  folder and run `muse_nexus.exe`)

Both are published on the project page:
https://blog.andreunix.tech/projects/muse-ai-interface/

Verify your download against `SHA256-0.2.2.txt` published next to the files.

## What it does

- **Home** with a guided start: open muse.ai in a dedicated window, connect
  to an already open window, explore the demo, or open your local notes.
- **Conversation** mirrored from the dedicated muse.ai window, with Enter to
  send, Shift+Enter for a new line, drafts preserved on failure and a side
  panel with activity, approvals, identity and weekly quota.
- **Approvals and connectors** with permanent filter labels, counts and read
  states. Approval decisions stay on muse.ai itself, where you confirm them.
- **Tasks and goals** with schedule, new-task requests, goals and feed.
- **Agent and usage** with consumption percentage and notifications.
- **NEXO**, the animated mascot: it reacts to the session state, can float
  over other windows with a transparent background (clicks pass through the
  empty areas), can be dragged, clicked to return to the conversation and
  right-clicked for its menu. Start it directly with `muse_nexus.exe --nexo`.
- **BESTMIND Mini** integrated: local notes search, an interactive globe of
  your notes and their links, source review before anything is sent, projects
  and commands such as `/buscar`, `/fontes`, `/ler`, `/conferir`,
  `/memorizar`, `/decisao` and `/retomar`. Five fictional example notes are
  included so the globe works on first run.
- **Synthetic demo**: a fictional robotics workshop that runs fully in
  memory, with simulated replies and no account. Leaving the demo restores
  the previous screen and drafts.
- **Shortcuts**: F1 to F6 open the six areas in menu order, Ctrl+K searches
  commands, Alt+T opens notifications, Esc closes the command search.
- **Local vault** for optional conversation archiving, with Markdown and JSON
  export and an encrypted `.musebackup` file (AES-256-GCM, PBKDF2-SHA256).

## Using it

1. Install or extract the portable package.
2. To look around without an account, click **Explorar demonstração**
   (Explore demo). Everything there is fictional and local.
3. For your own session, click **Abrir muse.ai** and sign in inside the
   dedicated window (Edge or Chrome required). Use **Conectar** if that
   window is already open. Keep only the tabs you need in that window.
4. The app mirrors the open conversation and forwards your messages to the
   page. Check results on muse.ai. Approvals are confirmed on the site.

Installed data lives in `%LOCALAPPDATA%\MuseNexus`, including the `Notas`
folder, and uninstalling preserves it. In the portable edition, keep
`portable.flag` and the `BESTMIND-Mini` folder next to the executable; to
update, copy the `data` folder and use a fresh folder for the new release.
The full package guide is in [PORTABLE.md](PORTABLE.md) (Portuguese).

Privacy notes: the browser profile stays on your machine, notes are only
sent after you select excerpts, review the preview and confirm, and the app
never sends your whole notes folder. Local history and exports are readable
on disk, so protect the data folder.

## Build from source (Windows)

You need Rust with Cargo and the Windows build tools.

```powershell
$env:RUSTFLAGS = "--remap-path-prefix=$HOME=/local --remap-path-prefix=$PWD=/muse"
$env:CARGO_TARGET_DIR = "$PWD\target\distribuicao"
cargo build --release --locked
cargo test --release --locked
```

The executable lands in `target/distribuicao/release/muse_nexus.exe`.
To regenerate the offline visual proofs, run it with `--prova-visual 1366`,
then `--prova-visual 1920`, then `--prova-visual 1600`, waiting for the app
to exit between runs. Captures replace the same-named PNGs in `docs/visual`.

To build the portable package you also need the BESTMIND 0.4.0 andreunix
portable zip, whose SHA-256 the script verifies:

```powershell
./portable.ps1 -BestMindZip '.\BestMind-0.4.0-portable.zip'
./instalador.ps1 -SkipPortable
```

The installer uses Inno Setup 6 with the Brazilian Portuguese language file,
the NEXO icon and the portable bundle binaries. It does not include your
database or user profile.

## Support the project

The app is free and evolves with community support. If it helps you, consider
buying a coffee: https://www.buymeacoffee.com/andrefixplm
Follow the project on YouTube: https://www.youtube.com/@INOVEWARE

## Known limits

- Interface in Brazilian Portuguese only for now.
- The authenticated connection depends on the muse.ai page layout; if the
  page changes, mirroring may need an update.
- Approval decisions are always confirmed on muse.ai, not in the app.
- The BESTMIND Mini does textual search offline; the full BESTMIND is needed
  for a local graph API server with existing indexes.
- Font licenses are in [assets/fonts](assets/fonts). The product license has
  not been declared yet.
