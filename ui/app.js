// VoltCare — 100% Offline Windows PC Manager Desktop App
// Author: YounesBDz (https://github.com/YounesBDz)
// Repository: https://github.com/YounesBDz/voltcare
// License: MIT

const invoke = window.__TAURI__?.core?.invoke;

const state = {
  isAdmin: false,
  junkReport: null,
  selectedJunkCats: new Set(["user-temp", "system-temp", "recycle-bin", "chrome-cache", "edge-cache"]),
  startupEntries: [],
  processes: [],
  currentDiskParent: null,
};

function $(id) { return document.getElementById(id); }

function escapeHtml(s) {
  return String(s)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function showToast(msg, type = "ok") {
  const c = $("toast-container");
  const el = document.createElement("div");
  el.className = `toast ${type}`;
  el.textContent = msg;
  c.appendChild(el);
  setTimeout(() => {
    el.style.opacity = "0";
    el.style.transition = "opacity 220ms ease";
    setTimeout(() => el.remove(), 240);
  }, 3200);
}

function appendLog(status, tag, msg) {
  const box = $("activity-log");
  const line = document.createElement("div");
  line.className = `log-line ${status}`;
  line.textContent = `[${tag}] ${msg}`;
  box.appendChild(line);
  box.scrollTop = box.scrollHeight;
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

function switchView(view) {
  document.querySelectorAll(".nav-btn").forEach((b) => b.classList.toggle("active", b.dataset.view === view));
  document.querySelectorAll(".view").forEach((v) => v.classList.toggle("active", v.id === `view-${view}`));
  const titles = {
    dashboard: "PC Health Dashboard",
    junk: "Safe Junk Cleaner",
    startup: "Startup Apps Manager",
    processes: "Processes & RAM Boost",
    disk: "Disk Usage Analyzer",
  };
  $("page-title").textContent = titles[view] || "VoltCare";

  if (view === "junk" && !state.junkReport) scanJunk("btn-junk-rescan");
  if (view === "startup") loadStartup();
  if (view === "processes") loadProcesses();
  if (view === "disk") loadQuickPaths();
}

document.querySelectorAll(".nav-btn").forEach((b) => b.addEventListener("click", () => switchView(b.dataset.view)));
document.querySelectorAll("[data-jump]").forEach((b) => b.addEventListener("click", () => switchView(b.dataset.jump)));

// Dashboard Live Telemetry
async function refreshDashboard() {
  if (!invoke) return;
  try {
    const d = await invoke("get_dashboard");
    state.isAdmin = d.is_admin;
    $("live-clock").textContent = d.timestamp;
    $("page-subtitle").textContent = `${d.computer_name} · ${d.os_name} · ${d.cpu_cores} Threads`;

    const pill = $("admin-pill");
    const txt = $("admin-pill-text");
    const rel = $("btn-relaunch-admin");
    if (d.is_admin) {
      pill.className = "status-pill ok";
      txt.textContent = "Administrator";
      rel.classList.add("hidden");
    } else {
      pill.className = "status-pill warn";
      txt.textContent = "Standard Mode";
      rel.classList.remove("hidden");
    }

    $("health-score").textContent = d.health_score;
    $("health-ring").className = `score-ring ${d.health_score >= 80 ? "" : d.health_score >= 55 ? "mid" : "low"}`;

    $("dash-ram-used").textContent = d.ram_used_fmt;
    $("dash-ram-pct").textContent = `${d.ram_pct}%`;
    $("dash-ram-bar").style.width = `${Math.min(100, d.ram_pct)}%`;
    $("dash-ram-bar").className = `bar-fill ${d.ram_pct >= 80 ? "warn" : ""}`;
    $("dash-ram-foot").textContent = `${d.ram_free_fmt} free of ${d.ram_total_fmt}`;

    $("dash-cpu-pct").textContent = `${d.cpu_usage_pct.toFixed(1)}%`;
    $("dash-cpu-cores").textContent = `${d.cpu_cores}T`;
    $("dash-cpu-bar").style.width = `${Math.min(100, d.cpu_usage_pct)}%`;
    $("dash-cpu-name").textContent = d.cpu_name;
    $("dash-proc-count").textContent = d.process_count;

    $("dash-drives").innerHTML = d.drives
      .map((dr) => `
        <div class="row-item clickable" data-drive="${escapeHtml(dr.mount)}">
          <div class="row-main">
            <div class="row-title">${escapeHtml(dr.mount)}</div>
            <div class="bar-track" style="margin:5px 0;"><div class="bar-fill ${dr.used_pct >= 85 ? "warn" : ""}" style="width:${dr.used_pct}%"></div></div>
            <div class="row-sub">${escapeHtml(dr.free_fmt)} free of ${escapeHtml(dr.total_fmt)} (${dr.used_pct}% used)</div>
          </div>
          <span class="badge ${dr.used_pct >= 85 ? "warn" : "ok"}">${100 - dr.used_pct}% free</span>
        </div>`)
      .join("");

    $("dash-drives").querySelectorAll("[data-drive]").forEach((el) => {
      el.addEventListener("click", () => {
        switchView("disk");
        $("disk-path-input").value = el.dataset.drive;
        analyzeDiskPath();
      });
    });

    $("dash-top-procs").innerHTML = d.top_processes
      .map((p) => `
        <div class="row-item">
          <div class="row-main">
            <div class="row-title">${escapeHtml(p.name)}</div>
            <div class="row-sub mono">PID ${p.pid}${p.protected ? " · Protected OS" : ""}</div>
          </div>
          <span class="badge mono">${escapeHtml(p.memory_fmt)}</span>
        </div>`)
      .join("");
  } catch (err) {
    console.error("Dashboard error:", err);
  }
}

// Junk Cleaner
async function scanJunk(btnId) {
  if (!invoke) return;
  setBtnLoading(btnId, true, "Scanning...");
  try {
    const rep = await invoke("run_junk_scan");
    state.junkReport = rep;
    $("dash-junk-size").textContent = rep.total_fmt;
    $("dash-junk-count").textContent = `${rep.total_files} files`;
    $("dash-junk-count").className = `badge ${rep.total_files > 0 ? "warn" : "ok"}`;
    $("junk-total-badge").textContent = `${rep.total_files} files · ${rep.total_fmt}`;

    $("junk-categories").innerHTML = rep.categories
      .map((c) => {
        const checked = state.selectedJunkCats.has(c.id);
        return `
          <label class="cat-card ${checked ? "selected" : ""}">
            <div class="cat-card-top">
              <strong>${escapeHtml(c.label)}</strong>
              <input type="checkbox" class="junk-cat-chk" data-id="${escapeHtml(c.id)}" ${checked ? "checked" : ""} />
            </div>
            <div class="mono" style="font-size:16px;font-weight:800;color:#fff;">${escapeHtml(c.total_fmt)}</div>
            <div class="muted small">${c.file_count} file(s)</div>
          </label>`;
      })
      .join("");

    $("junk-categories").querySelectorAll(".junk-cat-chk").forEach((chk) => {
      chk.addEventListener("change", (e) => {
        const id = e.target.dataset.id;
        if (e.target.checked) state.selectedJunkCats.add(id);
        else state.selectedJunkCats.delete(id);
        e.target.closest(".cat-card").classList.toggle("selected", e.target.checked);
        updateCleanBtn();
      });
    });

    if (rep.sample_files.length === 0) {
      $("junk-file-list").innerHTML = `<div class="muted small" style="padding:12px;">No junk files found — your system is clean!</div>`;
    } else {
      $("junk-file-list").innerHTML = `
        <table>
          <thead><tr><th>Category</th><th>File Path</th><th>Size</th></tr></thead>
          <tbody>
            ${rep.sample_files
              .map((f) => `<tr><td><span class="badge">${escapeHtml(f.category)}</span></td><td class="mono small">${escapeHtml(f.path)}</td><td class="mono">${escapeHtml(f.size_fmt)}</td></tr>`)
              .join("")}
          </tbody>
        </table>`;
    }
    updateCleanBtn();
    appendLog("ok", "Junk Scan", `Found ${rep.total_files} junk file(s) (${rep.total_fmt}).`);
  } catch (err) {
    showToast(`Junk scan failed: ${err}`, "error");
  } finally {
    setBtnLoading(btnId, false);
  }
}

function updateCleanBtn() {
  const btn = $("btn-junk-clean");
  if (!state.junkReport) { btn.disabled = true; return; }
  const count = state.junkReport.categories
    .filter((c) => state.selectedJunkCats.has(c.id))
    .reduce((acc, c) => acc + c.file_count, 0);
  btn.disabled = count === 0;
}

async function cleanSelectedJunk() {
  if (!invoke || state.selectedJunkCats.size === 0) return;
  setBtnLoading("btn-junk-clean", true, "Cleaning...");
  try {
    const res = await invoke("run_junk_clean", { categories: Array.from(state.selectedJunkCats) });
    showToast(res.message, "ok");
    appendLog("ok", "Junk Clean", res.message);
    await scanJunk("btn-junk-rescan");
    await refreshDashboard();
  } catch (err) {
    showToast(`Clean failed: ${err}`, "error");
  } finally {
    setBtnLoading("btn-junk-clean", false);
  }
}

// Startup Manager
async function loadStartup() {
  if (!invoke) return;
  setBtnLoading("btn-startup-refresh", true, "Loading...");
  try {
    state.startupEntries = await invoke("get_startup_entries");
    renderStartupList();
  } catch (err) {
    showToast(`Startup scan error: ${err}`, "error");
  } finally {
    setBtnLoading("btn-startup-refresh", false);
  }
}

function renderStartupList() {
  const q = ($("startup-search").value || "").trim().toLowerCase();
  const list = state.startupEntries.filter(
    (e) => !q || e.name.toLowerCase().includes(q) || e.command.toLowerCase().includes(q) || e.scope.includes(q)
  );
  if (list.length === 0) {
    $("startup-list").innerHTML = `<div class="muted small">No startup entries match.</div>`;
    return;
  }
  $("startup-list").innerHTML = list
    .map((e) => `
      <div class="row-item">
        <div class="row-main">
          <div class="inline-actions" style="margin-bottom:3px;">
            <span class="row-title">${escapeHtml(e.name)}</span>
            <span class="badge">${escapeHtml(e.scope_label)}</span>
            ${e.requires_admin ? `<span class="badge warn">Admin</span>` : ""}
          </div>
          <div class="row-sub mono" title="${escapeHtml(e.command)}">${escapeHtml(e.command)}</div>
        </div>
        <label class="switch" aria-label="Toggle ${escapeHtml(e.name)}">
          <input type="checkbox" class="startup-toggle" data-id="${escapeHtml(e.id)}" ${e.enabled ? "checked" : ""} />
          <span class="slider"></span>
        </label>
      </div>`)
    .join("");

  $("startup-list").querySelectorAll(".startup-toggle").forEach((chk) => {
    chk.addEventListener("change", async (ev) => {
      const id = ev.target.dataset.id;
      const enable = ev.target.checked;
      ev.target.disabled = true;
      try {
        const msg = await invoke("set_startup_entry", { id, enable });
        showToast(msg, "ok");
        appendLog("ok", "Startup", msg);
        await loadStartup();
      } catch (err) {
        ev.target.checked = !enable;
        showToast(String(err), "error");
        appendLog("error", "Startup", String(err));
      } finally {
        ev.target.disabled = false;
      }
    });
  });
}

// Processes & RAM Boost
async function loadProcesses() {
  if (!invoke) return;
  setBtnLoading("btn-proc-refresh", true, "Loading...");
  try {
    state.processes = await invoke("get_processes");
    renderProcesses();
  } catch (err) {
    showToast(`Processes error: ${err}`, "error");
  } finally {
    setBtnLoading("btn-proc-refresh", false);
  }
}

function renderProcesses() {
  const q = ($("proc-search").value || "").trim().toLowerCase();
  const list = state.processes.filter(
    (p) => !q || p.name.toLowerCase().includes(q) || String(p.pid).includes(q)
  );
  $("proc-table-wrap").innerHTML = `
    <table>
      <thead><tr><th>Process</th><th>PID</th><th>Memory</th><th>Action</th></tr></thead>
      <tbody>
        ${list.slice(0, 150)
          .map((p) => `
            <tr>
              <td><strong>${escapeHtml(p.name)}</strong> ${p.protected ? `<span class="badge">System</span>` : ""}</td>
              <td class="mono">${p.pid}</td>
              <td class="mono">${escapeHtml(p.memory_fmt)}</td>
              <td>
                ${p.protected
                  ? `<span class="muted small">Protected</span>`
                  : `<button class="btn btn-danger-outline btn-xs proc-kill-btn" data-pid="${p.pid}" data-name="${escapeHtml(p.name)}" type="button">End Task</button>`}
              </td>
            </tr>`)
          .join("")}
      </tbody>
    </table>`;

  $("proc-table-wrap").querySelectorAll(".proc-kill-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const pid = Number(btn.dataset.pid);
      btn.disabled = true;
      try {
        const msg = await invoke("terminate_process", { pid });
        showToast(msg, "ok");
        appendLog("ok", "Process", msg);
        await loadProcesses();
        await refreshDashboard();
      } catch (err) {
        showToast(String(err), "error");
        btn.disabled = false;
      }
    });
  });
}

