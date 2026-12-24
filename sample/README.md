# File Assistant — sample test data

Created by Saro. Use this folder to test File Assistant safely before
pointing it at your real image library.

## What's here

- `images/` — 10 tiny sample PNGs (solid-colour placeholders).
  - 6 are matched from `sample-log.json` by the UUID Job ID in their filename.
  - 2 carry their prompt in embedded PNG metadata (`Description` / `prompt`).
  - 2 have neither, so they land in `No_Prefix` as *Filename fallback*.
- `sample-log.json` — example ImStocker Studio / Midjourney export log (JSON).
- `sample-filenames.txt` — the expected result for every sample file.

## Try it (2 minutes)

1. Run File Assistant (`npm run tauri dev` from the project root, or the
   installed app).
2. **Select Source Folder** → choose this `sample/images` folder.
3. **Load Log JSON** → choose `sample/sample-log.json`.
4. **Select Destination Folder** → create and choose a new empty folder,
   for example `sample/sorted-test`.
5. Click **Scan / Dry Run**. You should see **10 files in 8 exact prefix
   groups**: `_:`, `_!`, `._`, `.._`, `..._`, `...._`, `_.`, `No_Prefix`.
   Click the `.._` group — the preview table filters to just that file.
6. Click **Move Selected Groups**, check the confirmation, and confirm.
   The destination now contains one subfolder per prefix plus
   `symbol_map.json` (folder name → exact original prefix) and
   `undo_last_batch.json`.
7. Click **Undo Last Batch** — all 10 files return to `sample/images`.

Nothing is ever overwritten: if a file with the same name already exists in
the target subfolder, the incoming file is renamed `name_1.png`,
`name_2.png`, and so on.
