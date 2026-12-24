"use strict";

/*
 * File Assistant — Created by Saro
 *
 * Vanilla frontend for the Tauri v2 desktop app. When the page is opened
 * outside Tauri (plain browser / chat preview) it runs the exact same UI in
 * a clearly labelled demo mode with sample data, so the interface can be
 * tried before downloading the Windows app. Demo mode never touches files.
 *
 * All file names and prompts are rendered with textContent (never
 * innerHTML), so a crafted filename or prompt cannot inject markup.
 */

const tauriInvoke =
  window.__TAURI__ && window.__TAURI__.core ? window.__TAURI__.core.invoke : null;
const IS_TAURI = typeof tauriInvoke === "function";
const IS_DEMO = !IS_TAURI;

const DEMO_SOURCE = "C:\\Images\\Midjourney Downloads";
const DEMO_DEST = "C:\\Images\\Sorted by Prefix";
const DEMO_LOG = "C:\\Images\\imstocker-export-log.json";

/* Windows-safe folder names below are the exact values the Rust encoder
 * (prefix.rs::to_windows_safe_folder) produces for these prefixes. */
const DEMO_FOLDER_NAMES = {
  "_:": "pfx_us_colon_2b88",
  "_!": "pfx_us_bang_6f96",
  "._": "pfx_dot_us_a4b7",
  ".._": "pfx_dot_dot_us_0a85",
  "..._": "pfx_dot_dot_dot_us_aa05",
  "...._": "pfx_dot_dot_dot_dot_us_6278",
  No_Prefix: "Group_No_Prefix",
};

/* [prefix, filename, original prompt, source_type, job_id] */
const DEMO_FILES = [
  ["_:", "saro_8f0c5c48-7e04-466a-9c91-62c5b90e200d_0.png", "_: Abstract Modern social media template, teal gradient waves --ar 4:5", "log", "8f0c5c48-7e04-466a-9c91-62c5b90e200d"],
  ["_:", "saro_8f0c5c48-7e04-466a-9c91-62c5b90e200d_1.png", "_: Abstract Modern social media template, coral geometric shapes --ar 4:5", "log", "8f0c5c48-7e04-466a-9c91-62c5b90e200d"],
  ["_:", "product_launch_poster.png", "_: Minimal product launch poster, soft studio light, copy space", "metadata", null],
  ["_:", "saro_2c41aa90-91bd-4e77-b310-5d6f8a1c9e02_0.png", "_: Luxury perfume advertisement background, gold mist", "log", "2c41aa90-91bd-4e77-b310-5d6f8a1c9e02"],

  ["_!", "saro_7d19c2b4-3a55-4f08-9c21-84e6b0d51a77_0.png", "_! Bold sale announcement template, red and black, huge typography", "log", "7d19c2b4-3a55-4f08-9c21-84e6b0d51a77"],
  ["_!", "neon_city_poster.jpg", "_! Neon city poster, rain reflections, cinematic night", "metadata", null],
  ["_!", "saro_7d19c2b4-3a55-4f08-9c21-84e6b0d51a77_1.png", "_! Bold sale announcement template, yellow burst background", "log", "7d19c2b4-3a55-4f08-9c21-84e6b0d51a77"],

  ["._", "saro_51be07d3-c6a2-4d90-a845-19f3e72b6c40_0.png", "._ Modern social media template, pastel gradient, clean layout", "log", "51be07d3-c6a2-4d90-a845-19f3e72b6c40"],
  ["._", "saro_51be07d3-c6a2-4d90-a845-19f3e72b6c40_1.png", "._ Modern social media template, mint and cream waves", "log", "51be07d3-c6a2-4d90-a845-19f3e72b6c40"],
  ["._", "saro_51be07d3-c6a2-4d90-a845-19f3e72b6c40_2.png", "._ Modern social media template, lavender abstract blobs", "log", "51be07d3-c6a2-4d90-a845-19f3e72b6c40"],
  ["._", "eid_greeting_card.png", "._ Elegant Eid greeting card background, gold crescent and lanterns", "metadata", null],
  ["._", "saro_9aa31f58-0d47-4b6e-8f52-c41d9e07b3a6_0.webp", "._ Ramadan offer banner template, deep green and gold", "log", "9aa31f58-0d47-4b6e-8f52-c41d9e07b3a6"],

  [".._", "saro_1b2c3d4e-5f60-4a7b-8c9d-0e1f2a3b4c5d_0.png", ".._ Pandora landscape, floating islands, bioluminescent forest", "log", "1b2c3d4e-5f60-4a7b-8c9d-0e1f2a3b4c5d"],
  [".._", "saro_1b2c3d4e-5f60-4a7b-8c9d-0e1f2a3b4c5d_1.png", ".._ Pandora landscape at dawn, mist over the valley", "log", "1b2c3d4e-5f60-4a7b-8c9d-0e1f2a3b4c5d"],
  [".._", "mountain_wallpaper.jpg", ".._ Layered mountain wallpaper, purple dusk gradient", "metadata", null],

  ["..._", "saro_63f8d1a9-27c4-4e5b-b902-7a84c6d19f30_0.png", "..._ Forest concept art, ancient trees, god rays through fog", "log", "63f8d1a9-27c4-4e5b-b902-7a84c6d19f30"],
  ["..._", "saro_63f8d1a9-27c4-4e5b-b902-7a84c6d19f30_1.png", "..._ Forest concept art, river bend, painterly style", "log", "63f8d1a9-27c4-4e5b-b902-7a84c6d19f30"],

  ["...._", "saro_aa04e7c1-8b39-4d62-9e15-3f57b8c02d94_0.png", "...._ Deep space template, nebula clouds, star field copy space", "log", "aa04e7c1-8b39-4d62-9e15-3f57b8c02d94"],
  ["...._", "space_banner.png", "...._ Deep space banner, planet horizon, dark blue nebula", "metadata", null],

  ["No_Prefix", "abstract_modern_background.png", "Abstract Modern background, flowing silk waves, blue and violet", "log", null],
  ["No_Prefix", "cozy_reading_corner.jpg", "Cozy reading corner by a rainy window, warm lamp light", "metadata", null],
  ["No_Prefix", "winter_morning_walk.png", "winter_morning_walk", "filename_fallback", null],
  ["No_Prefix", "dhaka_city_evening.webp", "dhaka_city_evening", "filename_fallback", null],
];