async function runBoost(btnId) {
  if (!invoke) return;
  setBtnLoading(btnId, true, "Boosting...");
  try {
    const res = await invoke("boost_memory");
    showToast(res.message, "ok");
    appendLog("ok", "RAM Boost", res.message);
    await refreshDashboard();
    if (document.querySelector("#view-processes.active")) await loadProcesses();
  } catch (err) {
    showToast(`Boost failed: ${err}`, "error");
  } finally {
    setBtnLoading(btnId, false);
  }
}

// Disk Analyzer
async function loadQuickPaths() {
  if (!invoke) return;
  try {
    const paths = await invoke("get_quick_paths");
    $("disk-quick-pills").innerHTML = paths
      .map((p) => `<button class="filter-pill disk-quick-btn" data-path="${escapeHtml(p.path)}" type="button">${escapeHtml(p.label)}</button>`)
      .join("");
    $("disk-quick-pills").querySelectorAll(".disk-quick-btn").forEach((b) => {
      b.addEventListener("click", () => {
        $("disk-path-input").value = b.dataset.path;
        analyzeDiskPath();
      });
    });
    if (!$("disk-path-input").value && paths.length > 0) {
      const dl = paths.find((p) => p.label === "Downloads") || paths[0];
      $("disk-path-input").value = dl.path;
      analyzeDiskPath();
    }
  } catch (err) {
    console.error("Quick paths error:", err);
  }
}

