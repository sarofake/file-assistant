# File Assistant

**Created by Saro** · Version 0.1.0 · Windows desktop app (Tauri v2 + Rust)

File Assistant sorts Midjourney / ImStocker Studio images into subfolders by
the **exact leading symbol prefix** of each image's original prompt —
`_:`, `_!`, `._`, `.._`, `..._`, `...._` and friends each get their own
group, never merged.

It is **100% local and offline**. No uploads, no accounts, no tracking.

## Why this exists

Windows forbids characters like `:` in filenames and strips trailing dots,
so when a Midjourney image is downloaded, a prompt that originally started
with `_:`, `.._` or `...._` loses its symbols in the filename. The original
prompt usually still exists in your ImStocker Studio / Midjourney export log
or inside the image metadata. File Assistant recovers it, extracts the exact
leading prefix, and groups your files by it.

## How prompt recovery works (priority order)

For every `.png`, `.jpg`, `.jpeg` and `.webp` file in the source folder:

1. **Export log (JSON)** — matched first by the UUID Job ID inside the
   filename (e.g. `saro_8f0c5c48-7e04-466a-9c91-62c5b90e200d_0.png`), then by
   filename stem. Columns/fields named `job_id`, `filename` and
   `prompt` / `title` (and close variants like `jobId`, `original_prompt`)
   are recognised automatically.
2. **Embedded metadata** — PNG `tEXt` / `iTXt` / `zTXt` text chunks
   (`prompt`, `parameters`, `Description`, `Comment`, `Title`, `Software`),
   plus a simple XMP description scan for JPEG/WebP.
3. **Filename fallback** — the filename itself, clearly labelled
   *Filename fallback* in the preview because Windows may already have
   sanitised its symbols.

## The exact-prefix rules

- The prefix is every character before the first letter of the recovered
  prompt (leading/trailing whitespace trimmed).
- Comparison is **exact string equality**: `._`, `.._`, `..._` and `...._`
  are four separate groups; so are `_:`, `_!`, `_.` and `_..`.
- A prompt that starts with a letter goes to the `No_Prefix` group.
- Folder names are Windows-safe and collision-free: each symbol is spelled
  out and a short hash is appended, e.g. `._` → `pfx_dot_us_a4b7`,
  `.._` → `pfx_dot_dot_us_0a85`, `No_Prefix` → `Group_No_Prefix`.
  You can edit any folder name before moving; invalid Windows names
  (`\ / : * ? " < > |`, trailing dots, reserved names like `CON`, …) are
  rejected with a clear message.

## Safety

- **Dry run first.** *Scan / Dry Run* only reads. Nothing moves until you
  confirm in the move dialog.
- **Never overwrites.** If `poster.png` already exists in the target
  subfolder, the incoming file becomes `poster_1.png`, `poster_2.png`, …
- **Cross-drive moves** (e.g. `C:\` → `D:\`) fall back to copy + delete.
- **`symbol_map.json`** is written to the destination folder, mapping each
  final folder name back to its exact original prefix. It merges with an
  existing map instead of replacing it.
- **`undo_last_batch.json`** records every `from` → `to` path.
  **Undo Last Batch** moves the files back, never overwrites, and reports
  any missing or blocked files instead of failing silently.

## Run it in the browser first (preview)

Open `preview.html` in any browser. It is the real File Assistant interface
(same HTML/CSS/JS as the app) running with clearly labelled demo data:
scan, group filtering, folder renaming, simulated move and undo all work.
No files are touched. The real Windows app cannot run inside a browser —
the preview exists so you can see and try the UI before building.

## Build and run on Windows

### Prerequisites

1. **Rust** (stable, MSVC toolchain) — install from <https://rustup.rs> and
   keep the default `x86_64-pc-windows-msvc` toolchain.
2. **Node.js LTS** — <https://nodejs.org>
3. **Microsoft C++ Build Tools** — install the
   *“Desktop development with C++”* workload from
   <https://visualstudio.microsoft.com/visual-cpp-build-tools/>
   (Rust's MSVC linker needs it).
4. **WebView2** — preinstalled on Windows 11 and current Windows 10. If it is
   missing, the installer offers the Evergreen bootstrapper, or get it from
   Microsoft's WebView2 download page.

### Commands

From the project root (the folder containing `package.json`):

```powershell
npm install          # installs the Tauri CLI (dev dependency)
npm run tauri dev    # run the app in development mode
npm run tauri build  # build the release .exe + installers
```

### Where the built app appears

```text
src-tauri\target\release\file-assistant.exe                 <- the app itself
src-tauri\target\release\bundle\nsis\File Assistant_0.1.0_x64-setup.exe
src-tauri\target\release\bundle\msi\File Assistant_0.1.0_x64_en-US.msi
```

Share the NSIS `*-setup.exe` if you want to give File Assistant to someone
else; it installs per-user and needs no admin rights.

## How to use

1. **Select Source Folder** — the folder containing your downloaded images.
2. **Load Log JSON** (optional but recommended) — your ImStocker Studio /
   Midjourney export log. This is what restores the true `_:`, `.._`, …
   prefixes. Use **Clear** to unload it.
3. Tick **Include Subfolders** if your images are nested.
4. **Select Destination Folder** — where the sorted subfolders will be
   created. It can be a new empty folder.
5. Click **Scan / Dry Run** and review:
   - Left: one card per exact prefix group, with a checkbox (all ticked by
     default), the exact prefix badge, file count, and an editable
     Windows folder name.
   - Right: the preview table — Filename, Original Prompt, Source
     (Log / Metadata / Filename fallback), Prefix, Target Folder.
     Click a group to filter the table to that prefix; click it again (or
     *Show all*) to clear.
6. Untick any groups you do not want to move, rename folders if you like,
   then **Move Selected Groups** and confirm the counts and destination.
7. Changed your mind? **Undo Last Batch** puts the last batch back.

## Try the sample first (2 minutes)

The `sample/` folder contains 10 tiny test images, a sample JSON log,
and the expected result for every file. Follow `sample/README.md`:
scan `sample/images` with `sample/sample-log.json`, move into a fresh
`sample/sorted-test` folder, check the 8 prefix subfolders plus
`symbol_map.json`, then undo.

## Project structure

```text
file-assistant/
├── preview.html            # runnable browser preview (demo data)
├── src/
│   ├── index.html          # desktop UI layout
│   ├── styles.css          # dark desktop theme
│   └── main.js             # Tauri invoke() calls, state, rendering, demo mode
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json     # "File Assistant", com.saro.file-assistant
│   ├── build.rs
│   ├── capabilities/
│   │   └── default.json    # core:default + dialog:allow-open
│   ├── icons/              # 32x32, 128x128, 128x128@2x, icon.ico
│   └── src/
│       ├── main.rs         # calls lib::run()
│       ├── lib.rs          # Tauri builder + scan/move/undo commands
│       ├── error.rs        # AppError (thiserror)
│       ├── prefix.rs       # exact prefix extraction + Windows-safe encoder
│       ├── metadata.rs     # JSON log loader, PNG/XMP metadata, scanner
│       └── mover.rs        # safe mover, symbol map, undo log
├── sample/                 # sample images + logs for a safe first test
└── package.json
```

## Tests

The core logic carries Rust unit tests (all 9 specification prefix cases,
folder-name uniqueness/Windows-safety, JSON log loading by UUID and CSV rejection, PNG
metadata reading, scanning/grouping, no-overwrite moving, undo round-trip,
missing-file undo reporting, and folder-name validation):

```powershell
cd src-tauri
cargo test
```

---

File Assistant — **Created by Saro**.