const SOURCE_LABELS = {
  log: "Log",
  metadata: "Metadata",
  filename_fallback: "Filename fallback",
};

const state = {
  sourceDir: "",
  destRoot: "",
  logPath: "",
  recursive: false,
  groupBy: "prefix", // "prefix" (default) or "suffix"
  groups: [], // {original_prefix, safe_folder_name, folderName, selected, count, files[]}
  filterPrefix: null,
  busy: false,
  canUndo: false,
  demoSnapshot: null, // groups before a simulated move, for simulated undo
  demoMovedCount: 0,
};

const $ = (id) => document.getElementById(id);
const els = {
  modeBadge: $("modeBadge"),
  demoBanner: $("demoBanner"),
  sourcePath: $("sourcePath"),
  destPath: $("destPath"),
  logPath: $("logPath"),
  recursiveToggle: $("recursiveToggle"),
  groupBySelect: $("groupBySelect"),
  prefixGroupHeader: $("prefixGroupHeader"),
  pickSourceBtn: $("pickSourceBtn"),
  pickDestBtn: $("pickDestBtn"),
  pickLogBtn: $("pickLogBtn"),
  clearLogBtn: $("clearLogBtn"),
  scanBtn: $("scanBtn"),
  scanBtnLabel: $("scanBtnLabel"),
  statFiles: $("statFiles"),
  statGroups: $("statGroups"),
  statSelectedFiles: $("statSelectedFiles"),
  statSelectedGroups: $("statSelectedGroups"),
  groupsList: $("groupsList"),
  groupsEmpty: $("groupsEmpty"),
  selectAllBtn: $("selectAllBtn"),
  selectNoneBtn: $("selectNoneBtn"),
  filterLabel: $("filterLabel"),
  clearFilterBtn: $("clearFilterBtn"),
  tableBody: $("tableBody"),
  tableEmpty: $("tableEmpty"),
  moveBtn: $("moveBtn"),
  undoBtn: $("undoBtn"),
  statusBar: $("statusBar"),
  statusText: $("statusText"),
  modalOverlay: $("modalOverlay"),
  modalSummary: $("modalSummary"),
  modalGroups: $("modalGroups"),
  modalDest: $("modalDest"),
  modalCancelBtn: $("modalCancelBtn"),
  modalConfirmBtn: $("modalConfirmBtn"),
};

