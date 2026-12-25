// VoltCare v3.0 — Complete Windows 11 Fluent Design PC Manager Alternative
// Author: YounesBDz (https://github.com/YounesBDz)
// Repository: https://github.com/YounesBDz/voltcare
// License: MIT

const invoke = window.__TAURI__?.core?.invoke;

const state = {
  isAdmin: false,
  miniMode: false,
  cpuHistory: [],
  ramHistory: [],
  junkReport: null,
  selectedJunkCats: new Set(["user-temp", "system-temp", "recycle-bin", "chrome-cache", "edge-cache", "brave-cache", "crash-dumps"]),
  customRules: [],
  lastHealthText: "",
  currentDiskParent: null,
  installedApps: [],
  startupEntries: [],
  processes: [],
  logs: [],
};

const FX_RATES = { USD: 1.0, EUR: 0.92, GBP: 0.79, MAD: 9.85, DZD: 134.5, JPY: 154.0, CAD: 1.38 };

function $(id) { return document.getElementById(id); }

function esc(s) {
  return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

function showToast(msg, type = "ok") {
  const c = $("toast-container");
  const el = document.createElement("div");
  el.className = `toast ${type}`;
  el.textContent = msg;
  c.appendChild(el);
  setTimeout(() => { el.style.opacity = "0"; setTimeout(() => el.remove(), 220); }, 3200);
}

function logOp(status, tag, msg) {
  const ts = new Date().toLocaleTimeString();
  const text = `[${ts}] [${tag}] ${msg}`;
  state.logs.push(text);
  const box = $("activity-log");
  if (box) {
    const line = document.createElement("div");
    line.className = `log-line ${status}`;
    line.textContent = text;
    box.appendChild(line);
    box.scrollTop = box.scrollHeight;
  }
}

function setBtnLoading(id, loading, text) {
  const btn = $(id);
  if (!btn) return;
  const sp = btn.querySelector(".spinner");
  const lb = btn.querySelector(".btn-label");
  if (loading) {
    btn.disabled = true;
    if (!btn.dataset.orig && lb) btn.dataset.orig = lb.textContent;
    if (sp) sp.classList.remove("hidden");
    if (lb && text) lb.textContent = text;
  } else {
    btn.disabled = false;
    if (sp) sp.classList.add("hidden");
    if (lb && btn.dataset.orig) lb.textContent = btn.dataset.orig;
  }
}

// Theme Toggle
function applyTheme(theme) {
  document.documentElement.setAttribute("data-theme", theme);
  localStorage.setItem("voltcare_theme", theme);
  $("btn-theme-toggle").textContent = theme === "dark" ? "Light Theme" : "Dark Theme";
  drawChart();
}
applyTheme(localStorage.getItem("voltcare_theme") || "dark");
$("btn-theme-toggle").addEventListener("click", () => {
  const cur = document.documentElement.getAttribute("data-theme");
  applyTheme(cur === "dark" ? "light" : "dark");
});

// Mini Floating Toolbar Mode
async function toggleMiniMode(mini) {
  if (!invoke) return;
  try {
    await invoke("set_mini_mode", { mini });
    state.miniMode = mini;
    $("app-shell").classList.toggle("hidden", mini);
    $("mini-toolbar").classList.toggle("hidden", !mini);
  } catch (e) { showToast(String(e), "error"); }
}
$("btn-mini-mode").addEventListener("click", () => toggleMiniMode(true));
$("btn-tool-mini").addEventListener("click", () => toggleMiniMode(true));
$("btn-mini-expand").addEventListener("click", () => toggleMiniMode(false));
$("btn-mini-boost").addEventListener("click", () => runBoost("btn-mini-boost"));

// Navigation
function switchView(view) {
  document.querySelectorAll(".nav-btn").forEach((b) => b.classList.toggle("active", b.dataset.view === view));
  document.querySelectorAll(".view").forEach((v) => v.classList.toggle("active", v.id === `view-${view}`));
  const titles = {
    dashboard: "Dashboard",
    optimize: "PC Optimization",
    health: "System Health Check",
    storage: "Storage Management",
    apps: "Application Management",
    security: "Security & Protection",
    repair: "Windows Repair & Restore",
    toolbox: "Windows Toolbox",
    logs: "Operation Logs & Schedule",
  };
  $("page-title").textContent = titles[view] || "VoltCare";

  if (view === "optimize") { loadCustomRules(); if (!state.junkReport) scanJunk("btn-junk-scan"); }
  if (view === "storage") { loadStorageSense(); loadQuickPaths(); }
  if (view === "apps") { if (state.installedApps.length === 0) loadInstalledApps(); loadStartup(); loadProcesses(); }
  if (view === "security") loadSecurity();
  if (view === "repair") loadRestorePoints();
  if (view === "logs") loadSchedule();
}
document.querySelectorAll(".nav-btn").forEach((b) => b.addEventListener("click", () => switchView(b.dataset.view)));
document.querySelectorAll("[data-jump]").forEach((b) => b.addEventListener("click", () => switchView(b.dataset.jump)));

// Subtabs
document.querySelectorAll("#storage-subtabs .filter-pill").forEach((b) => {
  b.addEventListener("click", () => {
    document.querySelectorAll("#storage-subtabs .filter-pill").forEach((p) => p.classList.remove("active"));
    document.querySelectorAll("#view-storage .subtab").forEach((t) => t.classList.remove("active"));
    b.classList.add("active");
    $(`stab-${b.dataset.stab}`).classList.add("active");
  });
});
document.querySelectorAll("#apps-subtabs .filter-pill").forEach((b) => {
  b.addEventListener("click", () => {
    document.querySelectorAll("#apps-subtabs .filter-pill").forEach((p) => p.classList.remove("active"));
    document.querySelectorAll("#view-apps .subtab").forEach((t) => t.classList.remove("active"));
    b.classList.add("active");
    $(`atab-${b.dataset.atab}`).classList.add("active");
  });
});

// Live Canvas Chart
function drawChart() {
  const canvas = $("perf-chart");
  if (!canvas) return;
  const ctx = canvas.getContext("2d");
  const w = canvas.width, h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  const isLight = document.documentElement.getAttribute("data-theme") === "light";
  ctx.strokeStyle = isLight ? "rgba(15,23,42,0.08)" : "rgba(148,163,184,0.12)";
  ctx.lineWidth = 1;
  for (let i = 1; i <= 3; i++) {
    const y = (h / 4) * i;
    ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w, y); ctx.stroke();
  }

  const plot = (arr, color) => {
    if (arr.length < 2) return;
    ctx.strokeStyle = color;
    ctx.lineWidth = 2.2;
    ctx.beginPath();
    arr.forEach((v, i) => {
      const x = (i / Math.max(1, 29)) * w;
      const y = h - (Math.min(100, Math.max(0, v)) / 100) * (h - 14) - 7;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    });
    ctx.stroke();
  };
  plot(state.cpuHistory, isLight ? "#0078D4" : "#38BDF8");
  plot(state.ramHistory, "#10B981");
}