async function analyzeDiskPath() {
  if (!invoke) return;
  const target = $("disk-path-input").value.trim();
  if (!target) return;
  setBtnLoading("btn-disk-scan", true, "Scanning...");
  $("disk-summary").textContent = `Analyzing ${target}...`;
  try {
    const rep = await invoke("scan_disk_path", { path: target });
    state.currentDiskParent = rep.parent_path;
    $("btn-disk-up").disabled = !rep.parent_path;
    $("disk-summary").textContent = `${rep.path} — ${rep.total_files} files, ${rep.total_fmt} total`;
    $("disk-total-badge").textContent = rep.total_fmt;

    if (rep.entries.length === 0) {
      $("disk-results").innerHTML = `<div class="muted small">Empty directory.</div>`;
    } else {
      $("disk-results").innerHTML = rep.entries
        .map((e) => `
          <div class="row-item ${e.is_dir ? "clickable" : ""}" ${e.is_dir ? `data-dir="${escapeHtml(e.full_path)}"` : ""}>
            <div class="row-main">
              <div class="inline-actions" style="margin-bottom:4px;">
                <span class="row-title">${e.is_dir ? "[DIR] " : ""}${escapeHtml(e.name)}</span>
                <span class="badge mono">${e.pct.toFixed(1)}%</span>
              </div>
              <div class="bar-track"><div class="bar-fill cyan" style="width:${Math.min(100, Math.max(1, e.pct))}%"></div></div>
            </div>
            <span class="badge ok mono">${escapeHtml(e.size_fmt)}</span>
          </div>`)
        .join("");

      $("disk-results").querySelectorAll("[data-dir]").forEach((el) => {
        el.addEventListener("click", () => {
          $("disk-path-input").value = el.dataset.dir;
          analyzeDiskPath();
        });
      });
    }
  } catch (err) {
    $("disk-summary").textContent = String(err);
    showToast(String(err), "error");
  } finally {
    setBtnLoading("btn-disk-scan", false);
  }
}