/* ---------------- helpers ---------------- */

function makeEl(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = text;
  return node;
}

function setStatus(message, kind) {
  els.statusText.textContent = message;
  els.statusBar.className = "status-bar status-" + (kind || "info");
}

function setBusy(busy, label) {
  state.busy = busy;
  els.scanBtnLabel.textContent = busy && label ? label : "Scan / Dry Run";
  renderActions();
}

function plural(count, singular, pluralForm) {
  return count + " " + (count === 1 ? singular : pluralForm || singular + "s");
}

/* Mirror of prefix.rs::validate_folder_name so problems are caught while
 * typing; the Rust side validates again before anything moves. */
function validateFolderName(name) {
  if (!name) return "Folder name cannot be empty.";
  if (name !== name.trim()) return "Folder name cannot start or end with a space.";
  if (name === "." || name === "..") return "That folder name is not allowed.";
  if (name.endsWith(".")) return "Folder name cannot end with a dot (Windows strips trailing dots).";
  const forbidden = '\\/:*?"<>|';
  for (const ch of name) {
    if (forbidden.includes(ch)) {
      return 'Folder name contains "' + ch + '", which Windows does not allow in folder names.';
    }
    if (ch.charCodeAt(0) < 32) return "Folder name contains a control character.";
  }
  const stem = name.split(".")[0].toUpperCase();
  const reserved = ["CON", "PRN", "AUX", "NUL"];
  for (let i = 1; i <= 9; i += 1) reserved.push("COM" + i, "LPT" + i);
  if (reserved.includes(stem)) return "That is a reserved Windows device name.";
  if (name.length > 200) return "Folder name is too long (200 characters maximum).";
  return null;
}

function selectedGroups() {
  return state.groups.filter((g) => g.selected && g.files.length > 0);
}

/* Destination fallback: when no destination folder is selected, group
 * folders are created inside the source folder itself. */
function effectiveDestRoot() {
  return state.destRoot || state.sourceDir;
}

function normalizePath(path) {
  return String(path).replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
}

function isSameOrInside(parent, child) {
  const p = normalizePath(parent);
  const c = normalizePath(child);
  return c === p || c.startsWith(p + "\\");
}

function folderNameProblems() {
  const problems = [];
  const seen = new Map();
  for (const group of selectedGroups()) {
    const error = validateFolderName(group.folderName);
    if (error) problems.push({ group, error });
    const key = group.folderName.toLowerCase();
    if (seen.has(key)) {
      problems.push({
        group,
        error:
          'Another selected group also uses the folder "' + group.folderName +
          '". Give each prefix group its own folder name.',
      });
    } else {
      seen.set(key, group);
    }
  }
  return problems;
}

/* ---------------- demo data ---------------- */

function buildDemoGroups() {
  const order = ["_:", "_!", "._", ".._", "..._", "...._", "No_Prefix"];
  const byPrefix = new Map();
  for (const prefix of order) {
    byPrefix.set(prefix, {
      original_prefix: prefix,
      safe_folder_name: DEMO_FOLDER_NAMES[prefix],
      folderName: DEMO_FOLDER_NAMES[prefix],
      selected: true,
      count: 0,
      files: [],
    });
  }
  for (const [prefix, filename, prompt, sourceType, jobId] of DEMO_FILES) {
    const group = byPrefix.get(prefix);
    group.files.push({
      source_path: DEMO_SOURCE + "\\" + filename,
      filename,
      original_prompt: prompt,
      source_type: sourceType,
      job_id: jobId,
      original_prefix: prefix,
      safe_folder_name: DEMO_FOLDER_NAMES[prefix],
    });
    group.count = group.files.length;
  }
  return order.map((prefix) => byPrefix.get(prefix));
}

function normaliseGroups(rawGroups) {
  return (rawGroups || []).map((g) => ({
    original_prefix: g.original_prefix,
    safe_folder_name: g.safe_folder_name,
    folderName: g.safe_folder_name,
    selected: true,
    count: g.count,
    files: g.files || [],
  }));
}

/* ---------------- rendering ---------------- */