// 1. Dashboard Live Telemetry
async function refreshDashboard() {
  if (!invoke) return;
  try {
    const d = await invoke("get_dashboard");
    state.isAdmin = d.is_admin;
    $("live-clock").textContent = d.timestamp;
    $("page-subtitle").textContent = `${d.computer_name} · ${d.os_name} · ${d.cpu_cores} Threads`;

    $("mini-ram").textContent = `${d.ram_pct}%`;
    $("mini-cpu").textContent = `${Math.round(d.cpu_usage_pct)}%`;

    const pill = $("admin-pill");
    $("admin-pill-text").textContent = d.is_admin ? "Administrator" : "Standard Mode";
    pill.className = `status-pill ${d.is_admin ? "ok" : "warn"}`;
    $("btn-relaunch-admin").classList.toggle("hidden", d.is_admin);

    $("health-score").textContent = d.health_score;
    $("health-ring").className = `score-ring ${d.health_score >= 80 ? "" : d.health_score >= 55 ? "mid" : "low"}`;
    $("hero-rec").textContent = d.recommendations[0] || "System healthy.";

    $("d-cpu-val").textContent = `${d.cpu_usage_pct.toFixed(1)}%`;
    $("d-cpu-cores").textContent = `${d.cpu_cores}T`;
    $("d-cpu-bar").style.width = `${Math.min(100, d.cpu_usage_pct)}%`;
    $("d-cpu-name").textContent = d.cpu_name;

    $("d-ram-val").textContent = d.ram_used_fmt;
    $("d-ram-pct").textContent = `${d.ram_pct}%`;
    $("d-ram-bar").style.width = `${Math.min(100, d.ram_pct)}%`;
    $("d-ram-foot").textContent = `${d.ram_free_fmt} free / ${d.ram_total_fmt}`;

    if (d.drives.length > 0) {
      const c = d.drives[0];
      $("d-disk-val").textContent = c.free_fmt;
      $("d-disk-pct").textContent = `${c.used_pct}%`;
      $("d-disk-bar").style.width = `${c.used_pct}%`;
      $("d-disk-foot").textContent = `${c.mount} free of ${c.total_fmt}`;
    }

    const totalNet = d.net_rx_kbs + d.net_tx_kbs;
    $("d-net-val").textContent = totalNet >= 1024 ? `${(totalNet / 1024).toFixed(1)} MB/s` : `${totalNet.toFixed(1)} KB/s`;
    $("d-net-foot").textContent = `Down ${d.net_rx_kbs.toFixed(0)} · Up ${d.net_tx_kbs.toFixed(0)} KB/s`;

    $("d-temp-val").textContent = d.temp_c !== null && d.temp_c !== undefined ? `${Math.round(d.temp_c)}°C` : "N/A";
    $("d-temp-foot").textContent = d.temp_source;
    $("d-proc-count").textContent = `${d.process_count} procs`;

    state.cpuHistory.push(d.cpu_usage_pct);
    state.ramHistory.push(d.ram_pct);
    if (state.cpuHistory.length > 30) state.cpuHistory.shift();
    if (state.ramHistory.length > 30) state.ramHistory.shift();
    drawChart();

    $("d-recs").innerHTML = d.recommendations.map((r) => `<li>${esc(r)}</li>`).join("");
    $("d-drives").innerHTML = d.drives.map((dr) => `
      <div class="row-item clickable" data-drive="${esc(dr.mount)}">
        <div class="row-main">
          <div class="row-title">${esc(dr.mount)}</div>
          <div class="bar-track" style="margin:4px 0;"><div class="bar-fill ${dr.used_pct >= 85 ? "warn" : "emerald"}" style="width:${dr.used_pct}%"></div></div>
          <div class="row-sub">${esc(dr.free_fmt)} free of ${esc(dr.total_fmt)}</div>
        </div>
        <span class="badge ${dr.used_pct >= 85 ? "warn" : "ok"}">${dr.used_pct}%</span>
      </div>`).join("");
    $("d-drives").querySelectorAll("[data-drive]").forEach((el) => {
      el.addEventListener("click", () => {
        switchView("storage");
        $("disk-path-input").value = el.dataset.drive;
        analyzeDiskPath();
      });
    });

    $("d-top-procs").innerHTML = d.top_processes.map((p) => `
      <div class="row-item">
        <div class="row-main"><div class="row-title">${esc(p.name)}</div><div class="row-sub mono">PID ${p.pid}${p.high_resource ? " · High Resource" : ""}</div></div>
        <span class="badge ${p.high_resource ? "warn" : ""} mono">${esc(p.memory_fmt)}</span>
      </div>`).join("");
  } catch (e) { console.error(e); }
}

