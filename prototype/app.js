/* ==========================================================================
   LanDrop Interactive Prototype Controller (Refined v2)
   - Upload flyout is strictly fixed/non-draggable
   - Right-clicking tray automatically closes upload flyout if open
   - Tray icon renders pure brand logo with zero text
   - Semantic file type visual system & Material Design 3 Light UI
   ========================================================================== */

(function () {
  "use strict";

  const MB = 1024 * 1024;
  const GB = 1024 * 1024 * 1024;

  const state = {
    os: "windows", // "windows" | "macos"
    viewMode: "split", // "split" | "desktop-only" | "pure-web"
    viewport: "desktop", // "desktop" | "mobile"
    serviceRunning: true,

    // On-demand native windows
    uploadBoxOpen: true,
    contextMenuOpen: false,
    settingsWinOpen: false,
    receivedModalOpen: false,

    // Host network & settings
    lanIp: "192.168.31.108",
    config: {
      savePathWin: "C:\\Users\\Admin\\Downloads",
      savePathMac: "/Users/admin/Downloads",
      unlimitedSize: false,
      maxSizeValue: 2,
      maxSizeUnit: "GB",
      port: 8080,
      notifyOnReceive: true,
      authEnabled: false,
      password: "",
      sessionEpoch: 1
    },

    // Visitor session state
    visitorAuthedEpoch: 0,
    failedAuthAttempts: 0,

    // In-memory shared files registry (cleared on quit)
    sharedFiles: [
      {
        id: "f-101",
        name: "Q4产品架构设计评审.pdf",
        path: "D:\\Docs\\Q4产品架构设计评审.pdf",
        size: Math.round(6.4 * MB)
      },
      {
        id: "f-102",
        name: "LanDrop_演示实录_1080p.mp4",
        path: "D:\\Videos\\LanDrop_演示实录_1080p.mp4",
        size: Math.round(142.8 * MB)
      },
      {
        id: "f-103",
        name: "年度预算明细汇总.xlsx",
        path: "D:\\Finance\\年度预算明细汇总.xlsx",
        size: Math.round(3.2 * MB)
      }
    ],

    // Host received folder files
    receivedFiles: [
      {
        name: "项目预算表.xlsx",
        size: Math.round(1.2 * MB),
        time: "22:45",
        isNew: false
      }
    ],

    uploadTasks: []
  };

  const samplePool = [
    { name: "视觉规范组件库_v3.fig.zip", path: "D:\\Design\\视觉规范组件库_v3.fig.zip", size: Math.round(28.4 * MB) },
    { name: "macOS_Universal安装包.dmg", path: "D:\\Builds\\macOS_Universal安装包.dmg", size: Math.round(7.8 * MB) },
    { name: "产品宣传海报_高清原图.png", path: "E:\\Photos\\产品宣传海报_高清原图.png", size: Math.round(9.5 * MB) },
    { name: "发布会全程录像_4K60.mov", path: "E:\\Media\\发布会全程录像_4K60.mov", size: Math.round(3.4 * GB) }
  ];
  let sampleCursor = 0;

  // DOM References
  const el = {
    hostStage: document.getElementById("hostStage"),
    winTrayBtn: document.getElementById("winTrayBtn"),
    macTrayBtn: document.getElementById("macTrayBtn"),
    exitPureWebBtn: document.getElementById("exitPureWebBtn"),

    // Surface 1: Fixed Upload Box
    nativeUploadBox: document.getElementById("nativeUploadBox"),
    closeUploadBoxBtn: document.getElementById("closeUploadBoxBtn"),
    hostDropzone: document.getElementById("hostDropzone"),
    hostFileInput: document.getElementById("hostFileInput"),
    hostUploadStatus: document.getElementById("hostUploadStatus"),
    hostUploadStatusText: document.getElementById("hostUploadStatusText"),

    // Surface 2: Native Context Menu
    nativeContextMenu: document.getElementById("nativeContextMenu"),
    ctxCopyAddressBtn: document.getElementById("ctxCopyAddressBtn"),
    ctxAddressText: document.getElementById("ctxAddressText"),
    ctxOpenBrowserBtn: document.getElementById("ctxOpenBrowserBtn"),
    ctxOpenFolderBtn: document.getElementById("ctxOpenFolderBtn"),
    ctxSharedSubmenuWrap: document.getElementById("ctxSharedSubmenuWrap"),
    ctxSharedTriggerBtn: document.getElementById("ctxSharedTriggerBtn"),
    ctxSharedCountLabel: document.getElementById("ctxSharedCountLabel"),
    ctxSharedSubmenu: document.getElementById("ctxSharedSubmenu"),
    ctxOpenSettingsBtn: document.getElementById("ctxOpenSettingsBtn"),
    ctxQuitAppBtn: document.getElementById("ctxQuitAppBtn"),

    // Surface 3: Unified Settings Window
    nativeSettingsWin: document.getElementById("nativeSettingsWin"),
    closeSettingsWinBtn: document.getElementById("closeSettingsWinBtn"),
    cancelSettingsBtn: document.getElementById("cancelSettingsBtn"),
    saveSettingsBtn: document.getElementById("saveSettingsBtn"),
    settingSavePathInput: document.getElementById("settingSavePathInput"),
    browseSavePathBtn: document.getElementById("browseSavePathBtn"),
    settingUnlimitedSwitch: document.getElementById("settingUnlimitedSwitch"),
    settingMaxSizeInput: document.getElementById("settingMaxSizeInput"),
    settingSizeUnitGroup: document.getElementById("settingSizeUnitGroup"),
    maxSizeErrorText: document.getElementById("maxSizeErrorText"),
    settingPortInput: document.getElementById("settingPortInput"),
    portErrorText: document.getElementById("portErrorText"),
    settingNotifySwitch: document.getElementById("settingNotifySwitch"),
    settingAuthSwitch: document.getElementById("settingAuthSwitch"),
    authPasswordRow: document.getElementById("authPasswordRow"),
    settingPasswordInput: document.getElementById("settingPasswordInput"),
    togglePwdMaskBtn: document.getElementById("togglePwdMaskBtn"),
    authErrorText: document.getElementById("authErrorText"),

    // Overlays & Notifications
    receivedFolderModal: document.getElementById("receivedFolderModal"),
    receivedFolderPathLabel: document.getElementById("receivedFolderPathLabel"),
    receivedFileList: document.getElementById("receivedFileList"),
    closeReceivedModalBtn: document.getElementById("closeReceivedModalBtn"),
    osNotificationCard: document.getElementById("osNotificationCard"),
    osNotifFileText: document.getElementById("osNotifFileText"),
    hostMiniToast: document.getElementById("hostMiniToast"),
    serviceStoppedOverlay: document.getElementById("serviceStoppedOverlay"),
    restartAppBtn: document.getElementById("restartAppBtn"),

    // Simulator Chips
    simLeftClickBtn: document.getElementById("simLeftClickBtn"),
    simRightClickBtn: document.getElementById("simRightClickBtn"),
    simAddSampleBtn: document.getElementById("simAddSampleBtn"),
    simFolderDropBtn: document.getElementById("simFolderDropBtn"),
    openReceivedDirBtn: document.getElementById("openReceivedDirBtn"),

    // Surface 4: LAN Web Portal
    visitorBrowserFrame: document.getElementById("visitorBrowserFrame"),
    visitorUrlText: document.getElementById("visitorUrlText"),
    portalHostSub: document.getElementById("portalHostSub"),
    portalSsePill: document.getElementById("portalSsePill"),
    portalSseText: document.getElementById("portalSseText"),
    portalLogoutBtn: document.getElementById("portalLogoutBtn"),
    portalAuthScreen: document.getElementById("portalAuthScreen"),
    portalAuthForm: document.getElementById("portalAuthForm"),
    visitorPasswordInput: document.getElementById("visitorPasswordInput"),
    visitorAuthError: document.getElementById("visitorAuthError"),
    portalOfflineScreen: document.getElementById("portalOfflineScreen"),
    portalMainContent: document.getElementById("portalMainContent"),
    portalSharedSummary: document.getElementById("portalSharedSummary"),
    portalSharedCountChip: document.getElementById("portalSharedCountChip"),
    portalSharedList: document.getElementById("portalSharedList"),
    portalMaxLimitLabel: document.getElementById("portalMaxLimitLabel"),
    visitorDropzone: document.getElementById("visitorDropzone"),
    visitorFileInput: document.getElementById("visitorFileInput"),
    visitorUploadQueue: document.getElementById("visitorUploadQueue")
  };

  /* ========================================================================
     Formatting & Semantic File Category Icons
     ======================================================================== */

  function formatBytes(bytes) {
    if (bytes < 1024) return bytes + " B";
    if (bytes < MB) return (bytes / 1024).toFixed(1) + " KB";
    if (bytes < GB) return (bytes / MB).toFixed(1) + " MB";
    return (bytes / GB).toFixed(2) + " GB";
  }

  function getFileVisualMeta(filename) {
    const idx = filename.lastIndexOf(".");
    const ext = idx > 0 ? filename.slice(idx + 1).toLowerCase() : "";

    if (["pdf", "doc", "docx", "txt", "md", "ppt", "pptx"].includes(ext)) {
      return {
        cls: "cat-doc",
        label: (ext || "DOC").toUpperCase(),
        svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/></svg>'
      };
    }
    if (["mp4", "mov", "mkv", "avi", "webm", "mp3", "wav", "flac"].includes(ext)) {
      return {
        cls: "cat-media",
        label: ext.toUpperCase(),
        svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="3"/><polygon points="10 9 15 12 10 15 10 9" fill="currentColor"/></svg>'
      };
    }
    if (["xls", "xlsx", "csv", "tsv"].includes(ext)) {
      return {
        cls: "cat-sheet",
        label: ext.toUpperCase(),
        svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><line x1="3" y1="9" x2="21" y2="9"/><line x1="3" y1="15" x2="21" y2="15"/><line x1="9" y1="9" x2="9" y2="21"/></svg>'
      };
    }
    if (["png", "jpg", "jpeg", "gif", "webp", "svg", "heic"].includes(ext)) {
      return {
        cls: "cat-image",
        label: ext.toUpperCase(),
        svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><polyline points="21 15 16 10 5 21"/></svg>'
      };
    }
    if (["zip", "rar", "7z", "tar", "gz", "dmg", "exe", "msi", "pkg"].includes(ext)) {
      return {
        cls: "cat-archive",
        label: ext.toUpperCase(),
        svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 8v13H3V8"/><path d="M1 3h22v5H1z"/><path d="M10 12h4"/></svg>'
      };
    }
    return {
      cls: "cat-default",
      label: (ext || "FILE").toUpperCase().slice(0, 4),
      svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M13 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><polyline points="13 2 13 9 20 9"/></svg>'
    };
  }

  function getCurrentSavePath() {
    return state.os === "macos" ? state.config.savePathMac : state.config.savePathWin;
  }

  function getMaxAllowedBytes() {
    if (state.config.unlimitedSize) return Infinity;
    const mult = state.config.maxSizeUnit === "GB" ? GB : MB;
    return state.config.maxSizeValue * mult;
  }

  function getMaxLimitDisplayText() {
    if (state.config.unlimitedSize) return "不限大小";
    return "上限 " + state.config.maxSizeValue + " " + state.config.maxSizeUnit;
  }

  function isVisitorAuthorized() {
    if (!state.config.authEnabled) return true;
    return state.visitorAuthedEpoch === state.config.sessionEpoch;
  }

  let miniToastTimer = null;
  function showHostToast(msg) {
    el.hostMiniToast.textContent = msg;
    el.hostMiniToast.classList.remove("hidden");
    clearTimeout(miniToastTimer);
    miniToastTimer = setTimeout(function () {
      el.hostMiniToast.classList.add("hidden");
    }, 2200);
  }

  let notifTimer = null;
  function triggerOsNotification(savedName, size) {
    if (!state.config.notifyOnReceive) return;
    el.osNotifFileText.textContent = savedName + " (" + formatBytes(size) + ")";
    el.osNotificationCard.classList.remove("hidden");
    clearTimeout(notifTimer);
    notifTimer = setTimeout(function () {
      el.osNotificationCard.classList.add("hidden");
    }, 5200);
  }

  function resolveUniqueReceivedName(rawName) {
    const cleaned = rawName.replace(/[<>:"/\\|?*\x00-\x1F]/g, "_").trim() || "unnamed_file";
    const existingNames = new Set(state.receivedFiles.map(function (f) { return f.name.toLowerCase(); }));
    if (!existingNames.has(cleaned.toLowerCase())) {
      return cleaned;
    }
    const dotIndex = cleaned.lastIndexOf(".");
    const stem = dotIndex > 0 ? cleaned.slice(0, dotIndex) : cleaned;
    const ext = dotIndex > 0 ? cleaned.slice(dotIndex) : "";
    let counter = 1;
    while (true) {
      const candidate = stem + " (" + counter + ")" + ext;
      if (!existingNames.has(candidate.toLowerCase())) {
        return candidate;
      }
      counter += 1;
    }
  }

  /* ========================================================================
     Master Render Loop
     ======================================================================== */

  function renderAll() {
    const endpoint = state.lanIp + ":" + state.config.port;
    const fullUrl = "http://" + endpoint;
    const count = state.sharedFiles.length;

    // 1. Tray Icon Highlight & Tooltip (Pure Logo, NO Text!)
    [el.winTrayBtn, el.macTrayBtn].forEach(function (btn) {
      btn.classList.toggle("is-open", state.uploadBoxOpen || state.contextMenuOpen);
      btn.title = "LanDrop - " + fullUrl;
    });

    // 2. Surface 1: Fixed Upload Flyout
    el.nativeUploadBox.classList.toggle("hidden", !state.uploadBoxOpen || !state.serviceRunning);

    // 3. Surface 2: Native Right-Click Menu
    // Bug 修复：当右键菜单处于关闭状态时，同步清除子菜单的 `is-expanded` 展开类名，防止重开菜单时残留旧展开状态。
    if (!state.contextMenuOpen || !state.serviceRunning) {
      el.ctxSharedSubmenuWrap.classList.remove("is-expanded");
    }
    el.nativeContextMenu.classList.toggle("hidden", !state.contextMenuOpen || !state.serviceRunning);
    el.ctxAddressText.textContent = endpoint;
    el.ctxSharedCountLabel.textContent = "正在共享 (" + count + ")";
    renderSharedSubmenu();

    // 4. Surface 3: Settings Window
    el.nativeSettingsWin.classList.toggle("hidden", !state.settingsWinOpen || !state.serviceRunning);

    // 5. Received Directory & Service Overlay
    el.receivedFolderModal.classList.toggle("hidden", !state.receivedModalOpen || !state.serviceRunning);
    el.receivedFolderPathLabel.textContent = getCurrentSavePath();
    renderReceivedFolderList();
    el.serviceStoppedOverlay.classList.toggle("hidden", state.serviceRunning);

    // 6. Surface 4: LAN Visitor Web Portal
    el.visitorUrlText.textContent = fullUrl;
    el.portalHostSub.textContent = endpoint;
    renderWebPortal();
  }

  function renderSharedSubmenu() {
    el.ctxSharedSubmenu.innerHTML = "";
    if (state.sharedFiles.length === 0) {
      const emptyBtn = document.createElement("button");
      emptyBtn.type = "button";
      emptyBtn.className = "ctx-item";
      emptyBtn.disabled = true;
      emptyBtn.textContent = "暂无共享文件";
      el.ctxSharedSubmenu.appendChild(emptyBtn);
      return;
    }

    const hint = document.createElement("div");
    hint.className = "ctx-sub-header";
    hint.textContent = "点击文件即可取消共享";
    el.ctxSharedSubmenu.appendChild(hint);

    state.sharedFiles.forEach(function (file) {
      const item = document.createElement("button");
      item.type = "button";
      item.className = "ctx-item";
      item.title = "点击取消共享：" + file.name;

      const nameSpan = document.createElement("span");
      nameSpan.className = "ctx-file-name";
      nameSpan.textContent = file.name;

      const sizeSpan = document.createElement("span");
      sizeSpan.className = "ctx-file-size";
      sizeSpan.textContent = formatBytes(file.size);

      item.appendChild(nameSpan);
      item.appendChild(sizeSpan);
      item.addEventListener("click", function () {
        removeSharedFile(file.id);
      });
      el.ctxSharedSubmenu.appendChild(item);
    });

    const divider = document.createElement("div");
    divider.className = "ctx-divider";
    el.ctxSharedSubmenu.appendChild(divider);

    const clearBtn = document.createElement("button");
    clearBtn.type = "button";
    clearBtn.className = "ctx-item ctx-danger";
    clearBtn.textContent = "清空全部共享";
    clearBtn.addEventListener("click", function (e) {
      e.stopPropagation();
      state.sharedFiles = [];
      state.contextMenuOpen = false;
      // Bug 修复：点击“清空全部共享”关闭菜单时立即移除 `is-expanded`，避免下次打开右键菜单时子菜单自动弹出。
      el.ctxSharedSubmenuWrap.classList.remove("is-expanded");
      setUploadBoxStatus("已清空全部对外共享文件", "neutral");
      showHostToast("已清空全部共享文件");
      renderAll();
    });
    el.ctxSharedSubmenu.appendChild(clearBtn);
  }

  function renderReceivedFolderList() {
    el.receivedFileList.innerHTML = "";
    if (state.receivedFiles.length === 0) {
      const empty = document.createElement("div");
      empty.style.padding = "16px";
      empty.style.textAlign = "center";
      empty.style.color = "var(--md-muted)";
      empty.style.fontSize = "12px";
      empty.textContent = "接收目录暂无文件";
      el.receivedFileList.appendChild(empty);
      return;
    }

    state.receivedFiles.forEach(function (file) {
      const row = document.createElement("div");
      row.className = "folder-file-row" + (file.isNew ? " is-highlighted" : "");

      const left = document.createElement("span");
      left.style.overflow = "hidden";
      left.style.textOverflow = "ellipsis";
      left.style.whiteSpace = "nowrap";
      left.textContent = file.name;

      const right = document.createElement("span");
      right.style.flexShrink = "0";
      right.style.fontSize = "11px";
      right.style.opacity = "0.82";
      right.textContent = formatBytes(file.size) + " · " + file.time;

      row.appendChild(left);
      row.appendChild(right);
      el.receivedFileList.appendChild(row);
    });
  }

  function renderWebPortal() {
    if (!state.serviceRunning) {
      el.portalSsePill.classList.add("is-offline");
      el.portalSseText.textContent = "已断开";
      el.portalLogoutBtn.classList.add("hidden");
      el.portalAuthScreen.classList.add("hidden");
      el.portalMainContent.classList.add("hidden");
      el.portalOfflineScreen.classList.remove("hidden");
      return;
    }

    el.portalOfflineScreen.classList.add("hidden");
    el.portalSsePill.classList.remove("is-offline");
    el.portalSseText.textContent = "实时同步";

    const authed = isVisitorAuthorized();
    el.portalLogoutBtn.classList.toggle("hidden", !(state.config.authEnabled && authed));

    if (!authed) {
      el.portalMainContent.classList.add("hidden");
      el.portalAuthScreen.classList.remove("hidden");
      return;
    }

    el.portalAuthScreen.classList.add("hidden");
    el.portalMainContent.classList.remove("hidden");

    const count = state.sharedFiles.length;
    const totalBytes = state.sharedFiles.reduce(function (acc, f) { return acc + f.size; }, 0);
    el.portalSharedCountChip.textContent = count + " 项";
    el.portalSharedSummary.textContent =
      count === 0 ? "当前暂无共享项" : "共 " + count + " 个文件 · " + formatBytes(totalBytes);
    el.portalMaxLimitLabel.textContent = getMaxLimitDisplayText();

    el.portalSharedList.innerHTML = "";
    if (count === 0) {
      const emptyWrap = document.createElement("div");
      emptyWrap.className = "shared-empty";
      emptyWrap.innerHTML =
        '<div class="shared-empty-icon">' +
          '<svg width="23" height="23" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">' +
            '<path d="M13 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"></path>' +
            '<polyline points="13 2 13 9 20 9"></polyline>' +
          '</svg>' +
        '</div>' +
        '<strong style="font-size:13.5px;color:var(--md-on-surface);">主机暂未共享文件</strong>' +
        '<span style="font-size:12px;">主机在托盘上传框拖入文件后，将自动实时展示在此处</span>';
      el.portalSharedList.appendChild(emptyWrap);
    } else {
      state.sharedFiles.forEach(function (file) {
        const visual = getFileVisualMeta(file.name);
        const row = document.createElement("div");
        row.className = "shared-item";

        const meta = document.createElement("div");
        meta.className = "shared-file-meta";

        const catBox = document.createElement("div");
        catBox.className = "file-cat-icon " + visual.cls;
        catBox.innerHTML = visual.svg;

        const textCol = document.createElement("div");
        textCol.className = "file-text-col";

        const title = document.createElement("span");
        title.className = "file-title";
        title.title = file.name;
        title.textContent = file.name;

        const sub = document.createElement("span");
        sub.className = "file-sub";
        sub.textContent = visual.label + " · " + formatBytes(file.size);

        textCol.appendChild(title);
        textCol.appendChild(sub);
        meta.appendChild(catBox);
        meta.appendChild(textCol);

        const dlBtn = document.createElement("button");
        dlBtn.type = "button";
        dlBtn.className = "m3-btn m3-btn-tonal";
        dlBtn.style.height = "34px";
        dlBtn.style.padding = "0 15px";
        dlBtn.innerHTML =
          '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 21h14"/></svg>' +
          "<span>下载</span>";
        dlBtn.addEventListener("click", function () {
          triggerSimulatedDownload(file);
        });

        row.appendChild(meta);
        row.appendChild(dlBtn);
        el.portalSharedList.appendChild(row);
      });
    }

    renderVisitorUploadQueue();
  }

  function renderVisitorUploadQueue() {
    el.visitorUploadQueue.innerHTML = "";
    state.uploadTasks.forEach(function (task) {
      const card = document.createElement("div");
      card.className =
        "queue-card" +
        (task.status === "error" ? " is-error" : "") +
        (task.status === "done" ? " is-done" : "");

      const top = document.createElement("div");
      top.className = "queue-top";

      const nameEl = document.createElement("span");
      nameEl.className = "queue-name";
      nameEl.title = task.displayName;
      nameEl.textContent = task.displayName;

      const statusTag = document.createElement("span");
      statusTag.className =
        "queue-status-tag " +
        (task.status === "uploading"
          ? "st-uploading"
          : task.status === "done"
          ? "st-done"
          : "st-error");

      if (task.status === "uploading") {
        statusTag.textContent = Math.round(task.progress) + "%";
      } else if (task.status === "done") {
        statusTag.textContent = "✓ 已送达";
      } else if (task.status === "canceled") {
        statusTag.textContent = "已取消";
      } else {
        statusTag.textContent = "已拦截";
      }

      top.appendChild(nameEl);
      top.appendChild(statusTag);
      card.appendChild(top);

      if (task.status === "uploading" || task.status === "done") {
        const track = document.createElement("div");
        track.className = "progress-track";
        const fill = document.createElement("div");
        fill.className = "progress-fill";
        fill.style.width = Math.min(100, Math.round(task.progress)) + "%";
        track.appendChild(fill);
        card.appendChild(track);
      }

      const bottom = document.createElement("div");
      bottom.className = "queue-bottom";

      const detail = document.createElement("span");
      if (task.status === "uploading") {
        const sentBytes = Math.round((task.size * task.progress) / 100);
        detail.textContent =
          formatBytes(sentBytes) + " / " + formatBytes(task.size) + " · " + task.speedText;
      } else if (task.status === "done") {
        detail.textContent =
          formatBytes(task.size) +
          (task.savedAs !== task.originalName ? " · 已自动重命名为 " + task.savedAs : " · 已保存至主机");
      } else {
        detail.textContent = task.errorMsg;
      }
      bottom.appendChild(detail);

      if (task.status === "uploading") {
        const cancelBtn = document.createElement("button");
        cancelBtn.type = "button";
        cancelBtn.className = "cancel-link-btn";
        cancelBtn.textContent = "取消";
        cancelBtn.addEventListener("click", function () {
          cancelUploadTask(task.id);
        });
        bottom.appendChild(cancelBtn);
      }

      card.appendChild(bottom);
      el.visitorUploadQueue.appendChild(card);
    });
  }

  /* ========================================================================
     Host Actions & File Sharing
     ======================================================================== */

  function setUploadBoxStatus(text, level) {
    el.hostUploadStatusText.textContent = text;
    el.hostUploadStatus.className =
      "upload-box-status" +
      (level === "success" ? " is-success" : level === "error" ? " is-error" : "");
  }

  function registerHostSharedFiles(fileEntries, rejectedFolderCount) {
    let added = 0;
    let duplicated = 0;

    fileEntries.forEach(function (entry) {
      const key = (entry.path || entry.name + ":" + entry.size).toLowerCase();
      const exists = state.sharedFiles.some(function (f) {
        return (f.path || f.name + ":" + f.size).toLowerCase() === key;
      });
      if (exists) {
        duplicated += 1;
        return;
      }
      state.sharedFiles.unshift({
        id: "f-" + Date.now() + "-" + Math.random().toString(36).slice(2, 6),
        name: entry.name,
        path: entry.path || entry.name,
        size: entry.size,
        rawFile: entry.rawFile || null
      });
      added += 1;
    });

    if (rejectedFolderCount > 0 && added === 0) {
      setUploadBoxStatus("暂不支持直接传输文件夹，请压缩后拖入", "error");
    } else if (added > 0) {
      let msg = "✓ 已加入共享 " + added + " 个文件（共 " + state.sharedFiles.length + " 个）";
      if (rejectedFolderCount > 0) msg += "，已跳过文件夹";
      setUploadBoxStatus(msg, "success");
    } else if (duplicated > 0) {
      setUploadBoxStatus("该文件已在共享列表中，无需重复添加", "neutral");
    }

    renderAll();
  }

  function removeSharedFile(fileId) {
    const target = state.sharedFiles.find(function (f) { return f.id === fileId; });
    state.sharedFiles = state.sharedFiles.filter(function (f) { return f.id !== fileId; });
    if (target) {
      showHostToast("已取消共享：" + target.name);
      setUploadBoxStatus("当前共共享 " + state.sharedFiles.length + " 个文件", "neutral");
    }
    renderAll();
  }

  function handleDataTransferDrop(dataTransfer, onValidFiles, onFolderRejected) {
    const items = dataTransfer.items ? Array.from(dataTransfer.items) : [];
    let folderCount = 0;
    const validFiles = [];

    if (items.length > 0 && typeof items[0].webkitGetAsEntry === "function") {
      items.forEach(function (item) {
        const entry = item.webkitGetAsEntry();
        if (entry && entry.isDirectory) {
          folderCount += 1;
        } else {
          const f = item.getAsFile();
          if (f) validFiles.push(f);
        }
      });
    } else {
      Array.from(dataTransfer.files || []).forEach(function (f) {
        validFiles.push(f);
      });
    }

    if (folderCount > 0 && validFiles.length === 0) {
      onFolderRejected(folderCount);
      return;
    }
    onValidFiles(validFiles, folderCount);
  }

  /* ========================================================================
     Visitor Streaming Download & Upload Simulation
     ======================================================================== */

  function triggerSimulatedDownload(file) {
    let blob;
    if (file.rawFile instanceof Blob) {
      blob = file.rawFile;
    } else {
      const demoContent =
        "LanDrop 流式下载演示文件\n文件名: " +
        file.name +
        "\n大小: " +
        formatBytes(file.size) +
        "\n传输模式: 64KB 定长缓冲区流式读取\n";
      blob = new Blob([demoContent], { type: "application/octet-stream" });
    }
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = file.name;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(function () {
      URL.revokeObjectURL(url);
    }, 1000);
  }

  function enqueueVisitorUploads(files, rejectedFolders) {
    if (rejectedFolders > 0) {
      state.uploadTasks.unshift({
        id: "t-err-" + Date.now(),
        originalName: "文件夹项目",
        displayName: "文件夹（共 " + rejectedFolders + " 个）",
        size: 0,
        progress: 0,
        status: "error",
        errorMsg: "不支持直接上传文件夹，请压缩为单个文件后再试"
      });
    }

    const maxBytes = getMaxAllowedBytes();

    files.forEach(function (file) {
      const taskId = "t-" + Date.now() + "-" + Math.random().toString(36).slice(2, 6);

      if (file.size > maxBytes) {
        state.uploadTasks.unshift({
          id: taskId,
          originalName: file.name,
          displayName: file.name,
          size: file.size,
          progress: 0,
          status: "error",
          errorMsg:
            "文件体积 (" +
            formatBytes(file.size) +
            ") 超出主机单文件限制 (" +
            state.config.maxSizeValue +
            " " +
            state.config.maxSizeUnit +
            ")"
        });
        return;
      }

      const task = {
        id: taskId,
        originalName: file.name,
        displayName: file.name,
        savedAs: file.name,
        size: Math.max(file.size, 1024),
        progress: 0,
        speedText: "62.5 MB/s",
        status: "uploading",
        timer: null
      };

      state.uploadTasks.unshift(task);

      task.timer = setInterval(function () {
        if (!state.serviceRunning) {
          clearInterval(task.timer);
          task.status = "error";
          task.errorMsg = "主机服务已停止，临时 .part 文件已清理";
          renderWebPortal();
          return;
        }

        const step = 15 + Math.random() * 18;
        task.progress = Math.min(100, task.progress + step);
        task.speedText = (48 + Math.random() * 36).toFixed(1) + " MB/s";

        if (task.progress >= 100) {
          clearInterval(task.timer);
          task.status = "done";

          const finalName = resolveUniqueReceivedName(task.originalName);
          task.savedAs = finalName;

          const now = new Date();
          const hhmm =
            String(now.getHours()).padStart(2, "0") +
            ":" +
            String(now.getMinutes()).padStart(2, "0");

          state.receivedFiles.forEach(function (f) { f.isNew = false; });
          state.receivedFiles.unshift({
            name: finalName,
            size: file.size,
            time: hhmm,
            isNew: true
          });

          triggerOsNotification(finalName, file.size);
          renderAll();
        } else {
          renderVisitorUploadQueue();
        }
      }, 145);
    });

    renderWebPortal();
  }

  function cancelUploadTask(taskId) {
    const task = state.uploadTasks.find(function (t) { return t.id === taskId; });
    if (!task || task.status !== "uploading") return;
    clearInterval(task.timer);
    task.status = "canceled";
    task.errorMsg = "已取消传输，主机 .part 临时文件已自动清理";
    renderVisitorUploadQueue();
  }

  /* ========================================================================
     Settings Window Logic
     ======================================================================== */

  function setSwitchState(btn, checked) {
    btn.setAttribute("aria-checked", checked ? "true" : "false");
  }

  function getSwitchState(btn) {
    return btn.getAttribute("aria-checked") === "true";
  }

  function openSettingsWindow() {
    state.contextMenuOpen = false;
    state.settingsWinOpen = true;

    el.settingSavePathInput.value = getCurrentSavePath();
    setSwitchState(el.settingUnlimitedSwitch, state.config.unlimitedSize);
    el.settingMaxSizeInput.value = String(state.config.maxSizeValue);
    el.settingMaxSizeInput.disabled = state.config.unlimitedSize;
    el.settingSizeUnitGroup.querySelectorAll(".seg-btn").forEach(function (b) {
      b.classList.toggle("is-active", b.dataset.unit === state.config.maxSizeUnit);
      b.disabled = state.config.unlimitedSize;
    });

    el.settingPortInput.value = String(state.config.port);
    setSwitchState(el.settingNotifySwitch, state.config.notifyOnReceive);
    setSwitchState(el.settingAuthSwitch, state.config.authEnabled);
    el.settingPasswordInput.value = state.config.password;
    el.settingPasswordInput.type = "password";
    el.togglePwdMaskBtn.textContent = "显示";
    el.authPasswordRow.classList.toggle("hidden", !state.config.authEnabled);

    el.maxSizeErrorText.classList.add("hidden");
    el.portErrorText.classList.add("hidden");
    el.authErrorText.classList.add("hidden");

    renderAll();
  }

  function saveSettingsFromForm() {
    el.maxSizeErrorText.classList.add("hidden");
    el.portErrorText.classList.add("hidden");
    el.authErrorText.classList.add("hidden");

    const unlimited = getSwitchState(el.settingUnlimitedSwitch);
    const sizeVal = Number(el.settingMaxSizeInput.value);
    if (!unlimited && (!Number.isFinite(sizeVal) || sizeVal <= 0)) {
      el.maxSizeErrorText.textContent = "请输入大于 0 的文件大小上限";
      el.maxSizeErrorText.classList.remove("hidden");
      return;
    }

    const portVal = Number(el.settingPortInput.value);
    if (!Number.isInteger(portVal) || portVal < 1024 || portVal > 65535) {
      el.portErrorText.textContent = "端口号须为 1024 ~ 65535 之间的整数";
      el.portErrorText.classList.remove("hidden");
      return;
    }
    if (portVal === 3306) {
      el.portErrorText.textContent = "端口 3306 已被其他进程占用，请更换端口";
      el.portErrorText.classList.remove("hidden");
      return;
    }

    const authOn = getSwitchState(el.settingAuthSwitch);
    const pwd = el.settingPasswordInput.value.trim();
    if (authOn && pwd.length === 0) {
      el.authErrorText.textContent = "开启访问保护时，密码不能为空";
      el.authErrorText.classList.remove("hidden");
      return;
    }

    const activeUnitBtn = el.settingSizeUnitGroup.querySelector(".seg-btn.is-active");
    const chosenUnit = activeUnitBtn ? activeUnitBtn.dataset.unit : "GB";

    const portChanged = portVal !== state.config.port;
    const authChanged =
      authOn !== state.config.authEnabled || (authOn && pwd !== state.config.password);

    if (state.os === "macos") {
      state.config.savePathMac = el.settingSavePathInput.value;
    } else {
      state.config.savePathWin = el.settingSavePathInput.value;
    }
    state.config.unlimitedSize = unlimited;
    if (!unlimited) {
      state.config.maxSizeValue = sizeVal;
      state.config.maxSizeUnit = chosenUnit;
    }
    state.config.port = portVal;
    state.config.notifyOnReceive = getSwitchState(el.settingNotifySwitch);
    state.config.authEnabled = authOn;
    state.config.password = authOn ? pwd : "";

    if (authChanged) {
      state.config.sessionEpoch += 1;
      state.visitorAuthedEpoch = 0;
      state.failedAuthAttempts = 0;
    }

    state.settingsWinOpen = false;
    showHostToast(
      portChanged
        ? "设置已保存，Web 服务已无缝热重启至端口 " + portVal
        : "偏好设置已保存"
    );
    renderAll();
  }

  /* ========================================================================
     Event Listeners
     ======================================================================== */

  // Top Switcher Bar
  document.querySelectorAll("[data-view-mode]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      switchPrototypeViewMode(btn.dataset.viewMode);
    });
  });

  function switchPrototypeViewMode(mode) {
    state.viewMode = mode;
    document.body.classList.remove("mode-desktop-only", "mode-pure-web");
    if (mode === "desktop-only") document.body.classList.add("mode-desktop-only");
    if (mode === "pure-web") document.body.classList.add("mode-pure-web");

    document.querySelectorAll("[data-view-mode]").forEach(function (b) {
      b.classList.toggle("is-active", b.dataset.viewMode === mode);
    });
    el.exitPureWebBtn.classList.toggle("hidden", mode !== "pure-web");
  }

  el.exitPureWebBtn.addEventListener("click", function () {
    switchPrototypeViewMode("split");
  });

  document.getElementById("osSwitchGroup").addEventListener("click", function (e) {
    const btn = e.target.closest("[data-os]");
    if (!btn) return;
    state.os = btn.dataset.os;
    el.hostStage.classList.toggle("os-windows", state.os === "windows");
    el.hostStage.classList.toggle("os-macos", state.os === "macos");
    document.querySelectorAll("[data-os]").forEach(function (b) {
      b.classList.toggle("is-active", b.dataset.os === state.os);
    });
    if (state.settingsWinOpen) {
      el.settingSavePathInput.value = getCurrentSavePath();
    }
    renderAll();
  });

  document.getElementById("viewportSwitchGroup").addEventListener("click", function (e) {
    const btn = e.target.closest("[data-viewport]");
    if (!btn) return;
    state.viewport = btn.dataset.viewport;
    el.visitorBrowserFrame.classList.toggle("is-mobile-viewport", state.viewport === "mobile");
    document.querySelectorAll("[data-viewport]").forEach(function (b) {
      b.classList.toggle("is-active", b.dataset.viewport === state.viewport);
    });
  });

  // Tray Left-Click & Right-Click Rules:
  // 1) Left-click toggles upload box (and closes context menu if open)
  // 2) Right-click ALWAYS closes upload box if currently open, then opens/toggles context menu!
  function handleTrayLeftClick() {
    if (!state.serviceRunning) return;
    state.contextMenuOpen = false;
    state.uploadBoxOpen = !state.uploadBoxOpen;
    renderAll();
  }

  function handleTrayRightClick(e) {
    if (e) e.preventDefault();
    if (!state.serviceRunning) return;
    if (state.uploadBoxOpen) {
      state.uploadBoxOpen = false;
    }
    state.contextMenuOpen = !state.contextMenuOpen;
    el.ctxSharedSubmenuWrap.classList.remove("is-expanded");
    renderAll();
  }

  [el.winTrayBtn, el.macTrayBtn].forEach(function (trayBtn) {
    trayBtn.addEventListener("click", handleTrayLeftClick);
    trayBtn.addEventListener("contextmenu", handleTrayRightClick);
  });

  el.simLeftClickBtn.addEventListener("click", handleTrayLeftClick);
  el.simRightClickBtn.addEventListener("click", function (e) {
    e.stopPropagation();
    handleTrayRightClick();
  });

  // Click outside context menu closes context menu only (upload box stays open on blur!)
  document.addEventListener("click", function (e) {
    if (
      state.contextMenuOpen &&
      !el.nativeContextMenu.contains(e.target) &&
      !e.target.closest(".tray-icon-btn") &&
      e.target !== el.simRightClickBtn
    ) {
      state.contextMenuOpen = false;
      renderAll();
    }
  });

  // Esc key closes context menu only; upload box strictly ignores Esc!
  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape" && state.contextMenuOpen) {
      state.contextMenuOpen = false;
      renderAll();
    }
  });

  // Fixed Upload Flyout Events (NO dragging allowed!)
  el.closeUploadBoxBtn.addEventListener("click", function () {
    state.uploadBoxOpen = false;
    renderAll();
  });

  el.hostDropzone.addEventListener("click", function () {
    el.hostFileInput.click();
  });

  el.hostFileInput.addEventListener("change", function () {
    const files = Array.from(el.hostFileInput.files || []);
    if (files.length > 0) {
      registerHostSharedFiles(
        files.map(function (f) {
          return { name: f.name, path: f.name, size: f.size, rawFile: f };
        }),
        0
      );
    }
    el.hostFileInput.value = "";
  });

  ["dragenter", "dragover"].forEach(function (evt) {
    el.hostDropzone.addEventListener(evt, function (e) {
      e.preventDefault();
      el.hostDropzone.classList.add("is-dragover");
    });
  });

  ["dragleave", "drop"].forEach(function (evt) {
    el.hostDropzone.addEventListener(evt, function (e) {
      e.preventDefault();
      el.hostDropzone.classList.remove("is-dragover");
    });
  });

  el.hostDropzone.addEventListener("drop", function (e) {
    handleDataTransferDrop(
      e.dataTransfer,
      function (validFiles, folderCount) {
        registerHostSharedFiles(
          validFiles.map(function (f) {
            return { name: f.name, path: f.name, size: f.size, rawFile: f };
          }),
          folderCount
        );
      },
      function () {
        setUploadBoxStatus("暂不支持直接传输文件夹，请压缩后拖入", "error");
      }
    );
  });

  // Quick Desktop Test Chips
  el.simAddSampleBtn.addEventListener("click", function () {
    state.contextMenuOpen = false;
    state.uploadBoxOpen = true;
    const sample = samplePool[sampleCursor % samplePool.length];
    sampleCursor += 1;
    registerHostSharedFiles([sample], 0);
  });

  el.simFolderDropBtn.addEventListener("click", function () {
    state.contextMenuOpen = false;
    state.uploadBoxOpen = true;
    setUploadBoxStatus("暂不支持直接传输文件夹，请压缩后拖入", "error");
    renderAll();
  });

  el.openReceivedDirBtn.addEventListener("click", function () {
    state.receivedModalOpen = !state.receivedModalOpen;
    renderAll();
  });

  el.closeReceivedModalBtn.addEventListener("click", function () {
    state.receivedModalOpen = false;
    renderAll();
  });

  // Context Menu Actions
  el.ctxCopyAddressBtn.addEventListener("click", function () {
    const url = "http://" + state.lanIp + ":" + state.config.port;
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(url).catch(function () {});
    }
    state.contextMenuOpen = false;
    showHostToast("已复制访问地址：" + url);
    renderAll();
  });

  el.ctxOpenBrowserBtn.addEventListener("click", function () {
    state.contextMenuOpen = false;
    if (state.viewMode === "desktop-only") {
      switchPrototypeViewMode("split");
    }
    showHostToast("已在本机默认浏览器打开网页端");
    renderAll();
  });

  el.ctxOpenFolderBtn.addEventListener("click", function () {
    state.contextMenuOpen = false;
    state.receivedModalOpen = true;
    renderAll();
  });

  // Bug 修复：改用 JS 显式监听 `mouseenter` / `mouseleave` 维护 `is-expanded` 状态替代 CSS `:hover`，
  // 解决点击子菜单内“清空全部共享”导致菜单隐藏后浏览器残留 `:hover` 状态、下次右键时共享子菜单自动展开的问题。
  el.ctxSharedSubmenuWrap.addEventListener("mouseenter", function () {
    if (state.contextMenuOpen) {
      el.ctxSharedSubmenuWrap.classList.add("is-expanded");
    }
  });

  el.ctxSharedSubmenuWrap.addEventListener("mouseleave", function () {
    el.ctxSharedSubmenuWrap.classList.remove("is-expanded");
  });

  el.ctxSharedTriggerBtn.addEventListener("click", function (e) {
    e.stopPropagation();
    el.ctxSharedSubmenuWrap.classList.toggle("is-expanded");
  });

  el.ctxOpenSettingsBtn.addEventListener("click", openSettingsWindow);

  el.ctxQuitAppBtn.addEventListener("click", function () {
    state.serviceRunning = false;
    state.contextMenuOpen = false;
    state.uploadBoxOpen = false;
    state.settingsWinOpen = false;
    state.receivedModalOpen = false;
    state.sharedFiles = [];
    renderAll();
  });

  el.restartAppBtn.addEventListener("click", function () {
    state.serviceRunning = true;
    state.uploadBoxOpen = false;
    setUploadBoxStatus("支持单文件或多文件批量共享", "neutral");
    showHostToast("LanDrop 已后台启动（初始共享列表为空）");
    renderAll();
  });

  el.osNotificationCard.addEventListener("click", function () {
    el.osNotificationCard.classList.add("hidden");
    state.receivedModalOpen = true;
    renderAll();
  });

  // Settings Window Events
  [el.closeSettingsWinBtn, el.cancelSettingsBtn].forEach(function (btn) {
    btn.addEventListener("click", function () {
      state.settingsWinOpen = false;
      renderAll();
    });
  });

  el.browseSavePathBtn.addEventListener("click", function () {
    const presets =
      state.os === "macos"
        ? ["/Users/admin/Downloads", "/Users/admin/Desktop/LanDrop接收", "/Volumes/Data/Inbox"]
        : ["C:\\Users\\Admin\\Downloads", "D:\\LanDrop接收文件", "E:\\SharedInbox"];
    const curr = el.settingSavePathInput.value;
    const nextIdx = (presets.indexOf(curr) + 1) % presets.length;
    el.settingSavePathInput.value = presets[nextIdx];
  });

  el.settingUnlimitedSwitch.addEventListener("click", function () {
    const next = !getSwitchState(el.settingUnlimitedSwitch);
    setSwitchState(el.settingUnlimitedSwitch, next);
    el.settingMaxSizeInput.disabled = next;
    el.settingSizeUnitGroup.querySelectorAll(".seg-btn").forEach(function (b) {
      b.disabled = next;
    });
  });

  el.settingSizeUnitGroup.addEventListener("click", function (e) {
    const btn = e.target.closest("[data-unit]");
    if (!btn || btn.disabled) return;
    el.settingSizeUnitGroup.querySelectorAll(".seg-btn").forEach(function (b) {
      b.classList.toggle("is-active", b === btn);
    });
  });

  el.settingNotifySwitch.addEventListener("click", function () {
    setSwitchState(el.settingNotifySwitch, !getSwitchState(el.settingNotifySwitch));
  });

  el.settingAuthSwitch.addEventListener("click", function () {
    const next = !getSwitchState(el.settingAuthSwitch);
    setSwitchState(el.settingAuthSwitch, next);
    el.authPasswordRow.classList.toggle("hidden", !next);
    if (next) el.settingPasswordInput.focus();
  });

  el.togglePwdMaskBtn.addEventListener("click", function () {
    const isPwd = el.settingPasswordInput.type === "password";
    el.settingPasswordInput.type = isPwd ? "text" : "password";
    el.togglePwdMaskBtn.textContent = isPwd ? "隐藏" : "显示";
  });

  el.saveSettingsBtn.addEventListener("click", saveSettingsFromForm);

  // Visitor Web Portal Auth & Upload Events
  el.portalAuthForm.addEventListener("submit", function (e) {
    e.preventDefault();
    const entered = el.visitorPasswordInput.value.trim();
    if (entered === state.config.password) {
      state.visitorAuthedEpoch = state.config.sessionEpoch;
      state.failedAuthAttempts = 0;
      el.visitorPasswordInput.value = "";
      el.visitorAuthError.classList.add("hidden");
      renderAll();
    } else {
      state.failedAuthAttempts += 1;
      el.visitorAuthError.textContent =
        state.failedAuthAttempts >= 3
          ? "密码错误（已连续失败 " + state.failedAuthAttempts + " 次，请核对主机设置）"
          : "密码不正确，请重新输入";
      el.visitorAuthError.classList.remove("hidden");
    }
  });

  el.portalLogoutBtn.addEventListener("click", function () {
    state.visitorAuthedEpoch = 0;
    renderAll();
  });

  el.visitorDropzone.addEventListener("click", function () {
    el.visitorFileInput.click();
  });

  el.visitorFileInput.addEventListener("change", function () {
    const files = Array.from(el.visitorFileInput.files || []);
    if (files.length > 0) {
      enqueueVisitorUploads(files, 0);
    }
    el.visitorFileInput.value = "";
  });

  ["dragenter", "dragover"].forEach(function (evt) {
    el.visitorDropzone.addEventListener(evt, function (e) {
      e.preventDefault();
      el.visitorDropzone.classList.add("is-dragover");
    });
  });

  ["dragleave", "drop"].forEach(function (evt) {
    el.visitorDropzone.addEventListener(evt, function (e) {
      e.preventDefault();
      el.visitorDropzone.classList.remove("is-dragover");
    });
  });

  el.visitorDropzone.addEventListener("drop", function (e) {
    handleDataTransferDrop(
      e.dataTransfer,
      function (validFiles, folderCount) {
        enqueueVisitorUploads(validFiles, folderCount);
      },
      function (folderCount) {
        enqueueVisitorUploads([], folderCount);
      }
    );
  });

  renderAll();
})();