function renderPaths() {
  els.sourcePath.value = state.sourceDir;
  els.destPath.value = state.destRoot;
  els.logPath.value = state.logPath;
  els.recursiveToggle.checked = state.recursive;
  els.groupBySelect.value = state.groupBy;
  els.groupBySelect.disabled = state.busy;
  els.clearLogBtn.disabled = state.busy || !state.logPath;
}

function renderStats() {
  const totalFiles = state.groups.reduce((sum, g) => sum + g.files.length, 0);
  const chosen = selectedGroups();
  const chosenFiles = chosen.reduce((sum, g) => sum + g.files.length, 0);
  els.statFiles.textContent = String(totalFiles);
  els.statGroups.textContent = String(state.groups.length);
  els.statSelectedFiles.textContent = String(chosenFiles);
  els.statSelectedGroups.textContent = String(chosen.length);
}

function renderGroups() {
  els.groupsList.replaceChildren();
  els.groupsEmpty.hidden = state.groups.length > 0;
  const problems = new Map(folderNameProblems().map((p) => [p.group, p.error]));

  for (const group of state.groups) {
    const card = makeEl("div", "group-card");
    if (state.filterPrefix === group.original_prefix) card.classList.add("is-filtered");
    if (!group.selected) card.classList.add("is-unselected");

    const top = makeEl("div", "group-top");
    const checkbox = document.createElement("input");
    checkbox.type = "checkbox";
    checkbox.checked = group.selected;
    checkbox.setAttribute(
      "aria-label",
      "Select prefix group " + group.original_prefix + " for moving"
    );
    checkbox.addEventListener("click", (event) => event.stopPropagation());
    checkbox.addEventListener("change", () => {
      group.selected = checkbox.checked;
      renderAll();
    });

    const badge = makeEl(
      "button",
      "prefix-badge" + (group.original_prefix === "No_Prefix" ? " is-no-prefix" : ""),
      group.original_prefix
    );
    badge.type = "button";
    badge.title = "Filter the preview to this exact prefix";
    badge.addEventListener("click", (event) => {
      event.stopPropagation();
      toggleFilter(group.original_prefix);
    });

    const count = makeEl("span", "group-count", plural(group.files.length, "file"));
    const hint = makeEl(
      "span",
      "group-filter-hint",
      state.filterPrefix === group.original_prefix ? "Filtering — click to clear" : "Click to filter"
    );
    top.append(checkbox, badge, count, hint);

    const folderRow = makeEl("div", "group-folder-row");
    const label = makeEl("label", null, "Folder");
    const input = document.createElement("input");
    input.type = "text";
    input.value = group.folderName;
    input.spellcheck = false;
    input.setAttribute(
      "aria-label",
      "Windows folder name for prefix " + group.original_prefix
    );
    const error = problems.get(group);
    if (error) input.classList.add("is-invalid");
    input.addEventListener("click", (event) => event.stopPropagation());
    input.addEventListener("input", () => {
      group.folderName = input.value;
      const problem = validateFolderName(group.folderName);
      input.classList.toggle("is-invalid", Boolean(problem));
      const errorNode = card.querySelector(".group-error");
      if (errorNode) {
        errorNode.textContent = problem || "";
        errorNode.hidden = !problem;
      }
      renderTable();
      renderActions();
    });
    folderRow.append(label, input);

    const errorNode = makeEl("p", "group-error", error || "");
    errorNode.hidden = !error;

    card.append(top, folderRow, errorNode);
    card.addEventListener("click", () => toggleFilter(group.original_prefix));
    els.groupsList.appendChild(card);
  }
}

function visibleFiles() {
  const rows = [];
  for (const group of state.groups) {
    if (state.filterPrefix && group.original_prefix !== state.filterPrefix) continue;
    for (const file of group.files) rows.push({ group, file });
  }
  return rows;
}