// 2. Optimization & Custom Rules
async function scanJunk(btnId) {
  if (!invoke) return;
  setBtnLoading(btnId, true, "Scanning...");
  try {
    const rep = await invoke("run_junk_scan");
    state.junkReport = rep;
    $("junk-total-badge").textContent = `${rep.total_files} files · ${rep.total_fmt}`;
    $("junk-cats").innerHTML = rep.categories.map((c) => {
      if (c.id.startsWith("custom:") && !state.selectedJunkCats.has(c.id)) state.selectedJunkCats.add(c.id);
      const checked = state.selectedJunkCats.has(c.id);
      return `<label class="cat-card ${checked ? "selected" : ""}">
        <div class="cat-card-top"><strong>${esc(c.label)}</strong><input type="checkbox" class="jcat-chk" data-id="${esc(c.id)}" ${checked ? "checked" : ""}/></div>
        <div class="mono" style="font-size:15px;font-weight:800;">${esc(c.total_fmt)}</div>
        <div class="muted small">${c.file_count} file(s)</div>
      </label>`;
    }).join("");
    $("junk-cats").querySelectorAll(".jcat-chk").forEach((chk) => {
      chk.addEventListener("change", (e) => {
        if (e.target.checked) state.selectedJunkCats.add(e.target.dataset.id);
        else state.selectedJunkCats.delete(e.target.dataset.id);
        e.target.closest(".cat-card").classList.toggle("selected", e.target.checked);
      });
    });
    $("btn-junk-clean").disabled = rep.total_files === 0;
    $("junk-preview-table").innerHTML = rep.sample_files.length === 0
      ? `<div class="muted small" style="padding:12px;">No junk files found.</div>`
      : `<table><thead><tr><th>Category</th><th>Path</th><th>Size</th></tr></thead><tbody>${rep.sample_files.map((f) => `<tr><td><span class="badge">${esc(f.category)}</span></td><td class="mono small">${esc(f.path)}</td><td class="mono">${esc(f.size_fmt)}</td></tr>`).join("")}</tbody></table>`;
    logOp("ok", "Junk Scan", `Found ${rep.total_files} file(s), ${rep.total_fmt}.`);
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading(btnId, false); }
}