// Wire Events
$("btn-refresh-now").addEventListener("click", async () => {
  setBtnLoading("btn-refresh-now", true, "...");
  await refreshDashboard();
  setBtnLoading("btn-refresh-now", false);
});
$("btn-dash-boost").addEventListener("click", () => runBoost("btn-dash-boost"));
$("btn-dash-scan-junk").addEventListener("click", () => { switchView("junk"); scanJunk("btn-junk-rescan"); });
$("btn-junk-rescan").addEventListener("click", () => scanJunk("btn-junk-rescan"));
$("btn-junk-clean").addEventListener("click", cleanSelectedJunk);
$("btn-startup-refresh").addEventListener("click", loadStartup);
$("startup-search").addEventListener("input", renderStartupList);
$("btn-proc-refresh").addEventListener("click", loadProcesses);
$("btn-proc-boost").addEventListener("click", () => runBoost("btn-proc-boost"));
$("proc-search").addEventListener("input", renderProcesses);
$("btn-disk-scan").addEventListener("click", analyzeDiskPath);
$("disk-path-input").addEventListener("keydown", (e) => { if (e.key === "Enter") analyzeDiskPath(); });
$("btn-disk-up").addEventListener("click", () => {
  if (state.currentDiskParent) {
    $("disk-path-input").value = state.currentDiskParent;
    analyzeDiskPath();
  }
});
$("btn-open-github").addEventListener("click", async () => {
  if (invoke) await invoke("open_external_url", { url: "https://github.com/YounesBDz/voltcare" });
});
$("btn-relaunch-admin").addEventListener("click", async () => {
  if (invoke) {
    try { await invoke("relaunch_as_admin"); } catch (e) { showToast(String(e), "error"); }
  }
});

// Init
refreshDashboard();
setInterval(refreshDashboard, 2500);