function renderTable() {
  const rows = visibleFiles();
  els.tableBody.replaceChildren();
  els.tableEmpty.hidden = rows.length > 0;
  els.clearFilterBtn.hidden = !state.filterPrefix;
  const modeWord = state.groupBy === "suffix" ? "suffix" : "prefix";
  els.prefixGroupHeader.textContent = state.groupBy === "suffix" ? "Suffix" : "Prefix";
  els.filterLabel.textContent = state.filterPrefix
    ? "Showing " + plural(rows.length, "file") + " with exact " + modeWord + " " + state.filterPrefix +
      ". Click the group again to show all."
    : "Showing all " + plural(rows.length, "file") + ". Click a " + modeWord + " group to filter.";

  for (const { group, file } of rows) {
    const tr = document.createElement("tr");

    const filenameCell = makeEl("td", "cell-filename");
    filenameCell.appendChild(makeEl("span", null, file.filename));
    if (file.job_id) {
      filenameCell.appendChild(makeEl("span", "cell-job", "Job " + file.job_id));
    }

    const promptCell = makeEl("td", "cell-prompt", file.original_prompt);

    const sourceCell = document.createElement("td");
    sourceCell.appendChild(
      makeEl(
        "span",
        "source-pill source-" + file.source_type,
        SOURCE_LABELS[file.source_type] || file.source_type
      )
    );

    const prefixCell = document.createElement("td");
    prefixCell.appendChild(
      makeEl(
        "span",
        "prefix-chip" + (file.original_prefix === "No_Prefix" ? " is-no-prefix" : ""),
        file.original_prefix
      )
    );

    const targetCell = makeEl("td", "cell-target", group.folderName || "(invalid folder name)");

    tr.append(filenameCell, promptCell, sourceCell, prefixCell, targetCell);
    els.tableBody.appendChild(tr);
  }
}

function renderActions() {
  const chosen = selectedGroups();
  const chosenFiles = chosen.reduce((sum, g) => sum + g.files.length, 0);
  const problems = folderNameProblems();
  const dest = effectiveDestRoot();
  els.moveBtn.disabled =
    state.busy || chosen.length === 0 || problems.length > 0 || !dest;
  els.moveBtn.textContent =
    chosenFiles > 0
      ? "Move Selected Groups (" + plural(chosenFiles, "file") + ")"
      : "Move Selected Groups";
  els.undoBtn.disabled = state.busy || !state.canUndo || !dest;
  els.scanBtn.disabled = state.busy;
  els.pickSourceBtn.disabled = state.busy;
  els.pickDestBtn.disabled = state.busy;
  els.pickLogBtn.disabled = state.busy;
  els.selectAllBtn.disabled = state.busy || state.groups.length === 0;
  els.selectNoneBtn.disabled = state.busy || state.groups.length === 0;
  els.clearLogBtn.disabled = state.busy || !state.logPath;
  els.groupBySelect.disabled = state.busy;
}

function renderAll() {
  renderPaths();
  renderStats();
  renderGroups();
  renderTable();
  renderActions();
}

function toggleFilter(prefix) {
  state.filterPrefix = state.filterPrefix === prefix ? null : prefix;
  renderGroups();
  renderTable();
}

/* ---------------- native pickers (Tauri) ---------------- */

async function pickWithDialog(options) {
  const result = await tauriInvoke("plugin:dialog|open", { options });
  if (result === null || result === undefined) return null; // user cancelled
  return Array.isArray(result) ? result[0] || null : result;
}

async function pickFolder(kind) {
  if (IS_DEMO) {
    setStatus(
      "Preview mode: the native folder picker only exists in the Windows app, so the demo " +
        (kind === "source" ? "source" : "destination") +
        " path is prefilled. Scan, filtering, folder renaming, Move and Undo all work here with demo data.",
      "info"
    );
    return;
  }
  try {
    const picked = await pickWithDialog({
      directory: true,
      multiple: false,
      title:
        kind === "source"
          ? "Select the source folder containing your images"
          : "Select the destination folder for sorted subfolders",
    });
    if (!picked) {
      setStatus("Folder selection cancelled.", "info");
      return;
    }
    if (kind === "source") {
      state.sourceDir = picked;
      setStatus("Source folder selected. Run Scan / Dry Run when ready.", "info");
    } else {
      state.destRoot = picked;
      state.canUndo = true; // an undo log may already exist there; Rust reports clearly if not
      setStatus("Destination folder selected.", "info");
    }
    renderAll();
  } catch (error) {
    setStatus("Could not open the folder picker: " + String(error), "error");
  }
}