async function cleanJunk() {
  if (!invoke) return;
  setBtnLoading("btn-junk-clean", true, "Cleaning...");
  try {
    const res = await invoke("run_junk_clean", { categories: Array.from(state.selectedJunkCats) });
    showToast(res.message, "ok");
    logOp("ok", "Junk Clean", res.message);
    await scanJunk("btn-junk-scan");
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-junk-clean", false); }
}

async function loadCustomRules() {
  if (!invoke) return;
  state.customRules = await invoke("get_custom_rules");
  renderCustomRules();
}
function renderCustomRules() {
  if (state.customRules.length === 0) {
    $("custom-rules-list").innerHTML = `<div class="muted small">No custom rules saved yet.</div>`;
    return;
  }
  $("custom-rules-list").innerHTML = state.customRules.map((r, i) => `
    <div class="row-item">
      <div class="row-main"><div class="row-title">${esc(r.label)} <span class="badge mono">${esc(r.extension_filter)}</span></div><div class="row-sub mono">${esc(r.path)}</div></div>
      <button class="btn btn-danger-outline btn-xs del-rule" data-idx="${i}" type="button">Remove</button>
    </div>`).join("");
  $("custom-rules-list").querySelectorAll(".del-rule").forEach((b) => {
    b.addEventListener("click", async () => {
      state.customRules.splice(Number(b.dataset.idx), 1);
      await invoke("update_custom_rules", { rules: state.customRules });
      renderCustomRules();
      showToast("Custom rule removed", "ok");
    });
  });
}
$("btn-add-rule").addEventListener("click", async () => {
  const label = $("rule-label").value.trim();
  const path = $("rule-path").value.trim();
  const ext = $("rule-ext").value.trim() || "*";
  if (!label || !path) { showToast("Enter both label and folder path", "warn"); return; }
  state.customRules.push({ id: `r${Date.now()}`, label, path, extension_filter: ext, enabled: true });
  await invoke("update_custom_rules", { rules: state.customRules });
  $("rule-label").value = ""; $("rule-path").value = "";
  renderCustomRules();
  showToast("Custom cleanup rule added", "ok");
});

async function runBoost(btnId) {
  if (!invoke) return;
  setBtnLoading(btnId, true, "Boosting...");
  try {
    const res = await invoke("boost_memory");
    showToast(res.message, "ok");
    logOp("ok", "PC Boost", res.message);
    await refreshDashboard();
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading(btnId, false); }
}

// 3. Health Check
async function runHealthCheck() {
  if (!invoke) return;
  setBtnLoading("btn-run-hc", true, "Scanning...");
  try {
    const rep = await invoke("execute_health_check");
    state.lastHealthText = rep.report_text;
    $("hc-meta").textContent = `Score: ${rep.score}/100 · Windows Update Service: ${rep.windows_update_service} · Generated ${rep.generated_at}`;
    $("hc-issues").innerHTML = rep.issues.map((it) => {
      const cls = it.severity === "HIGH" ? "high" : it.severity === "WARN" ? "warn" : "ok";
      return `<div class="row-item"><div class="row-main"><div class="row-title"><span class="badge ${cls}">${esc(it.severity)}</span> ${esc(it.area)}: ${esc(it.title)}</div><div class="row-sub">${esc(it.detail)}</div></div></div>`;
    }).join("");
    $("hc-raw").textContent = rep.report_text;
    $("btn-save-hc").disabled = false;
    logOp("ok", "Health Check", `Completed with score ${rep.score}/100.`);
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-run-hc", false); }
}
$("btn-run-hc").addEventListener("click", runHealthCheck);
$("btn-dash-health").addEventListener("click", () => { switchView("health"); runHealthCheck(); });
$("btn-save-hc").addEventListener("click", async () => {
  if (!state.lastHealthText) return;
  const p = await invoke("save_text_report", { prefix: "HealthReport", content: state.lastHealthText });
  $("hc-saved-path").textContent = `Saved: ${p}`;
  showToast("Health report exported!", "ok");
});
$("btn-hc-wu").addEventListener("click", () => invoke("open_windows_tool", { tool: "windows_update" }));

// 4. Storage Management
async function loadStorageSense() {
  if (!invoke) return;
  $("chk-storage-sense").checked = await invoke("get_storage_sense");
}
$("chk-storage-sense").addEventListener("change", async (e) => {
  try {
    await invoke("toggle_storage_sense", { enable: e.target.checked });
    showToast(`Windows Storage Sense ${e.target.checked ? "enabled" : "disabled"}`, "ok");
    logOp("ok", "Storage Sense", `Set to ${e.target.checked ? "ON" : "OFF"}.`);
  } catch (err) { e.target.checked = !e.target.checked; showToast(String(err), "error"); }
});
$("btn-open-ss").addEventListener("click", () => invoke("open_windows_tool", { tool: "storage_sense" }));

async function loadQuickPaths() {
  if (!invoke) return;
  const paths = await invoke("get_quick_paths");
  $("disk-quick-pills").innerHTML = paths.map((p) => `<button class="filter-pill qpath" data-path="${esc(p.path)}" type="button">${esc(p.label)}</button>`).join("");
  $("disk-quick-pills").querySelectorAll(".qpath").forEach((b) => {
    b.addEventListener("click", () => { $("disk-path-input").value = b.dataset.path; analyzeDiskPath(); });
  });
  const dl = paths.find((p) => p.label === "Downloads") || paths[0];
  if (dl) {
    if (!$("disk-path-input").value) { $("disk-path-input").value = dl.path; analyzeDiskPath(); }
    if (!$("large-path").value) $("large-path").value = dl.path;
    if (!$("dup-path").value) $("dup-path").value = dl.path;
  }
}

async function analyzeDiskPath() {
  const path = $("disk-path-input").value.trim();
  if (!path) return;
  setBtnLoading("btn-disk-scan", true, "Scanning...");
  try {
    const rep = await invoke("scan_disk_path", { path });
    state.currentDiskParent = rep.parent_path;
    $("btn-disk-up").disabled = !rep.parent_path;
    $("disk-summary").textContent = `${rep.path} — ${rep.total_files} files (${rep.total_fmt})`;
    $("disk-results").innerHTML = rep.entries.map((e) => `
      <div class="row-item ${e.is_dir ? "clickable" : ""}" ${e.is_dir ? `data-dir="${esc(e.full_path)}"` : ""}>
        <div class="row-main">
          <div class="inline-actions"><span class="row-title">${e.is_dir ? "[DIR] " : ""}${esc(e.name)}</span><span class="badge mono">${e.pct.toFixed(1)}%</span></div>
          <div class="bar-track" style="margin-top:4px;"><div class="bar-fill" style="width:${Math.min(100, Math.max(1, e.pct))}%"></div></div>
        </div>
        <span class="badge ok mono">${esc(e.size_fmt)}</span>
      </div>`).join("") || `<div class="muted small">Empty folder.</div>`;
    $("disk-results").querySelectorAll("[data-dir]").forEach((el) => {
      el.addEventListener("click", () => { $("disk-path-input").value = el.dataset.dir; analyzeDiskPath(); });
    });
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-disk-scan", false); }
}
$("btn-disk-scan").addEventListener("click", analyzeDiskPath);
$("btn-disk-up").addEventListener("click", () => { if (state.currentDiskParent) { $("disk-path-input").value = state.currentDiskParent; analyzeDiskPath(); } });

$("btn-large-scan").addEventListener("click", async () => {
  const path = $("large-path").value.trim();
  const minMb = Number($("large-min-mb").value) || 100;
  setBtnLoading("btn-large-scan", true, "Scanning...");
  try {
    const items = await invoke("scan_large_files", { path, minMb });
    $("large-results").innerHTML = items.length === 0
      ? `<div class="muted small" style="padding:12px;">No files >= ${minMb} MB found in ${esc(path)}.</div>`
      : `<table><thead><tr><th>File</th><th>Size</th><th>Actions</th></tr></thead><tbody>${items.map((f) => `
          <tr>
            <td><strong>${esc(f.name)}</strong><div class="muted small mono">${esc(f.path)}</div></td>
            <td class="mono">${esc(f.size_fmt)}</td>
            <td class="inline-actions">
              <button class="btn btn-outline btn-xs reveal-btn" data-p="${esc(f.path)}" type="button">Open</button>
              <button class="btn btn-danger-outline btn-xs del-file-btn" data-p="${esc(f.path)}" type="button">Delete</button>
            </td>
          </tr>`).join("")}</tbody></table>`;
    wireFileActions($("large-results"), () => $("btn-large-scan").click());
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-large-scan", false); }
});

$("btn-dup-scan").addEventListener("click", async () => {
  const path = $("dup-path").value.trim();
  const minKb = Number($("dup-min-kb").value) || 100;
  setBtnLoading("btn-dup-scan", true, "Hashing...");
  try {
    const groups = await invoke("scan_duplicate_files", { path, minKb });
    $("dup-results").innerHTML = groups.length === 0
      ? `<div class="muted small">No exact SHA-256 duplicate files found (>= ${minKb} KB).</div>`
      : groups.map((g) => `
        <div class="panel" style="padding:11px;">
          <div class="inline-actions" style="margin-bottom:6px;">
            <span class="badge mono">SHA-256 ${esc(g.hash_short)}</span>
            <strong>${esc(g.size_fmt)} each</strong>
            <span class="badge warn">${esc(g.wasted_fmt)} duplicate space</span>
          </div>
          <div class="stack-list">${g.files.map((fp, idx) => `
            <div class="row-item">
              <div class="row-main mono small">${idx === 0 ? `<span class="badge ok">Keep</span> ` : ""}${esc(fp)}</div>
              <div class="inline-actions">
                <button class="btn btn-outline btn-xs reveal-btn" data-p="${esc(fp)}" type="button">Open</button>
                <button class="btn btn-danger-outline btn-xs del-file-btn" data-p="${esc(fp)}" type="button">Delete</button>
              </div>
            </div>`).join("")}</div>
        </div>`).join("");
    wireFileActions($("dup-results"), () => $("btn-dup-scan").click());
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-dup-scan", false); }
});

function wireFileActions(container, onDeleted) {
  container.querySelectorAll(".reveal-btn").forEach((b) => b.addEventListener("click", () => invoke("reveal_path", { path: b.dataset.p })));
  container.querySelectorAll(".del-file-btn").forEach((b) => b.addEventListener("click", async () => {
    if (!confirm(`Permanently delete this file?\n\n${b.dataset.p}`)) return;
    try {
      const msg = await invoke("delete_single_file", { path: b.dataset.p });
      showToast(msg, "ok"); logOp("ok", "Storage", msg); onDeleted();
    } catch (e) { showToast(String(e), "error"); }
  }));
}

$("btn-dl-scan").addEventListener("click", async () => {
  setBtnLoading("btn-dl-scan", true, "Analyzing...");
  try {
    const rep = await invoke("get_downloads_analysis");
    $("dl-summary").textContent = `${rep.path} — ${rep.total_files} files (${rep.total_fmt})`;
    $("dl-results").innerHTML = rep.categories.map((c) => `
      <div class="cat-card"><strong>${esc(c.category)}</strong><div class="mono" style="font-size:16px;font-weight:800;">${esc(c.total_fmt)}</div><div class="muted small">${c.file_count} file(s)</div></div>`).join("");
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-dl-scan", false); }
});

// 5. Applications, Startup & Processes
async function loadInstalledApps() {
  setBtnLoading("btn-apps-refresh", true, "Loading...");
  try {
    state.installedApps = await invoke("get_installed_apps");
    $("apps-count").textContent = `${state.installedApps.length} apps`;
    renderInstalledApps();
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-apps-refresh", false); }
}
function renderInstalledApps() {
  const q = ($("apps-search").value || "").toLowerCase();
  const list = state.installedApps.filter((a) => !q || a.name.toLowerCase().includes(q) || a.publisher.toLowerCase().includes(q));
  $("installed-apps-table").innerHTML = `<table><thead><tr><th>Application</th><th>Publisher</th><th>Version</th><th>Size</th><th>Actions</th></tr></thead><tbody>${list.map((a, idx) => `
    <tr>
      <td><strong>${esc(a.name)}</strong></td>
      <td class="muted">${esc(a.publisher)}</td>
      <td class="mono">${esc(a.version)}</td>
      <td class="mono">${esc(a.size_fmt)}</td>
      <td class="inline-actions">
        <button class="btn btn-outline btn-xs app-leftover-btn" data-idx="${idx}" type="button">Leftovers</button>
        <button class="btn btn-danger-outline btn-xs app-uninst-btn" data-idx="${idx}" type="button">Uninstall</button>
      </td>
    </tr>`).join("")}</tbody></table>`;

  $("installed-apps-table").querySelectorAll(".app-uninst-btn").forEach((b) => {
    b.addEventListener("click", async () => {
      const app = list[Number(b.dataset.idx)];
      try {
        const msg = await invoke("uninstall_app", { uninstallString: app.uninstall_string });
        showToast(msg, "ok"); logOp("ok", "Apps", `Launched uninstaller for ${app.name}`);
      } catch (e) { showToast(String(e), "error"); }
    });
  });
  $("installed-apps-table").querySelectorAll(".app-leftover-btn").forEach((b) => {
    b.addEventListener("click", async () => {
      const app = list[Number(b.dataset.idx)];
      const found = await invoke("find_app_leftovers", { appName: app.name, publisher: app.publisher });
      $("leftovers-title").textContent = `AppData / ProgramData Folders Matching "${app.name}"`;
      $("leftovers-box").classList.remove("hidden");
      $("leftovers-list").innerHTML = found.length === 0
        ? `<div class="muted small">No matching leftover folders detected.</div>`
        : found.map((l) => `<div class="row-item"><div class="row-main mono small">${esc(l.path)}</div><span class="badge mono">${esc(l.size_fmt)}</span><button class="btn btn-danger-outline btn-xs rm-left-btn" data-p="${esc(l.path)}" type="button">Remove</button></div>`).join("");
      $("leftovers-list").querySelectorAll(".rm-left-btn").forEach((rb) => {
        rb.addEventListener("click", async () => {
          if (!confirm(`Remove this leftover folder?\n\n${rb.dataset.p}`)) return;
          try {
            const msg = await invoke("remove_leftover", { path: rb.dataset.p });
            showToast(msg, "ok"); logOp("ok", "Deep Uninstall", msg); rb.closest(".row-item").remove();
          } catch (e) { showToast(String(e), "error"); }
        });
      });
    });
  });
}
$("btn-close-leftovers").addEventListener("click", () => $("leftovers-box").classList.add("hidden"));
$("btn-apps-refresh").addEventListener("click", loadInstalledApps);

async function loadStartup() {
  state.startupEntries = await invoke("get_startup_entries");
  renderStartup();
}
function renderStartup() {
  const q = ($("apps-search").value || "").toLowerCase();
  const list = state.startupEntries.filter((e) => !q || e.name.toLowerCase().includes(q) || e.command.toLowerCase().includes(q));
  $("startup-list").innerHTML = list.map((e) => `
    <div class="row-item">
      <div class="row-main">
        <div class="inline-actions"><span class="row-title">${esc(e.name)}</span><span class="badge">${esc(e.scope_label)}</span>${e.requires_admin ? `<span class="badge warn">Admin</span>` : ""}</div>
        <div class="row-sub mono">${esc(e.command)}</div>
      </div>
      <label class="switch"><input type="checkbox" class="st-chk" data-id="${esc(e.id)}" ${e.enabled ? "checked" : ""}/><span class="slider"></span></label>
    </div>`).join("") || `<div class="muted small">No startup entries found.</div>`;
  $("startup-list").querySelectorAll(".st-chk").forEach((c) => {
    c.addEventListener("change", async (ev) => {
      try {
        const msg = await invoke("set_startup_entry", { id: ev.target.dataset.id, enable: ev.target.checked });
        showToast(msg, "ok"); logOp("ok", "Startup", msg); loadStartup();
      } catch (err) { ev.target.checked = !ev.target.checked; showToast(String(err), "error"); }
    });
  });
}
$("btn-startup-refresh").addEventListener("click", loadStartup);

async function loadProcesses() {
  state.processes = await invoke("get_processes");
  renderProcesses();
}
function renderProcesses() {
  const q = ($("apps-search").value || "").toLowerCase();
  const list = state.processes.filter((p) => !q || p.name.toLowerCase().includes(q) || String(p.pid).includes(q));
  $("proc-table-wrap").innerHTML = `<table><thead><tr><th>Process</th><th>PID</th><th>Memory</th><th>Action</th></tr></thead><tbody>${list.slice(0, 150).map((p) => `
    <tr>
      <td><strong>${esc(p.name)}</strong> ${p.high_resource ? `<span class="badge warn">High</span>` : ""} ${p.protected ? `<span class="badge">System</span>` : ""}</td>
      <td class="mono">${p.pid}</td>
      <td class="mono">${esc(p.memory_fmt)}</td>
      <td>${p.protected ? `<span class="muted small">Protected</span>` : `<button class="btn btn-danger-outline btn-xs kill-btn" data-pid="${p.pid}" type="button">End Task</button>`}</td>
    </tr>`).join("")}</tbody></table>`;
  $("proc-table-wrap").querySelectorAll(".kill-btn").forEach((b) => {
    b.addEventListener("click", async () => {
      try {
        const msg = await invoke("terminate_process", { pid: Number(b.dataset.pid) });
        showToast(msg, "ok"); logOp("ok", "Process", msg); loadProcesses();
      } catch (e) { showToast(String(e), "error"); }
    });
  });
}
$("btn-proc-refresh").addEventListener("click", loadProcesses);
$("btn-proc-boost").addEventListener("click", () => runBoost("btn-proc-boost"));
$("apps-search").addEventListener("input", () => { renderInstalledApps(); renderStartup(); renderProcesses(); });

// 6. Security & Diagnostics
async function loadSecurity() {
  const s = await invoke("get_security_overview");
  $("sec-defender-info").innerHTML = `
    <div class="row-item"><span>Antivirus Engine</span><span class="badge ${s.defender_enabled ? "ok" : "high"}">${s.defender_enabled ? "Active" : "Inactive"}</span></div>
    <div class="row-item"><span>Real-Time Protection</span><span class="badge ${s.realtime_protection ? "ok" : "high"}">${s.realtime_protection ? "ON" : "OFF"}</span></div>
    <div class="row-item"><span>Definition Age / Last Quick Scan</span><span class="mono">${s.signature_age_days >= 0 ? s.signature_age_days + "d" : "N/A"} / ${s.quick_scan_age_days >= 0 ? s.quick_scan_age_days + "d ago" : "N/A"}</span></div>`;
  $("sec-fw-info").innerHTML = `
    <div class="row-item"><span>Firewall (Domain / Private / Public)</span><span class="badge ${s.firewall_private && s.firewall_public ? "ok" : "warn"}">${s.firewall_domain ? "ON" : "OFF"} / ${s.firewall_private ? "ON" : "OFF"} / ${s.firewall_public ? "ON" : "OFF"}</span></div>
    <div class="row-item"><span>Windows Update Service</span><span class="badge">${esc(s.windows_update_status)}</span></div>`;
}
$("btn-sec-refresh").addEventListener("click", loadSecurity);
$("btn-def-quick").addEventListener("click", async () => {
  setBtnLoading("btn-def-quick", true, "Scanning...");
  try { const m = await invoke("defender_action", { action: "quick_scan" }); showToast(m, "ok"); logOp("ok", "Defender", m); loadSecurity(); }
  catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-def-quick", false); }
});
$("btn-def-full").addEventListener("click", async () => {
  try { const m = await invoke("defender_action", { action: "full_scan" }); showToast(m, "ok"); logOp("ok", "Defender", m); }
  catch (e) { showToast(String(e), "error"); }
});
$("btn-def-update").addEventListener("click", async () => {
  setBtnLoading("btn-def-update", true, "Updating...");
  try { const m = await invoke("defender_action", { action: "update_signatures" }); showToast(m, "ok"); logOp("ok", "Defender", m); loadSecurity(); }
  catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-def-update", false); }
});
$("btn-net-diag").addEventListener("click", async () => {
  setBtnLoading("btn-net-diag", true, "Testing...");
  try {
    const res = await invoke("network_diagnostics");
    $("net-diag-results").innerHTML = res.map((r) => `
      <div class="cat-card">
        <strong>${esc(r.label)} (${esc(r.target)})</strong>
        <div class="mono" style="font-size:17px;font-weight:800;">${r.loss_pct === 100 ? "Unreachable" : `${r.avg_ms} ms`}</div>
        <div class="muted small">Jitter: ${r.jitter_ms}ms · Loss: ${r.loss_pct}%</div>
      </div>`).join("") || `<div class="muted small">Offline — no network interface responded.</div>`;
    logOp("ok", "Network", `Tested ${res.length} endpoint(s).`);
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-net-diag", false); }
});

// 7. Windows Repair & Restore Points
document.querySelectorAll(".repair-btn").forEach((b) => {
  b.addEventListener("click", async () => {
    b.disabled = true;
    try {
      const m = await invoke("repair_action", { action: b.dataset.repair });
      showToast(m, "ok"); logOp("ok", "Repair", m);
    } catch (e) { showToast(String(e), "error"); logOp("error", "Repair", String(e)); } finally { b.disabled = false; }
  });
});
async function loadRestorePoints() {
  const pts = await invoke("get_restore_points");
  $("rp-list").innerHTML = pts.length === 0
    ? `<div class="muted small">No restore points returned (System Protection may be disabled or Admin required).</div>`
    : pts.map((p) => `<div class="row-item"><div class="row-main"><div class="row-title">#${p.sequence_number} · ${esc(p.description)}</div><div class="row-sub mono">${esc(p.created_at)}</div></div></div>`).join("");
}
$("btn-rp-refresh").addEventListener("click", loadRestorePoints);
$("btn-rp-create").addEventListener("click", async () => {
  setBtnLoading("btn-rp-create", true, "Creating...");
  try {
    const m = await invoke("make_restore_point", { description: $("rp-desc").value.trim() });
    showToast(m, "ok"); logOp("ok", "Restore Point", m); $("rp-desc").value = ""; loadRestorePoints();
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-rp-create", false); }
});

// 8. Toolbox
document.querySelectorAll(".tool-launch").forEach((b) => {
  b.addEventListener("click", async () => {
    try { const m = await invoke("open_windows_tool", { tool: b.dataset.tool }); showToast(m, "ok"); logOp("ok", "Toolbox", m); }
    catch (e) { showToast(String(e), "error"); }
  });
});
$("btn-ocr-clip").addEventListener("click", async () => {
  setBtnLoading("btn-ocr-clip", true, "Reading...");
  try {
    const text = await invoke("ocr_from_clipboard");
    $("ocr-output").value = text;
    showToast("OCR text extracted!", "ok");
    logOp("ok", "OCR", "Extracted text from clipboard image.");
  } catch (e) { showToast(String(e), "error"); } finally { setBtnLoading("btn-ocr-clip", false); }
});
$("btn-save-note").addEventListener("click", async () => {
  const txt = $("scratchpad-text").value;
  if (!txt.trim()) { showToast("Scratchpad is empty", "warn"); return; }
  const p = await invoke("save_text_report", { prefix: "Note", content: txt });
  showToast(`Saved note to ${p}`, "ok");
});
function updateFx() {
  const amt = Number($("fx-amount").value) || 0;
  const from = $("fx-from").value, to = $("fx-to").value;
  const custom = Number($("fx-custom-rate").value);
  const res = custom > 0 ? amt * custom : (amt / FX_RATES[from]) * FX_RATES[to];
  $("fx-result").textContent = `${res.toFixed(2)} ${to}`;
}
["fx-amount", "fx-from", "fx-to", "fx-custom-rate"].forEach((id) => $(id).addEventListener("input", updateFx));
updateFx();

// 9. Schedule & Logs
async function loadSchedule() {
  const s = await invoke("get_cleanup_schedule");
  $("sched-detail").textContent = s.enabled ? `Active (${s.task_name}) — ${s.detail}` : s.detail;
}
$("btn-sched-enable").addEventListener("click", async () => {
  try {
    await invoke("set_cleanup_schedule", { enable: true, frequency: $("sched-freq").value });
    showToast("Automatic cleanup scheduled in Windows Task Scheduler!", "ok");
    logOp("ok", "Schedule", `Enabled (${$("sched-freq").value}).`);
    loadSchedule();
  } catch (e) { showToast(String(e), "error"); }
});
$("btn-sched-disable").addEventListener("click", async () => {
  try {
    await invoke("set_cleanup_schedule", { enable: false, frequency: "WEEKLY" });
    showToast("Scheduled cleanup disabled", "ok");
    logOp("ok", "Schedule", "Disabled automatic cleanup task.");
    loadSchedule();
  } catch (e) { showToast(String(e), "error"); }
});
$("btn-export-logs").addEventListener("click", async () => {
  const p = await invoke("save_text_report", { prefix: "Logs", content: state.logs.join("\n") || "No logs yet." });
  showToast(`Logs exported to ${p}`, "ok");
});
$("btn-clear-logs").addEventListener("click", () => { state.logs = []; $("activity-log").innerHTML = ""; });

// Global Actions
$("btn-dash-boost").addEventListener("click", () => runBoost("btn-dash-boost"));
$("btn-opt-boost").addEventListener("click", () => runBoost("btn-opt-boost"));
$("btn-junk-scan").addEventListener("click", () => scanJunk("btn-junk-scan"));
$("btn-junk-clean").addEventListener("click", cleanJunk);
$("btn-open-github").addEventListener("click", () => invoke("open_external_url", { url: "https://github.com/YounesBDz/voltcare" }));
$("btn-relaunch-admin").addEventListener("click", async () => {
  try { await invoke("relaunch_as_admin"); } catch (e) { showToast(String(e), "error"); }
});

// Start Live Polling
refreshDashboard();
setInterval(refreshDashboard, 2000);
