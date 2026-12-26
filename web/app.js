(function () {
  "use strict";

  const KB = 1024;
  const MB = 1024 * KB;
  const GB = 1024 * MB;
  const MAX_CONCURRENT_UPLOADS = 2;

  const state = {
    authEnabled: false,
    authenticated: false,
    maxUploadBytes: null,
    sharedFiles: [],
    uploadTasks: [],
    taskDomMap: new Map(),
    eventSource: null,
    reconnectTimer: null,
    nextTaskSeq: 1
  };

  const el = {
    portalHostSub: document.getElementById("portalHostSub"),
    portalSsePill: document.getElementById("portalSsePill"),
    portalSseText: document.getElementById("portalSseText"),
    portalLogoutBtn: document.getElementById("portalLogoutBtn"),

    portalAuthScreen: document.getElementById("portalAuthScreen"),
    portalAuthForm: document.getElementById("portalAuthForm"),
    visitorPasswordInput: document.getElementById("visitorPasswordInput"),
    visitorAuthError: document.getElementById("visitorAuthError"),
    authSubmitBtn: document.getElementById("authSubmitBtn"),

    portalOfflineScreen: document.getElementById("portalOfflineScreen"),
    retryConnectBtn: document.getElementById("retryConnectBtn"),

    portalMainContent: document.getElementById("portalMainContent"),
    portalSharedSummary: document.getElementById("portalSharedSummary"),
    portalSharedCountChip: document.getElementById("portalSharedCountChip"),
    portalSharedList: document.getElementById("portalSharedList"),

    portalMaxLimitLabel: document.getElementById("portalMaxLimitLabel"),
    visitorDropzone: document.getElementById("visitorDropzone"),
    visitorFileInput: document.getElementById("visitorFileInput"),
    queueToolbar: document.getElementById("queueToolbar"),
    queueToolbarLabel: document.getElementById("queueToolbarLabel"),
    clearFinishedBtn: document.getElementById("clearFinishedBtn"),
    visitorUploadQueue: document.getElementById("visitorUploadQueue")
  };

  /* ========================================================================
     Formatting & Semantic File Category Visuals
     ======================================================================== */

  function formatBytes(bytes) {
    if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
    if (bytes < KB) return Math.round(bytes) + " B";
    if (bytes < MB) return (bytes / KB).toFixed(1) + " KB";
    if (bytes < GB) return (bytes / MB).toFixed(1) + " MB";
    return (bytes / GB).toFixed(2) + " GB";
  }

  function formatSpeed(bytesPerSec) {
    if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) return "计算中...";
    if (bytesPerSec < MB) return (bytesPerSec / KB).toFixed(0) + " KB/s";
    return (bytesPerSec / MB).toFixed(1) + " MB/s";
  }

  function formatLimitBadge(maxBytes) {
    if (maxBytes === null || maxBytes === undefined) {
      return "无大小限制";
    }
    if (maxBytes >= GB && maxBytes % GB === 0) {
      return "单文件上限 " + maxBytes / GB + " GB";
    }
    if (maxBytes >= MB && maxBytes % MB === 0) {
      return "单文件上限 " + maxBytes / MB + " MB";
    }
    return "单文件上限 " + formatBytes(maxBytes);
  }

  function getFileVisualMeta(filename) {
    const idx = filename.lastIndexOf(".");
    const ext = idx > 0 ? filename.slice(idx + 1).toLowerCase() : "";

    if (["pdf", "doc", "docx", "txt", "md", "ppt", "pptx", "rtf"].includes(ext)) {
      return {
        cls: "cat-doc",
        label: (ext || "DOC").toUpperCase(),
        svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/></svg>'
      };
    }
    if (["mp4", "mov", "mkv", "avi", "webm", "mp3", "wav", "flac", "m4a"].includes(ext)) {
      return {
        cls: "cat-media",
        label: ext.toUpperCase(),
        svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="3"/><polygon points="10 9 15 12 10 15 10 9" fill="currentColor"/></svg>'
      };
    }
    if (["xls", "xlsx", "csv", "tsv", "numbers"].includes(ext)) {
      return {
        cls: "cat-sheet",
        label: ext.toUpperCase(),
        svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><line x1="3" y1="9" x2="21" y2="9"/><line x1="3" y1="15" x2="21" y2="15"/><line x1="9" y1="9" x2="9" y2="21"/></svg>'
      };
    }
    if (["png", "jpg", "jpeg", "gif", "webp", "svg", "heic", "bmp", "ico"].includes(ext)) {
      return {
        cls: "cat-image",
        label: ext.toUpperCase(),
        svg: '<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><polyline points="21 15 16 10 5 21"/></svg>'
      };
    }
    if (["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "dmg", "exe", "msi", "pkg", "apk", "iso"].includes(ext)) {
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

  /* ========================================================================
     Connection State & View Switching
     ======================================================================== */

  function setConnectionBadge(mode, text) {
    el.portalSsePill.classList.remove("is-offline", "is-reconnecting");
    if (mode === "offline") el.portalSsePill.classList.add("is-offline");
    if (mode === "reconnecting") el.portalSsePill.classList.add("is-reconnecting");
    el.portalSseText.textContent = text;
  }

  function showScreen(screen) {
    el.portalAuthScreen.classList.toggle("hidden", screen !== "auth");
    el.portalOfflineScreen.classList.toggle("hidden", screen !== "offline");
    el.portalMainContent.classList.toggle("hidden", screen !== "main");
    el.portalLogoutBtn.classList.toggle(
      "hidden",
      !(screen === "main" && state.authEnabled && state.authenticated)
    );
  }

  function closeEventStream() {
    if (state.eventSource) {
      state.eventSource.close();
      state.eventSource = null;
    }
  }

  function scheduleStatusRetry(delayMs) {
    clearTimeout(state.reconnectTimer);
    state.reconnectTimer = setTimeout(function () {
      bootstrapStatus();
    }, delayMs);
  }

  async function bootstrapStatus() {
    clearTimeout(state.reconnectTimer);
    try {
      const resp = await fetch("/api/status", {
        cache: "no-store",
        credentials: "same-origin"
      });
      if (!resp.ok) {
        throw new Error("HTTP " + resp.status);
      }
      const info = await resp.json();
      state.authEnabled = Boolean(info.auth_enabled);
      state.authenticated = Boolean(info.authenticated);
      state.maxUploadBytes = info.max_upload_bytes;

      el.portalMaxLimitLabel.textContent = formatLimitBadge(state.maxUploadBytes);

      if (state.authEnabled && !state.authenticated) {
        closeEventStream();
        setConnectionBadge("reconnecting", "待验证密码");
        showScreen("auth");
        el.visitorPasswordInput.focus();
        return;
      }

      showScreen("main");
      await refreshSharedFiles();
      connectEventStream();
    } catch (_err) {
      closeEventStream();
      setConnectionBadge("offline", "连接已断开");
      showScreen("offline");
      scheduleStatusRetry(3000);
    }
  }

  function connectEventStream() {
    closeEventStream();
    setConnectionBadge("reconnecting", "连接中...");

    const es = new EventSource("/api/events");
    state.eventSource = es;

    es.addEventListener("ready", function () {
      setConnectionBadge("online", "实时同步");
    });

    es.onopen = function () {
      setConnectionBadge("online", "实时同步");
    };

    es.addEventListener("files", function () {
      refreshSharedFiles();
    });

    es.addEventListener("config", function (evt) {
      try {
        const parsed = JSON.parse(evt.data);
        state.maxUploadBytes = parsed.max_upload_bytes;
        el.portalMaxLimitLabel.textContent = formatLimitBadge(state.maxUploadBytes);
      } catch (_e) {
        bootstrapStatus();
      }
    });

    es.addEventListener("auth_changed", function () {
      closeEventStream();
      bootstrapStatus();
    });

    es.onerror = function () {
      closeEventStream();
      setConnectionBadge("reconnecting", "重连中...");
      scheduleStatusRetry(2000);
    };
  }

  /* ========================================================================
     Module 1: Host Shared Files List
     ======================================================================== */

  async function refreshSharedFiles() {
    try {
      const resp = await fetch("/api/files", {
        cache: "no-store",
        credentials: "same-origin"
      });
      if (resp.status === 401) {
        closeEventStream();
        bootstrapStatus();
        return;
      }
      if (!resp.ok) {
        throw new Error("HTTP " + resp.status);
      }
      const data = await resp.json();
      state.sharedFiles = Array.isArray(data.files) ? data.files : [];
      renderSharedFiles();
    } catch (_err) {
      setConnectionBadge("reconnecting", "同步异常");
    }
  }

  function renderSharedFiles() {
    const count = state.sharedFiles.length;
    const totalBytes = state.sharedFiles.reduce(function (sum, f) {
      return sum + (Number(f.size) || 0);
    }, 0);

    el.portalSharedCountChip.textContent = count + " 项";
    el.portalSharedSummary.textContent =
      count === 0 ? "当前暂无共享项" : "共 " + count + " 个文件 · " + formatBytes(totalBytes);

    el.portalSharedList.innerHTML = "";
    if (count === 0) {
      const emptyWrap = document.createElement("div");
      emptyWrap.className = "shared-empty";
      emptyWrap.innerHTML =
        '<div class="shared-empty-icon">' +
        '<svg width="23" height="23" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">' +
        '<path d="M13 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"></path>' +
        '<polyline points="13 2 13 9 20 9"></polyline>' +
        "</svg>" +
        "</div>" +
        "<strong>主机暂未共享文件</strong>" +
        "<span>主机在托盘上传框添加文件后，将自动实时展示在此处</span>";
      el.portalSharedList.appendChild(emptyWrap);
      return;
    }

    state.sharedFiles.forEach(function (file) {
      const visual = getFileVisualMeta(file.name);
      const row = document.createElement("div");
      row.className = "shared-item";

      const meta = document.createElement("div");
      meta.className = "shared-file-meta";

      const iconBox = document.createElement("div");
      iconBox.className = "file-cat-icon " + visual.cls;
      iconBox.innerHTML = visual.svg;

      const textCol = document.createElement("div");
      textCol.className = "file-text-col";

      const title = document.createElement("span");
      title.className = "file-title";
      title.title = file.name;
      title.textContent = file.name;
      title.addEventListener("click", function () {
        title.classList.toggle("is-expanded");
      });

      const sub = document.createElement("span");
      sub.className = "file-sub";
      sub.textContent = visual.label + " · " + formatBytes(file.size);

      textCol.appendChild(title);
      textCol.appendChild(sub);
      meta.appendChild(iconBox);
      meta.appendChild(textCol);

      const dlLink = document.createElement("a");
      dlLink.className = "m3-btn m3-btn-tonal";
      dlLink.href = "/api/files/" + encodeURIComponent(file.id) + "/download";
      dlLink.setAttribute("download", file.name);
      dlLink.innerHTML =
        '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 21h14"/></svg>' +
        "<span>下载</span>";

      row.appendChild(meta);
      row.appendChild(dlLink);
      el.portalSharedList.appendChild(row);
    });
  }

  /* ========================================================================
     Module 2: Visitor Multi-File Streaming XHR Upload Queue
     ======================================================================== */

  function enqueueVisitorUploads(files, rejectedFolders) {
    if (rejectedFolders > 0) {
      state.uploadTasks.unshift({
        id: "t-" + state.nextTaskSeq++,
        originalName: "文件夹项目",
        displayName: "文件夹（共 " + rejectedFolders + " 个）",
        size: 0,
        loaded: 0,
        progress: 0,
        speedText: "",
        status: "error",
        errorMsg: "不支持直接上传文件夹，请压缩为单个文件后再试",
        file: null,
        xhr: null
      });
    }

    const limit = state.maxUploadBytes;

    files.forEach(function (file) {
      const taskId = "t-" + state.nextTaskSeq++;
      if (limit !== null && limit !== undefined && file.size > limit) {
        state.uploadTasks.unshift({
          id: taskId,
          originalName: file.name,
          displayName: file.name,
          size: file.size,
          loaded: 0,
          progress: 0,
          speedText: "",
          status: "error",
          errorMsg:
            "文件体积 (" + formatBytes(file.size) + ") 超出主机单文件限制 (" + formatBytes(limit) + ")",
          file: null,
          xhr: null
        });
        return;
      }

      state.uploadTasks.unshift({
        id: taskId,
        originalName: file.name,
        displayName: file.name,
        savedAs: file.name,
        size: file.size,
        loaded: 0,
        progress: 0,
        speedText: "等待中...",
        status: "queued",
        errorMsg: "",
        file: file,
        xhr: null
      });
    });

    renderUploadQueue();
    pumpUploadQueue();
  }

  function pumpUploadQueue() {
    const activeCount = state.uploadTasks.filter(function (t) {
      return t.status === "uploading";
    }).length;
    if (activeCount >= MAX_CONCURRENT_UPLOADS) return;

    // 从最早加入的任务开始按顺序调度
    const queued = state.uploadTasks
      .slice()
      .reverse()
      .filter(function (t) {
        return t.status === "queued";
      });

    const slots = MAX_CONCURRENT_UPLOADS - activeCount;
    for (let i = 0; i < Math.min(slots, queued.length); i += 1) {
      startSingleUpload(queued[i]);
    }
  }

  function startSingleUpload(task) {
    task.status = "uploading";
    task.progress = 0;
    task.loaded = 0;
    task.speedText = "准备传输...";

    const xhr = new XMLHttpRequest();
    task.xhr = xhr;

    let lastSampleTime = performance.now();
    let lastSampleLoaded = 0;
    let smoothedBps = 0;
    let rafPending = false;

    xhr.upload.addEventListener("progress", function (evt) {
      if (!evt.lengthComputable) return;
      task.loaded = evt.loaded;
      const denom = evt.total > 0 ? evt.total : Math.max(task.size, 1);
      task.progress = Math.min(99.5, (evt.loaded / denom) * 100);

      const now = performance.now();
      const dt = (now - lastSampleTime) / 1000;
      if (dt >= 0.25) {
        const instantBps = (evt.loaded - lastSampleLoaded) / dt;
        smoothedBps = smoothedBps > 0 ? smoothedBps * 0.65 + instantBps * 0.35 : instantBps;
        task.speedText = formatSpeed(smoothedBps);
        lastSampleTime = now;
        lastSampleLoaded = evt.loaded;
      }

      // Bug 修复：progress 高频回调仅按帧增量刷新进度条与文字，绝不销毁重建任务卡片 DOM，
      // 彻底解决大文件上传期间点击「取消」按钮因 DOM 被替换而失效及主线程重排开销问题。
      if (!rafPending) {
        rafPending = true;
        requestAnimationFrame(function () {
          rafPending = false;
          if (task.status === "uploading") {
            updateUploadTaskDom(task);
          }
        });
      }
    });

    xhr.addEventListener("load", function () {
      task.xhr = null;
      if (xhr.status === 401) {
        task.status = "error";
        task.errorMsg = "访问会话已过期，请重新验证密码";
        renderUploadQueue();
        bootstrapStatus();
        return;
      }

      if (xhr.status >= 200 && xhr.status < 300) {
        task.status = "done";
        task.progress = 100;
        task.loaded = task.size;
        try {
          const parsed = JSON.parse(xhr.responseText);
          if (parsed && Array.isArray(parsed.uploaded) && parsed.uploaded.length > 0) {
            task.savedAs = parsed.uploaded[0].saved_name || task.originalName;
          }
        } catch (_e) {
          task.savedAs = task.originalName;
        }
      } else {
        task.status = "error";
        let serverMsg = "上传失败 (HTTP " + xhr.status + ")";
        try {
          const parsed = JSON.parse(xhr.responseText);
          if (parsed && parsed.error) serverMsg = parsed.error;
        } catch (_e) {
          // 保留默认提示
        }
        task.errorMsg = serverMsg;
      }

      renderUploadQueue();
      pumpUploadQueue();
    });

    xhr.addEventListener("error", function () {
      task.xhr = null;
      task.status = "error";
      task.errorMsg = "网络连接中断，临时文件已自动清理";
      renderUploadQueue();
      pumpUploadQueue();
    });

    xhr.addEventListener("abort", function () {
      task.xhr = null;
      task.status = "canceled";
      task.errorMsg = "已取消传输";
      renderUploadQueue();
      pumpUploadQueue();
    });

    const formData = new FormData();
    formData.append("file", task.file, task.originalName);

    xhr.open("POST", "/api/upload", true);
    xhr.withCredentials = true;
    xhr.send(formData);
    renderUploadQueue();
  }

  function cancelUploadTask(taskId) {
    const task = state.uploadTasks.find(function (t) {
      return t.id === taskId;
    });
    if (!task) return;
    if (task.status === "uploading" && task.xhr) {
      task.xhr.abort();
    } else if (task.status === "queued") {
      task.status = "canceled";
      task.errorMsg = "已取消传输";
      renderUploadQueue();
    }
  }

  function createUploadTaskDom(task) {
    const card = document.createElement("div");
    card.className = "queue-card";

    const top = document.createElement("div");
    top.className = "queue-top";

    const nameEl = document.createElement("span");
    nameEl.className = "queue-name";
    nameEl.title = task.displayName;
    nameEl.textContent = task.displayName;

    const statusTag = document.createElement("span");
    statusTag.className = "queue-status-tag";

    top.appendChild(nameEl);
    top.appendChild(statusTag);
    card.appendChild(top);

    const track = document.createElement("div");
    track.className = "progress-track";
    const fill = document.createElement("div");
    fill.className = "progress-fill";
    track.appendChild(fill);
    card.appendChild(track);

    const bottom = document.createElement("div");
    bottom.className = "queue-bottom";

    const detail = document.createElement("span");
    bottom.appendChild(detail);

    const cancelBtn = document.createElement("button");
    cancelBtn.type = "button";
    cancelBtn.className = "cancel-link-btn";
    cancelBtn.textContent = "取消";
    cancelBtn.addEventListener("click", function () {
      cancelUploadTask(task.id);
    });
    bottom.appendChild(cancelBtn);

    card.appendChild(bottom);

    return {
      card: card,
      statusTag: statusTag,
      track: track,
      fill: fill,
      detail: detail,
      cancelBtn: cancelBtn
    };
  }

  function updateUploadTaskDom(task) {
    const refs = state.taskDomMap.get(task.id);
    if (!refs) return;

    refs.card.classList.toggle("is-done", task.status === "done");
    refs.card.classList.toggle(
      "is-error",
      task.status === "error" || task.status === "canceled"
    );

    const statusCls =
      task.status === "queued"
        ? "st-queued"
        : task.status === "uploading"
        ? "st-uploading"
        : task.status === "done"
        ? "st-done"
        : "st-error";
    refs.statusTag.className = "queue-status-tag " + statusCls;

    if (task.status === "queued") {
      refs.statusTag.textContent = "排队中";
    } else if (task.status === "uploading") {
      refs.statusTag.textContent = Math.round(task.progress) + "%";
    } else if (task.status === "done") {
      refs.statusTag.textContent = "✓ 已送达";
    } else if (task.status === "canceled") {
      refs.statusTag.textContent = "已取消";
    } else {
      refs.statusTag.textContent = "失败";
    }

    const showProgress =
      task.status === "uploading" || task.status === "done" || task.status === "queued";
    refs.track.classList.toggle("hidden", !showProgress);
    if (showProgress) {
      refs.fill.style.width = Math.min(100, Math.round(task.progress)) + "%";
    }

    if (task.status === "queued") {
      refs.detail.textContent = formatBytes(task.size) + " · 等待队列调度";
    } else if (task.status === "uploading") {
      refs.detail.textContent =
        formatBytes(task.loaded) + " / " + formatBytes(task.size) + " · " + task.speedText;
    } else if (task.status === "done") {
      refs.detail.textContent =
        formatBytes(task.size) +
        (task.savedAs && task.savedAs !== task.originalName
          ? " · 自动重命名为 " + task.savedAs
          : " · 已保存至主机");
    } else {
      refs.detail.textContent = task.errorMsg;
    }

    const canCancel = task.status === "uploading" || task.status === "queued";
    refs.cancelBtn.classList.toggle("hidden", !canCancel);
  }

  function renderUploadQueue() {
    const total = state.uploadTasks.length;
    const finishedCount = state.uploadTasks.filter(function (t) {
      return t.status === "done" || t.status === "error" || t.status === "canceled";
    }).length;

    el.queueToolbar.classList.toggle("hidden", total === 0);
    el.queueToolbarLabel.textContent = "传输队列（" + total + "）";
    el.clearFinishedBtn.classList.toggle("hidden", finishedCount === 0);

    // 清理已被用户移除的任务节点，保留活跃任务卡片复用 DOM 引用
    const activeIds = new Set(
      state.uploadTasks.map(function (t) {
        return t.id;
      })
    );
    state.taskDomMap.forEach(function (refs, taskId) {
      if (!activeIds.has(taskId)) {
        if (refs.card.parentNode === el.visitorUploadQueue) {
          el.visitorUploadQueue.removeChild(refs.card);
        }
        state.taskDomMap.delete(taskId);
      }
    });

    // 按当前列表顺序增量挂载新节点并同步状态，不破坏既有节点与按钮焦点
    state.uploadTasks.forEach(function (task, index) {
      let refs = state.taskDomMap.get(task.id);
      if (!refs) {
        refs = createUploadTaskDom(task);
        state.taskDomMap.set(task.id, refs);
      }
      updateUploadTaskDom(task);

      const currentChild = el.visitorUploadQueue.children[index];
      if (currentChild !== refs.card) {
        el.visitorUploadQueue.insertBefore(refs.card, currentChild || null);
      }
    });
  }

  function handleDropTransfer(dataTransfer) {
    const items = dataTransfer && dataTransfer.items ? Array.from(dataTransfer.items) : [];
    const validFiles = [];
    let folderCount = 0;

    if (items.length > 0 && typeof items[0].webkitGetAsEntry === "function") {
      items.forEach(function (item) {
        if (item.kind !== "file") return;
        const entry = item.webkitGetAsEntry();
        if (entry && entry.isDirectory) {
          folderCount += 1;
        } else {
          const f = item.getAsFile();
          if (f) validFiles.push(f);
        }
      });
    } else if (dataTransfer && dataTransfer.files) {
      Array.from(dataTransfer.files).forEach(function (f) {
        validFiles.push(f);
      });
    }

    if (validFiles.length > 0 || folderCount > 0) {
      enqueueVisitorUploads(validFiles, folderCount);
    }
  }

  /* ========================================================================
     Event Bindings
     ======================================================================== */

  el.portalAuthForm.addEventListener("submit", async function (e) {
    e.preventDefault();
    const pwd = el.visitorPasswordInput.value;
    if (!pwd.trim()) {
      el.visitorAuthError.textContent = "请输入访问密码";
      el.visitorAuthError.classList.remove("hidden");
      return;
    }

    el.authSubmitBtn.disabled = true;
    el.visitorAuthError.classList.add("hidden");

    try {
      const resp = await fetch("/api/auth", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        credentials: "same-origin",
        body: JSON.stringify({ password: pwd })
      });

      if (resp.ok) {
        el.visitorPasswordInput.value = "";
        await bootstrapStatus();
      } else {
        let msg = "密码不正确，请重新输入";
        try {
          const data = await resp.json();
          if (data && data.error) msg = data.error;
        } catch (_e) {
          // 保留默认提示
        }
        el.visitorAuthError.textContent = msg;
        el.visitorAuthError.classList.remove("hidden");
        el.visitorPasswordInput.select();
      }
    } catch (_err) {
      el.visitorAuthError.textContent = "无法连接至主机，请检查局域网连接";
      el.visitorAuthError.classList.remove("hidden");
    } finally {
      el.authSubmitBtn.disabled = false;
    }
  });

  el.portalLogoutBtn.addEventListener("click", async function () {
    closeEventStream();
    try {
      await fetch("/api/logout", { method: "POST", credentials: "same-origin" });
    } catch (_e) {
      // 忽略网络错误，立即刷新状态
    }
    await bootstrapStatus();
  });

  el.retryConnectBtn.addEventListener("click", function () {
    bootstrapStatus();
  });

  el.visitorDropzone.addEventListener("click", function () {
    el.visitorFileInput.click();
  });

  el.visitorDropzone.addEventListener("keydown", function (e) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      el.visitorFileInput.click();
    }
  });

  el.visitorFileInput.addEventListener("change", function () {
    const files = Array.from(el.visitorFileInput.files || []);
    if (files.length > 0) {
      enqueueVisitorUploads(files, 0);
    }
    el.visitorFileInput.value = "";
  });

  ["dragenter", "dragover"].forEach(function (evtName) {
    el.visitorDropzone.addEventListener(evtName, function (e) {
      e.preventDefault();
      el.visitorDropzone.classList.add("is-dragover");
    });
  });

  ["dragleave", "drop"].forEach(function (evtName) {
    el.visitorDropzone.addEventListener(evtName, function (e) {
      e.preventDefault();
      el.visitorDropzone.classList.remove("is-dragover");
    });
  });

  el.visitorDropzone.addEventListener("drop", function (e) {
    handleDropTransfer(e.dataTransfer);
  });

  // 防止文件拖到页面空白处被浏览器直接打开覆盖页面
  window.addEventListener("dragover", function (e) {
    e.preventDefault();
  });
  window.addEventListener("drop", function (e) {
    e.preventDefault();
  });

  el.clearFinishedBtn.addEventListener("click", function () {
    state.uploadTasks = state.uploadTasks.filter(function (t) {
      return t.status === "uploading" || t.status === "queued";
    });
    renderUploadQueue();
  });

  // 初始化主机地址显示并启动状态检测
  if (window.location && window.location.host) {
    el.portalHostSub.textContent = window.location.host;
  }
  bootstrapStatus();
})();