async function pickLog() {
  if (IS_DEMO) {
    state.logPath = DEMO_LOG;
    renderAll();
    setStatus("Demo log loaded: imstocker-export-log.json (sample data).", "info");
    return;
  }
  try {
    const picked = await pickWithDialog({
      directory: false,
      multiple: false,
      title: "Select the ImStocker Studio / Midjourney export log",
      filters: [{ name: "Export log (JSON)", extensions: ["json"] }],
    });
    if (!picked) {
      setStatus("Log selection cancelled.", "info");
      return;
    }
    state.logPath = picked;
    renderAll();
    setStatus("Log file loaded. It will be matched by Job ID first, then filename.", "info");
  } catch (error) {
    setStatus("Could not open the log picker: " + String(error), "error");
  }
}

/* ---------------- scan ---------------- */

function wait(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function runScan(options) {
  const quiet = options && options.quiet;
  if (IS_DEMO) {
    if (!quiet) {
      setBusy(true, "Scanning…");
      setStatus("Scanning demo folder and recovering original prompts…", "busy");
      await wait(520);
    }
    state.groups = buildDemoGroups();
    state.filterPrefix = null;
    state.demoSnapshot = null;
    setBusy(false);
    renderAll();
    const total = state.groups.reduce((sum, g) => sum + g.files.length, 0);
    setStatus(
      "Preview scan complete: " + plural(total, "file") + " in " +
        plural(state.groups.length, "exact prefix group") +
        " (_:, _!, ._, .._, ..._, ...._ and No_Prefix stay separate). " +
        "Click a group to filter, edit a folder name, then try Move Selected Groups.",
      "success"
    );
    return;
  }

  if (!state.sourceDir) {
    setStatus("Select a source folder first, then run Scan / Dry Run.", "error");
    return;
  }
  setBusy(true, "Scanning…");
  setStatus("Scanning " + state.sourceDir + " and recovering original prompts…", "busy");
  try {
    const result = await tauriInvoke("scan_folder", {
      sourceDir: state.sourceDir,
      logPath: state.logPath || null,
      recursive: state.recursive,
      groupBy: state.groupBy,
    });
    state.groups = normaliseGroups(result.groups);
    state.filterPrefix = null;
    renderAll();
    if (result.total_files === 0) {
      setStatus(
        "Scan complete: no PNG, JPG, JPEG or WebP images were found in that folder" +
          (state.recursive ? " (including subfolders)." : ". Tick Include Subfolders to search deeper."),
        "info"
      );
    } else {
      const modeWord = state.groupBy === "suffix" ? "suffix" : "prefix";
      setStatus(
        "Scan complete (dry run — nothing moved): " + plural(result.total_files, "file") +
          " in " + plural(result.group_count, "exact " + modeWord + " group") +
          ". Review the groups, then Move Selected Groups.",
        "success"
      );
    }
  } catch (error) {
    setStatus("Scan failed: " + String(error), "error");
  } finally {
    setBusy(false);
    renderAll();
  }
}

/* ---------------- move & undo ---------------- */

function openMoveModal() {
  const chosen = selectedGroups();
  if (chosen.length === 0) return;
  const problems = folderNameProblems();
  if (problems.length > 0) {
    setStatus(problems[0].error, "error");
    return;
  }
  const destRoot = effectiveDestRoot();
  if (!destRoot) {
    setStatus("Select a source folder or a destination folder before moving files.", "error");
    return;
  }
  const fileCount = chosen.reduce((sum, g) => sum + g.files.length, 0);
  const modeWord = state.groupBy === "suffix" ? "suffix" : "prefix";
  els.modalSummary.textContent =
    "Move " + plural(fileCount, "file") + " from " + plural(chosen.length, modeWord + " group") +
    " into the subfolders below?" +
    (IS_DEMO ? " This preview simulates the move with demo data — no real files are touched." : "");

  els.modalGroups.replaceChildren();
  for (const group of chosen) {
    const row = makeEl("div", "modal-group-row");
    row.appendChild(
      makeEl(
        "span",
        "prefix-badge" + (group.original_prefix === "No_Prefix" ? " is-no-prefix" : ""),
        group.original_prefix
      )
    );
    row.appendChild(makeEl("span", "modal-folder", group.folderName));
    row.appendChild(makeEl("span", "modal-count", plural(group.files.length, "file")));
    els.modalGroups.appendChild(row);
  }
  els.modalDest.textContent = state.destRoot
    ? destRoot
    : destRoot + " (source folder — no destination selected)";
  els.modalConfirmBtn.textContent = IS_DEMO ? "Simulate move" : "Move files";
  els.modalOverlay.hidden = false;
  els.modalConfirmBtn.focus();
}

function closeMoveModal() {
  els.modalOverlay.hidden = true;
}

async function confirmMove() {
  closeMoveModal();
  const chosen = selectedGroups();
  const fileCount = chosen.reduce((sum, g) => sum + g.files.length, 0);
  const destRoot = effectiveDestRoot();

  if (IS_DEMO) {
    setBusy(true);
    setStatus("Simulating move of " + plural(fileCount, "demo file") + "…", "busy");
    await wait(650);
    state.demoSnapshot = state.groups;
    state.demoMovedCount = fileCount;
    const chosenPrefixes = new Set(chosen.map((g) => g.original_prefix));
    state.groups = state.groups.filter((g) => !chosenPrefixes.has(g.original_prefix));
    if (state.filterPrefix && chosenPrefixes.has(state.filterPrefix)) {
      state.filterPrefix = null;
    }
    state.canUndo = true;
    setBusy(false);
    renderAll();
    setStatus(
      "Preview move simulated: " + plural(fileCount, "file") + " from " +
        plural(chosen.length, "group") + " would move into " + destRoot +
        ", with symbol_map.json and undo_last_batch.json written there. " +
        "Try Undo Last Batch to bring them back.",
      "success"
    );
    return;
  }

  setBusy(true);
  setStatus("Moving " + plural(fileCount, "file") + "…", "busy");
  try {
    const summary = await tauriInvoke("apply_moves", {
      groups: chosen.map((g) => ({
        original_prefix: g.original_prefix,
        folder_name: g.folderName,
        source_paths: g.files.map((f) => f.source_path),
      })),
      destRoot,
    });
    state.canUndo = true;
    let message =
      "Moved " + plural(summary.moved_count, "file") + " from " +
      plural(summary.groups_moved, "group") + " into " + summary.dest_root +
      ". symbol_map.json and undo_last_batch.json were written there.";
    if (summary.skipped_count > 0) {
      message +=
        " Skipped " + plural(summary.skipped_count, "file") + ": " +
        (summary.errors || []).slice(0, 3).join(" ");
    }
    setStatus(message, summary.skipped_count > 0 ? "info" : "success");
    // Rescan so the preview reflects what is actually left in the source.
    const keepStatus = els.statusText.textContent;
    const keepKind = summary.skipped_count > 0 ? "info" : "success";
    await runScan({ quiet: true });
    // When the destination is the source folder, moved files now live in
    // its new group subfolders. Hide them from the fresh scan so they are
    // not offered for moving a second time.
    if (destRoot && state.sourceDir && isSameOrInside(state.sourceDir, destRoot)) {
      const movedFolders = chosen.map(
        (g) => normalizePath(destRoot) + "\\" + normalizePath(g.folderName) + "\\"
      );
      state.groups = state.groups
        .map((g) => {
          const files = g.files.filter(
            (f) => !movedFolders.some((prefix) => normalizePath(f.source_path).startsWith(prefix))
          );
          return { ...g, files, count: files.length };
        })
        .filter((g) => g.files.length > 0);
      renderAll();
    }
    setStatus(keepStatus, keepKind);
  } catch (error) {
    setStatus("Move failed: " + String(error), "error");
  } finally {
    setBusy(false);
    renderAll();
  }
}

async function runUndo() {
  if (IS_DEMO) {
    if (!state.demoSnapshot) {
      setStatus("Nothing to undo in this preview yet — simulate a move first.", "info");
      return;
    }
    setBusy(true);
    setStatus("Simulating undo…", "busy");
    await wait(550);
    state.groups = state.demoSnapshot;
    state.demoSnapshot = null;
    state.filterPrefix = null;
    state.canUndo = false;
    setBusy(false);
    renderAll();
    setStatus(
      "Preview undo simulated: " + plural(state.demoMovedCount, "file") +
        " restored to " + state.sourceDir + ". In the Windows app, Undo Last Batch " +
        "reads undo_last_batch.json and moves the real files back.",
      "success"
    );
    return;
  }

  const destRoot = effectiveDestRoot();
  if (!destRoot) {
    setStatus("Select the folder that contains undo_last_batch.json first.", "error");
    return;
  }
  setBusy(true);
  setStatus("Undoing the last batch from " + destRoot + "…", "busy");
  try {
    const summary = await tauriInvoke("undo_last_batch", { destRoot });
    let message = "Undo complete: restored " + plural(summary.restored_count, "file") + ".";
    if (summary.skipped_count > 0) {
      message +=
        " Skipped " + plural(summary.skipped_count, "file") + "." +
        (summary.missing && summary.missing.length
          ? " Missing: " + summary.missing.slice(0, 3).join(", ")
          : "") +
        ((summary.errors || []).length ? " " + summary.errors.slice(0, 2).join(" ") : "");
    }
    const kind = summary.skipped_count > 0 ? "info" : "success";
    if (summary.skipped_count === 0) state.canUndo = false;
    setStatus(message, kind);
    if (state.sourceDir) {
      await runScan({ quiet: true });
      setStatus(message, kind);
    }
  } catch (error) {
    setStatus("Undo failed: " + String(error), "error");
  } finally {
    setBusy(false);
    renderAll();
  }
}

/* ---------------- wiring ---------------- */

els.pickSourceBtn.addEventListener("click", () => pickFolder("source"));
els.pickDestBtn.addEventListener("click", () => pickFolder("dest"));
els.pickLogBtn.addEventListener("click", pickLog);
els.clearLogBtn.addEventListener("click", () => {
  state.logPath = "";
  renderAll();
  setStatus(
    IS_DEMO
      ? "Demo log cleared. Prompts would then come from PNG metadata, then the filename. Load Log JSON brings the demo log back."
      : "Log cleared. Prompts will come from embedded metadata, then the filename.",
    "info"
  );
});
els.recursiveToggle.addEventListener("change", () => {
  state.recursive = els.recursiveToggle.checked;
  setStatus(
    state.recursive
      ? "Include Subfolders is on: the next scan searches nested folders too."
      : "Include Subfolders is off: the next scan only reads the top folder.",
    "info"
  );
});
els.groupBySelect.addEventListener("change", () => {
  if (IS_DEMO) {
    els.groupBySelect.value = state.groupBy;
    setStatus("Suffix grouping is available in the desktop app; this preview uses demo prefix groups.", "info");
    return;
  }
  state.groupBy = els.groupBySelect.value === "suffix" ? "suffix" : "prefix";
  state.filterPrefix = null;
  if (state.sourceDir && state.groups.length > 0) {
    runScan();
    return;
  }
  state.groups = [];
  renderAll();
  setStatus(
    state.groupBy === "suffix"
      ? "Group by Suffix selected. Run Scan / Dry Run to group by exact trailing symbol suffix."
      : "Group by Prefix selected. Run Scan / Dry Run to group by exact leading symbol prefix.",
    "info"
  );
});
els.scanBtn.addEventListener("click", () => runScan());
els.selectAllBtn.addEventListener("click", () => {
  state.groups.forEach((g) => { g.selected = true; });
  renderAll();
});
els.selectNoneBtn.addEventListener("click", () => {
  state.groups.forEach((g) => { g.selected = false; });
  renderAll();
});
els.clearFilterBtn.addEventListener("click", () => {
  state.filterPrefix = null;
  renderGroups();
  renderTable();
});
els.moveBtn.addEventListener("click", openMoveModal);
els.undoBtn.addEventListener("click", runUndo);
els.modalCancelBtn.addEventListener("click", closeMoveModal);
els.modalConfirmBtn.addEventListener("click", confirmMove);
els.modalOverlay.addEventListener("click", (event) => {
  if (event.target === els.modalOverlay) closeMoveModal();
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !els.modalOverlay.hidden) closeMoveModal();
});

/* ---------------- start ---------------- */

if (IS_DEMO) {
  state.sourceDir = DEMO_SOURCE;
  state.destRoot = DEMO_DEST;
  state.logPath = DEMO_LOG;
  els.demoBanner.hidden = false;
  els.modeBadge.textContent = "Preview — demo data";
  els.modeBadge.classList.add("is-demo");
  renderAll();
  runScan({ quiet: true });
} else {
  renderAll();
  setStatus(
    "Ready. Select a source folder, optionally load your ImStocker / Midjourney log, then Scan / Dry Run.",
    "info"
  );
}
