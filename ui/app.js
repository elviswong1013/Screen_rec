// ============================================================================
// ui/app.js — Screen_rec 前端主逻辑（中文单页桌面应用）
// 数据层全部经 api.js（Tauri 真实命令 / 浏览器 mock 自动切换）。
// 经典脚本加载（file:// 兼容，见 api.js 头注），依赖 api.js 先于本文件加载。
// 设计说明：docs/design/ui-spec.md
// ============================================================================
(() => {
'use strict';
const { api, isMock, subscribeEvents } = window.SR;
const {
  matchEndpoint, monitorKey, reconcileMonitorSelections, buildMonitorSources,
} = window.SREndpointMatch;
const {
  mapState, isTerminal,
  applyRouteState, applyRouteError, applyRouteFinalized, applyPending, mergeSnapshotRoute,
} = window.SRRouteState;

// ---------------------------------------------------------------------------
// 工具
// ---------------------------------------------------------------------------
const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];

function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

function fmtTime(ms) {
  const s = Math.floor(ms / 1000);
  const p = (n) => String(n).padStart(2, '0');
  return `${p(Math.floor(s / 3600))}:${p(Math.floor((s % 3600) / 60))}:${p(s % 60)}`;
}

function fmtWhen(ts) {
  const d = new Date(ts);
  const p = (n) => String(n).padStart(2, '0');
  return `${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

function fileStamp() {
  const d = new Date();
  const p = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}_${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
}

const ICONS = {
  monitor: '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8m-4-4v4"/></svg>',
  window: '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9h18"/></svg>',
  mic: '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 10a7 7 0 0 0 14 0M12 19v3"/></svg>',
  inbox: '<svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/></svg>',
};

function toast(kind, msg, path) {
  const root = $('#toast-root');
  const el = document.createElement('div');
  el.className = `toast ${kind}`;
  el.innerHTML = `<div class="msg">${esc(msg)}${path ? `<div class="path">${esc(path)}</div>` : ''}</div>`;
  root.appendChild(el);
  setTimeout(() => {
    el.classList.add('out');
    setTimeout(() => el.remove(), 300);
  }, path ? 6500 : 4000);
}

// ---------------------------------------------------------------------------
// 全局状态
// ---------------------------------------------------------------------------
const state = {
  view: 'record',
  settings: null,
  about: { info: null, loading: false, selected: null },
  endpointRates: {
    seq: 0,
    render: null,
    renderStatus: 'idle',
    renderError: null,
    mic: null,
    micStatus: 'idle',
    micError: null,
    micDevice: null,
  },
  caps: null,
  monitors: [],
  renderEndpoints: [],
  monitorSel: new Map(),       // stable device_path -> 每显示器音源选择（M16/REQ-10/13）
  windows: [],
  audioSources: [],
  audioDevices: [],
  targetsLoading: false,
  targetTab: 'windows',
  search: '',
  selected: new Set(),       // 'monitor:0' | 'window:66050'
  windowModes: new Map(),    // 008-B：hwnd -> 'window' | 'viewport'（默认 'window'）
  regionTarget: null,        // M18：{display_device, rect, display{device_name,device_path}}
  regionRequestId: null,     // M18b：当前 record overlay 的 request_id（stale 事件过滤）
  regionAudio: {             // M18/REQ-23：区域独立音源勾选（不重用显示器分支）
    endpointSelected: false, endpointDeviceId: '', systemSelected: true,
    micSelected: false, apps: new Set(),
  },
  recordMode: 'screen',      // 'screen' | 'audio'
  cfg: {
    resolutionCap: 'original', fps: 30, cursor: true,
    videoQuality: 'hd',
    regionQuality: 'hd', regionShowBorder: false,
    audioMode: 'isolated',
    autoStopMode: '0',
    autoStopCustomMin: 10,
    idleStopMode: '0',
    idleStopCustomMin: 5,
    srcSystem: true, srcMic: false, srcApps: new Set(),
    outputDir: '',
  },
  sizePlan: { key: '', items: [], loading: false },
  audioOnly: { srcSystem: true, srcMic: false, srcApps: new Set(), outputDir: '' },
  routes: new Map(),         // routeId -> 卡片状态
  merge: { extra: [], picked: new Set(), running: false, progress: 0 },
  shotHistory: [],
  recovery: [],              // 未收尾会话
  recentFiles: [],
  starting: false,
  editingOutDir: false,
  editingAudioOutDir: false,
  // M19b2/REQ-3 开始确认状态机（会话内存）：Idle -> Summary(手动摘要) / Confirmed(第一次开始) -> Starting。
  // Summary 只展示摘要，不算开始确认；Starting 由 state.starting 表达；配置变化/取消/成败后复位 Idle。
  startConfirm: { phase: 'idle', signature: null },
};

// M19b2/REQ-4：所有 Settings 写入串行化。ack 勾选与设置页保存可能并发；
// 每个任务在队列内重新读取最新 Settings，避免旧快照后写覆盖新值。
let settingsWriteChain = Promise.resolve();
function enqueueSettingsWrite(task) {
  const run = settingsWriteChain.then(task, task);
  settingsWriteChain = run.catch(() => {});
  return run;
}

const targetKey = (t) => (t.hwnd !== undefined ? `window:${t.hwnd}` : (t.kind === 'region' || t.rect ? 'region:0' : `monitor:${t.index}`));

function findTarget(key) {
  const [kind, id] = key.split(':');
  if (kind === 'region') return state.regionTarget ? { ...state.regionTarget, kind: 'region' } : undefined;
  if (kind === 'monitor') return state.monitors.find((m) => m.index === Number(id));
  return state.windows.find((w) => w.hwnd === Number(id));
}

// ---------------------------------------------------------------------------
// 导航
// ---------------------------------------------------------------------------
$$('.nav-item').forEach((btn) => {
  btn.addEventListener('click', () => {
    state.view = btn.dataset.nav;
    $$('.nav-item').forEach((b) => b.classList.toggle('active', b === btn));
    $$('.view').forEach((v) => v.classList.toggle('active', v.id === `view-${state.view}`));
    if (state.view === 'merge') renderMerge();
    if (state.view === 'settings') renderSettings();
    if (state.view === 'screenshot') renderScreenshotView();
    if (state.view === 'about') renderAbout();
    if (state.view === 'record') renderStartBar(); // 回到录制视图时按最新设置刷新摘要/复位确认
  });
});

// ---------------------------------------------------------------------------
// 能力探测 / 降级提示（AC-8）
// ---------------------------------------------------------------------------
function renderCaps() {
  const c = state.caps;
  const row = $('#caps-row');
  if (!c) { row.innerHTML = '<span class="badge">环境探测中…</span>'; return; }
  const encName = c.selected_encoder || c.encoders.find((e) => e.available)?.name;
  const allOk = c.wgc_ok && c.mic_ok && c.loopback_ok && Boolean(encName);
  row.innerHTML = allOk
    ? `<span class="badge ok" title="画面捕获、按应用音频与麦克风权限均正常">编码器 ${esc(encName)}</span>`
    : [
        c.loopback_ok
          ? '<span class="badge ok">按应用音频 可用</span>'
          : '<span class="badge warn">按应用音频 不可用</span>',
        encName
          ? `<span class="badge ok">编码器 ${esc(encName)}</span>`
          : '<span class="badge err">无可用编码器</span>',
        c.mic_ok
          ? '<span class="badge ok">麦克风权限 已允许</span>'
          : '<span class="badge warn">麦克风权限 未允许</span>',
        c.wgc_ok
          ? '<span class="badge ok">画面捕获 可用</span>'
          : '<span class="badge err">画面捕获 不可用</span>',
      ].join('');

  const deg = $('#degraded-mount');
  const msgs = [];
  if (c.os_supported === false) msgs.push('系统版本低于 Windows 10 2004，部分捕获能力不可用。');
  if (!c.loopback_ok) msgs.push(`当前系统不支持按应用音频捕获：应用音源与「隔离」模式已禁用，仍可使用系统音频与麦克风。${c.layers?.loopback?.detail ? `（${c.layers.loopback.detail}）` : ''}`);
  if (!c.mic_ok) msgs.push(`麦克风不可用：麦克风音源已禁用，可在 Windows 设置 → 隐私 → 麦克风 中允许。${c.layers?.mic?.detail ? `（${c.layers.mic.detail}）` : ''}`);
  if (!encName) msgs.push('未探测到可用的 H.264 编码器，无法开始录制。已探测：' + (c.encoders.map((e) => `${e.name}（${e.available ? '可用' : '不可用'}）`).join('、') || '无') + '。');
  deg.innerHTML = msgs.map((m) => `<div class="notice warn">${esc(m)}</div>`).join('');
}

// ---------------------------------------------------------------------------
// 录制视图 — 目标列表 / 音源（左栏）
// ---------------------------------------------------------------------------
async function refreshTargets() {
  if (state.targetsLoading) return;
  state.targetsLoading = true;
  renderLeftPanel();
  try {
    const prevMonitors = state.monitors;
    const prevSelectedMonitors = [...state.selected]
      .filter((k) => k.startsWith('monitor:'))
      .map((k) => prevMonitors.find((m) => m.index === Number(k.split(':')[1])))
      .filter(Boolean);
    const selectedMonitorPaths = new Set(prevSelectedMonitors.map((m) => m.device_path).filter(Boolean));
    const selectedMonitorIndexesNoPath = new Set(
      prevSelectedMonitors.filter((m) => !m.device_path).map((m) => m.index),
    );
    const [tg, sources, eps] = await Promise.all([
      api.listTargets(),
      api.listAudioSources(),
      api.listRenderEndpoints().catch((e) => {
        console.warn('[app] 渲染端点枚举失败：', e);
        return [];
      }),
    ]);
    state.monitors = tg.monitors;
    state.windows = tg.windows;
    state.audioSources = sources;
    state.renderEndpoints = eps || [];
    // M16/REQ-10：刷新后手选不覆盖；稳定 device_path 换序不串屏。
    state.monitorSel = reconcileMonitorSelections(state.monitorSel, state.monitors, state.renderEndpoints);
    // M18：区域目标跟随稳定设备身份刷新（path 优先，GDI 回退），不改变用户选区。
    if (state.regionTarget) {
      const rt = state.regionTarget;
      const dev = rt.display?.device_path || rt.display?.device_name || '';
      const m = state.monitors.find((x) =>
        (dev && (x.device_path === dev || x.gdi_device_name === dev))
        || (x.x <= rt.rect.x && x.y <= rt.rect.y
          && x.x + x.width >= rt.rect.x + rt.rect.w
          && x.y + x.height >= rt.rect.y + rt.rect.h));
      if (m) {
        rt.display = {
          device_name: m.gdi_device_name || rt.display?.device_name || '',
          device_path: m.device_path || null,
        };
      }
    }
    // 目标选择同样按 device_path 迁移（index 交换后仍指向同一物理屏）。
    const nextSelected = new Set([...state.selected].filter((k) => !k.startsWith('monitor:')));
    for (const path of selectedMonitorPaths) {
      const next = state.monitors.find((m) => m.device_path === path);
      if (next) nextSelected.add(`monitor:${next.index}`);
    }
    for (const idx of selectedMonitorIndexesNoPath) {
      if (state.monitors.some((m) => m.index === idx && !m.device_path)) {
        nextSelected.add(`monitor:${idx}`);
      }
    }
    state.selected = nextSelected;
    // 清理已消失目标的选中态
    for (const key of [...state.selected]) if (!findTarget(key)) state.selected.delete(key);
  } catch (e) {
    toast('err', `刷新目标列表失败：${e}`);
  }
  state.targetsLoading = false;
  renderLeftPanel();
  renderConfig(); // 全音轨模式下的应用音源列表随刷新更新
  renderShotLists();
  renderStartBar();
}

function renderLeftPanel() {
  const body = $('#left-panel-body');
  $('#left-panel-title').firstChild.textContent = state.recordMode === 'screen' ? '目标' : '音源';
  $('#btn-refresh').style.display = state.recordMode === 'screen' ? '' : 'none';

  if (state.targetsLoading) {
    body.innerHTML = '<div class="skel"></div>'.repeat(5);
    return;
  }
  if (state.recordMode === 'audio') {
    const clearBtn = $('#btn-clear-selected');
    if (clearBtn) clearBtn.hidden = true;
    renderAudioSourcesPanel(body, state.audioOnly);
    return;
  }

  body.innerHTML = `
    <div class="target-tools">
      <input type="text" id="target-search" placeholder="搜索窗口标题 / 应用名 / 进程名" value="${esc(state.search)}" />
    </div>
    <div class="tgt-tabs">
      <button data-tab="windows"></button><button data-tab="monitors"></button>
    </div>
    <div class="tgt-list" id="tgt-list"></div>`;

  // 搜索输入只刷新列表区，避免重建输入框打断中文输入法组合
  $('#target-search').addEventListener('input', (e) => { state.search = e.target.value; updateTargetList(); });
  $$('.tgt-tabs button', body).forEach((b) => b.addEventListener('click', () => {
    state.targetTab = b.dataset.tab;
    updateTargetList();
  }));
  updateTargetList();
}

function isViewportBrowser(w) {
  return /^(chrome|msedge)\.exe$/i.test(w?.process_name || '');
}

function updateTargetList() {
  const q = state.search.trim().toLowerCase();
  const winRows = state.windows
    .filter((w) => !q || w.title.toLowerCase().includes(q) || w.app_name.toLowerCase().includes(q) || w.process_name.toLowerCase().includes(q))
    .map((w) => targetRow(
      w,
      `PID ${w.pid}`,
      `${esc(w.app_name)} · ${esc(w.process_name)}${isViewportBrowser(w) ? ' · 支持网页内容区' : ''}`,
    ));
  const monRows = state.monitors.map((m) =>
    targetRow(m, m.primary ? '主显示器' : '', `${m.width}×${m.height} · 位置 (${m.x}, ${m.y})`));

  const tabs = $$('.tgt-tabs button');
  tabs[0].className = state.targetTab === 'windows' ? 'active' : '';
  tabs[0].innerHTML = `窗口 <span class="muted">${winRows.length}</span>`;
  tabs[1].className = state.targetTab === 'monitors' ? 'active' : '';
  tabs[1].innerHTML = `显示器 <span class="muted">${monRows.length}</span>`;

  const list = $('#tgt-list');
  if (state.targetTab === 'windows') {
    list.innerHTML = winRows.length
      ? winRows.join('')
      : `<div class="empty">${ICONS.inbox}<br>${q ? '没有匹配的窗口' : '未发现可捕获的窗口'}</div>`;
  } else {
    list.innerHTML = monRows.length
      ? monRows.join('')
      : `<div class="empty">${ICONS.inbox}<br>未发现显示器</div>`;
  }
  const clearBtn = $('#btn-clear-selected');
  if (clearBtn) {
    const show = state.recordMode === 'screen' && state.selected.size > 0;
    clearBtn.hidden = !show;
    if (show) clearBtn.textContent = `清空已选（${state.selected.size}）`;
  }
  bindTargetRows(list);
}

function windowModeOf(hwnd) {
  return state.windowModes.get(Number(hwnd)) === 'viewport' ? 'viewport' : 'window';
}

function targetRow(t, tag, meta) {
  const key = targetKey(t);
  const name = t.hwnd !== undefined ? t.title : `${t.name}`;
  const icon = t.hwnd !== undefined ? ICONS.window : ICONS.monitor;
  const selected = state.selected.has(key);
  const mode = t.hwnd !== undefined ? windowModeOf(t.hwnd) : 'window';
  const modeToggle = (t.hwnd !== undefined && selected && isViewportBrowser(t))
    ? `<span class="win-mode-toggle" data-hwnd="${t.hwnd}">
        <button type="button" class="btn-xs ${mode === 'window' ? 'active' : ''}" data-win-mode="window">整窗</button>
        <button type="button" class="btn-xs ${mode === 'viewport' ? 'active' : ''}" data-win-mode="viewport">网页内容区</button>
      </span>`
    : '';
  return `
    <div class="tgt-row ${selected ? 'selected' : ''}" data-key="${key}">
      <span class="icon">${icon}</span>
      <span class="main">
        <span class="name">${esc(name)}</span>
        <span class="meta">${meta}</span>
      </span>
      ${modeToggle}
      ${tag ? `<span class="tag">${esc(tag)}</span>` : ''}
    </div>`;
}

function bindTargetRows(body) {
  $$('.tgt-row', body).forEach((row) => {
    row.addEventListener('click', () => {
      const key = row.dataset.key;
      state.selected.has(key) ? state.selected.delete(key) : state.selected.add(key);
      updateTargetList();
      renderStartBar();
      renderConfig(); // 隔离模式下「显示器目标」音源默认值随目标类型变化
    });
  });
  $$('.win-mode-toggle button', body).forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const hwnd = Number(btn.parentElement.dataset.hwnd);
      const next = btn.dataset.winMode === 'viewport' ? 'viewport' : 'window';
      if (windowModeOf(hwnd) === next) return;
      state.windowModes.set(hwnd, next);
      if (typeof resetStartConfirm === 'function') resetStartConfirm();
      updateTargetList();
      renderStartBar();
      renderConfig();
    });
  });
}

// ---------------------------------------------------------------------------
// 录制视图 — 配置面板（右栏）
// ---------------------------------------------------------------------------
const QUALITY_OPTIONS = [
  ['standard', '标准（6 Mbps）'],
  ['hd', '高清（12 Mbps）'],
  ['high', '高质量（20 Mbps）'],
  ['ultra', '超高（35 Mbps）'],
  ['extreme', '极致（50 Mbps）'],
  ['max', '旗舰（80 Mbps）'],
];
const qualityOptionsHtml = (selected) => QUALITY_OPTIONS
  .map(([val, label]) => `<option value="${val}" ${selected === val ? 'selected' : ''}>${label}</option>`)
  .join('');

const REGION_QUALITY_LABEL = {
  standard: '标准',
  hd: '高清',
  high: '高质量',
  ultra: '超高',
  extreme: '极致',
  max: '旗舰',
};

const AUTO_STOP_OPTIONS = [
  ['0', '不自动停止'],
  ['30', '30 秒'],
  ['60', '1 分钟'],
  ['120', '2 分钟'],
  ['300', '5 分钟'],
  ['600', '10 分钟'],
  ['900', '15 分钟'],
  ['1800', '30 分钟'],
  ['3600', '1 小时'],
  ['custom', '自定义（分钟）'],
];

function effectiveAutoStopSecs() {
  if (state.cfg.autoStopMode === 'custom') {
    return Math.max(1, Math.min(1440, Math.round(Number(state.cfg.autoStopCustomMin) || 1))) * 60;
  }
  return Number(state.cfg.autoStopMode) || 0;
}

function autoStopFieldHtml() {
  const mode = state.cfg.autoStopMode || '0';
  const opts = AUTO_STOP_OPTIONS
    .map(([v, lbl]) => `<option value="${v}" ${mode === v ? 'selected' : ''}>${lbl}</option>`)
    .join('');
  return `
    <div class="field">
      <label for="cfg-autostop">定时自动停止</label>
      <div class="input-action-row">
        <select id="cfg-autostop">${opts}</select>
        ${mode === 'custom' ? `<input type="number" id="cfg-autostop-custom" min="1" max="1440" value="${esc(state.cfg.autoStopCustomMin)}" style="width:92px;flex:none;" title="自定义时长（分钟）" />` : ''}
      </div>
    </div>`;
}

function effectiveIdleStopSecs() {
  if (state.cfg.idleStopMode === 'custom') {
    return Math.max(1, Math.min(1440, Math.round(Number(state.cfg.idleStopCustomMin) || 1))) * 60;
  }
  return Number(state.cfg.idleStopMode) || 0;
}

function idleStopFieldHtml() {
  const mode = state.cfg.idleStopMode || '0';
  const opts = AUTO_STOP_OPTIONS
    .map(([v, lbl]) => `<option value="${v}" ${mode === v ? 'selected' : ''}>${v === '0' ? '不启用' : lbl}</option>`)
    .join('');
  return `
    <div class="field">
      <label for="cfg-idlestop" title="画面连续静止超过所选时长后自动停止录制并收尾">画面静止自动停止</label>
      <div class="input-action-row">
        <select id="cfg-idlestop">${opts}</select>
        ${mode === 'custom' ? `<input type="number" id="cfg-idlestop-custom" min="1" max="1440" value="${esc(state.cfg.idleStopCustomMin)}" style="width:92px;flex:none;" title="自定义静止时长（分钟）" />` : ''}
      </div>
    </div>`;
}

function bindAutoStopField(panel) {
  $('#cfg-autostop', panel)?.addEventListener('change', (e) => {
    state.cfg.autoStopMode = e.target.value;
    renderConfig();
    renderStartBar();
  });
  $('#cfg-autostop-custom', panel)?.addEventListener('input', (e) => {
    state.cfg.autoStopCustomMin = Math.max(1, Math.min(1440, Number(e.target.value) || 1));
    renderStartBar();
  });
  $('#cfg-idlestop', panel)?.addEventListener('change', (e) => {
    state.cfg.idleStopMode = e.target.value;
    persistQuickPref({ idle_stop_secs: effectiveIdleStopSecs() });
    renderConfig();
    renderStartBar();
  });
  $('#cfg-idlestop-custom', panel)?.addEventListener('input', (e) => {
    state.cfg.idleStopCustomMin = Math.max(1, Math.min(1440, Number(e.target.value) || 1));
    persistQuickPref({ idle_stop_secs: effectiveIdleStopSecs() });
    renderStartBar();
  });
}

function renderConfig() {
  const panel = $('#config-panel');
  if (state.recordMode === 'audio') {
    const audioDir = state.audioOnly.outputDir || state.settings?.output_dir || '';
    panel.innerHTML = `
      <div class="panel-title">输出</div>
      ${autoStopFieldHtml()}
      <div class="field">
        <label>输出目录</label>
        ${state.editingAudioOutDir ? `
        <div class="input-action-row">
          <input type="text" id="cfg-outdir" value="${esc(state.audioOnly.outputDir)}" />
          <button type="button" class="btn-sm btn-ghost" id="btn-done-audio-outdir">完成</button>
          <button type="button" class="btn-sm btn-ghost" id="btn-open-audio-outdir">打开目录</button>
        </div>` : `
        <div class="outdir-compact">
          <span class="outdir-text" title="${esc(audioDir)}">${esc(audioDir || '未设置')}</span>
          <button type="button" class="btn-sm btn-ghost" id="btn-browse-audio-outdir">浏览…</button>
          <button type="button" class="btn-sm btn-ghost" id="btn-open-audio-outdir">打开目录</button>
          <button type="button" class="btn-sm btn-ghost" id="btn-edit-audio-outdir">修改</button>
        </div>`}
        <div class="hint">每个来源输出一个独立 WAV 文件（48kHz），停止即成品。</div>
      </div>
      <div class="notice info">纯录音支持系统音频、麦克风与正在发声的应用，可多选；各来源互不混音。</div>`;
    $('#cfg-outdir')?.addEventListener('input', (e) => { state.audioOnly.outputDir = e.target.value; renderStartBar(); });
    $('#btn-browse-audio-outdir')?.addEventListener('click', async () => {
      try {
        const picked = await api.pickDirectory(state.audioOnly.outputDir || state.settings?.output_dir || null);
        if (picked) { state.audioOnly.outputDir = picked; renderConfig(); renderStartBar(); }
      } catch (e) { toast('err', `选择目录失败：${e}`); }
    });
    $('#btn-edit-audio-outdir')?.addEventListener('click', () => { state.editingAudioOutDir = true; renderConfig(); $('#cfg-outdir')?.focus(); });
    $('#btn-done-audio-outdir')?.addEventListener('click', () => { state.editingAudioOutDir = false; renderConfig(); });
    $('#btn-open-audio-outdir')?.addEventListener('click', () => {
      const dir = state.audioOnly.outputDir.trim() || state.settings?.output_dir || '';
      if (dir) api.openDirectory(dir).catch((e) => toast('err', `打开目录失败：${e}`));
    });
    bindAutoStopField(panel);
    return;
  }

  const c = state.caps;
  const cfg = state.cfg;
  const loopbackOk = c?.loopback_ok !== false;
  const micOk = c?.mic_ok === true && !!state.settings?.mic_device;
  const RESOLUTION_OPTS = [
    ['original', '原始尺寸（随源比例）'],
    ['3840', '长边 ≤ 3840（4K）'],
    ['2560', '长边 ≤ 2560（2K）'],
    ['1920', '长边 ≤ 1920（1080p）'],
    ['1280', '长边 ≤ 1280（720p）'],
  ];
  const resOpts = RESOLUTION_OPTS
    .map(([val, label]) => `<option value="${val}" ${cfg.resolutionCap === val ? 'selected' : ''}>${label}</option>`)
    .join('');

  const selectedMonitors = [...state.selected]
    .filter((k) => k.startsWith('monitor:'))
    .map(findTarget)
    .filter(Boolean);
  const hasMonitorTarget = selectedMonitors.length > 0;
  const hasWindowTarget = [...state.selected].some((k) => k.startsWith('window:'));
  const hasRegionTarget = !!state.regionTarget;
  const micName = micOk ? esc(state.audioDevices.find((d) => d.id === state.settings.mic_device)?.name || state.settings.mic_device) : '';
  const micHint = micOk ? micName : state.caps?.mic_ok !== true ? '权限未允许或无设备' : '未在设置中选择设备';

  // 窗口目标沿用既有全局勾选语义；显示器目标逐屏独立选择（REQ-10/13）。
  let windowHtml = '';
  if (hasWindowTarget) {
    if (!loopbackOk) {
      windowHtml = `
        ${checkRow('cfg-src-system', '系统音频（整机混合）', cfg.srcSystem)}
        ${checkRow('cfg-src-mic', '麦克风', cfg.srcMic, !micOk, micHint)}`;
    } else if (cfg.audioMode === 'isolated') {
      windowHtml = `
        <div class="hint" style="margin:-4px 0 8px;">窗口目标自动携带该应用的独立音轨；同一应用的所有窗口共享一条音轨。</div>
        ${checkRow('cfg-src-mic', '麦克风（独立音轨，不混音）', cfg.srcMic, !micOk, micHint)}`;
    } else {
      const apps = state.audioSources.map((a) =>
        checkRow(`cfg-app-${a.pid}`, `${esc(a.app_name)}`, cfg.srcApps.has(a.pid), false, `${esc(a.process_name)} · PID ${a.pid}${a.active ? '' : ' · 未在发声'}`)).join('');
      windowHtml = `
        ${checkRow('cfg-src-system', '系统音频（整机混合）', cfg.srcSystem)}
        ${checkRow('cfg-src-mic', '麦克风（独立音轨）', cfg.srcMic, !micOk, micHint)}
        <div class="field" style="margin-top:8px;">
          <label>追加应用音源（启动时快照；录制中新增音源不自动加入）</label>
          ${apps || '<div class="empty">当前没有正在发声的应用</div>'}
          <button class="btn-sm btn-ghost" id="cfg-apps-all">全选</button>
        </div>`;
    }
  }

  const monitorHtml = selectedMonitors
    .map((m) => monitorAudioHtml(m, loopbackOk, micOk, micHint))
    .join('');
  const regionHtml = hasRegionTarget ? regionAudioHtml(loopbackOk, micOk, micHint) : '';

  let audioHtml;
  if (!hasWindowTarget && !hasMonitorTarget && !hasRegionTarget) {
    audioHtml = '<div class="hint">选择目标后，此处按目标类型给出可用音源。</div>';
  } else {
    audioHtml = `${windowHtml}${monitorHtml}${regionHtml}`;
  }

  const regionBtn = $('#btn-region-record');
  if (regionBtn) {
    regionBtn.textContent = state.regionTarget
      ? `重选区域（${state.regionTarget.rect.w}×${state.regionTarget.rect.h}）`
      : '框选区域录制';
  }

  panel.innerHTML = `
    <div class="panel-title">录制配置</div>
    <div class="field">
      <label for="cfg-resolution">输出分辨率（随源比例，仅等比缩小）</label>
      <select id="cfg-resolution">${resOpts}</select>
    </div>
    <div class="field-row">
      <div class="field"><label for="cfg-fps">帧率</label>
        <select id="cfg-fps">
          <option value="30" ${cfg.fps === 30 ? 'selected' : ''}>30 fps</option>
          <option value="60" ${cfg.fps === 60 ? 'selected' : ''}>60 fps</option>
        </select>
      </div>
      ${(hasWindowTarget || hasMonitorTarget) ? `
      <div class="field">
        <label for="cfg-video-quality">视频画质（窗口/网页/屏）</label>
        <select id="cfg-video-quality">${qualityOptionsHtml(cfg.videoQuality || 'hd')}</select>
      </div>` : ''}
    </div>
    ${hasRegionTarget ? `
      <div class="hint" style="margin:-4px 0 8px;display:flex;align-items:center;justify-content:space-between;gap:8px;">
        <span>已确认区域：${state.regionTarget.rect.w} × ${state.regionTarget.rect.h} 物理像素；按上方分辨率档位等比缩小。</span>
        <button type="button" id="btn-clear-region" class="btn-sm btn-ghost">清除选区</button>
      </div>
      <div class="field">
        <label for="cfg-region-quality">区域画质</label>
        <select id="cfg-region-quality">${qualityOptionsHtml(cfg.regionQuality)}</select>
        <div class="hint">只调整编码质量，不改变区域尺寸；帧率单独设置。</div>
      </div>` : ''}
    ${checkRow('cfg-cursor', '捕获光标', cfg.cursor)}
    ${hasRegionTarget ? '<div class="hint" style="margin:-4px 0 8px 26px;">关闭时不录入指针，不影响桌面鼠标。</div>' : ''}
    ${hasRegionTarget ? `
      ${checkRow('cfg-region-border', '显示录制范围边框', cfg.regionShowBorder)}
      <div class="hint" style="margin:-4px 0 8px 26px;">沿实际选区显示；不会录入视频，不拦截鼠标，也不抢占焦点。</div>` : ''}
    <div class="field" style="margin-top:8px;">
      <label>音轨模式</label>
      <div class="seg-toggle" title="${esc(hasMonitorTarget ? '显示器目标使用全音轨传输契约：每屏逐项勾选均如实计入；切换模式不清除勾选' : hasRegionTarget ? '区域隔离=仅所选应用各自独立成轨；全音轨=系统+麦克风+追加应用' : '隔离=仅目标应用(+麦克风)独立成轨；全音轨=目标应用+系统+麦克风+追加应用全部独立成轨')}">
        <label class="${cfg.audioMode === 'isolated' ? 'active' : ''} ${loopbackOk ? '' : 'disabled'}" title="仅目标应用${cfg.srcMic ? ' + 麦克风' : ''}，各为独立音轨">
          <input type="radio" name="audio-mode" value="isolated" ${cfg.audioMode === 'isolated' ? 'checked' : ''} ${loopbackOk ? '' : 'disabled'} />应用隔离
        </label>
        <label class="${cfg.audioMode === 'all_tracks' ? 'active' : ''}" title="目标应用 + 系统 + 麦克风 + 追加应用，全部独立成轨">
          <input type="radio" name="audio-mode" value="all_tracks" ${cfg.audioMode === 'all_tracks' ? 'checked' : ''} />全音轨
        </label>
      </div>
    </div>
    <div class="field"><label>音源</label>${audioHtml}</div>
    <div class="field-row">
      ${autoStopFieldHtml()}
      ${idleStopFieldHtml()}
    </div>
    <div class="field">
      <label>输出目录</label>
      ${state.editingOutDir ? `
      <div class="input-action-row">
        <input type="text" id="cfg-outdir" value="${esc(cfg.outputDir)}" />
        <button type="button" class="btn-sm btn-ghost" id="btn-done-outdir">完成</button>
        <button type="button" class="btn-sm btn-ghost" id="btn-open-outdir">打开目录</button>
      </div>` : `
      <div class="outdir-compact">
        <span class="outdir-text" title="${esc(cfg.outputDir || state.settings?.output_dir || '')}">${esc(cfg.outputDir || state.settings?.output_dir || '未设置')}</span>
        <button type="button" class="btn-sm btn-ghost" id="btn-browse-outdir">浏览…</button>
        <button type="button" class="btn-sm btn-ghost" id="btn-open-outdir">打开目录</button>
        <button type="button" class="btn-sm btn-ghost" id="btn-edit-outdir">修改</button>
      </div>`}
    </div>`;

  // 绑定
  $('#cfg-resolution').addEventListener('change', (e) => {
    cfg.resolutionCap = e.target.value;
    persistQuickPref({ resolution_cap: cfg.resolutionCap });
    refreshSizePlan();
    renderStartBar();
  });
  $('#cfg-fps').addEventListener('change', (e) => { cfg.fps = Number(e.target.value); renderStartBar(); });
  $('#cfg-video-quality')?.addEventListener('change', (e) => {
    cfg.videoQuality = e.target.value;
    persistQuickPref({ video_quality: cfg.videoQuality });
    renderStartBar();
  });
  $('#cfg-region-quality')?.addEventListener('change', (e) => {
    cfg.regionQuality = e.target.value;
    persistQuickPref({ region_quality: cfg.regionQuality });
    renderStartBar();
  });
  $('#btn-clear-region')?.addEventListener('click', () => clearRegionSelection());
  $('#cfg-outdir')?.addEventListener('input', (e) => { cfg.outputDir = e.target.value; renderStartBar(); });
  $('#btn-browse-outdir')?.addEventListener('click', async () => {
    try {
      const picked = await api.pickDirectory(cfg.outputDir || state.settings?.output_dir || null);
      if (picked) { cfg.outputDir = picked; renderConfig(); renderStartBar(); }
    } catch (e) { toast('err', `选择目录失败：${e}`); }
  });
  $('#btn-edit-outdir')?.addEventListener('click', () => { state.editingOutDir = true; renderConfig(); $('#cfg-outdir')?.focus(); });
  $('#btn-done-outdir')?.addEventListener('click', () => { state.editingOutDir = false; renderConfig(); });
  $('#btn-open-outdir')?.addEventListener('click', () => {
    const dir = cfg.outputDir.trim() || state.settings?.output_dir || '';
    if (dir) api.openDirectory(dir).catch((e) => toast('err', `打开目录失败：${e}`));
  });
  bindAutoStopField(panel);
  $$('input[name="audio-mode"]', panel).forEach((r) => r.addEventListener('change', () => {
    cfg.audioMode = r.value;
    renderConfig();
    renderStartBar(); // 音轨模式改变会改变 canStart/needs_notice，必须刷新开始栏
  }));
  bindCheck('#cfg-cursor', (v) => { cfg.cursor = v; renderStartBar(); });
  bindCheck('#cfg-region-border', (v) => { cfg.regionShowBorder = v; renderStartBar(); });
  bindCheck('#cfg-src-system', (v) => { cfg.srcSystem = v; renderStartBar(); });
  bindCheck('#cfg-src-mic', (v) => {
    cfg.srcMic = v;
    renderConfig(); // 麦克风勾选会重建音源区
    renderStartBar(); // 同时刷新计划签名/告知门禁
  });
  state.audioSources.forEach((a) => bindCheck(`#cfg-app-${a.pid}`, (v) => { v ? cfg.srcApps.add(a.pid) : cfg.srcApps.delete(a.pid); renderStartBar(); }));
  $('#cfg-apps-all')?.addEventListener('click', () => {
    state.audioSources.forEach((a) => cfg.srcApps.add(a.pid));
    renderConfig(); renderStartBar();
  });

  // 每显示器独立勾选状态（M16/REQ-13）：sources = 恰好所选条目。
  for (const m of selectedMonitors) {
    const sel = state.monitorSel.get(monitorKey(m));
    if (!sel) continue;
    bindCheck(`#cfg-mon-${m.index}-endpoint`, (v) => {
      if (!v) {
        sel.endpointSelected = false;
        sel.systemSelected = true; // 取消端点 → 预选系统混合
      } else {
        const fromMatch = sel.match && sel.match.endpoint && sel.match.endpoint.device_id;
        const deviceId = sel.endpointDeviceId || fromMatch || null;
        if (!deviceId) {
          // REQ-10⑤：Ambiguous/Unmatched 无明确候选时不得取枚举首项。
          // 未在下拉中显式选择具体端点前，保持系统混合并明示。
          sel.endpointSelected = false;
          sel.systemSelected = true;
          toast('warn', '未能唯一匹配输出端点：请先在端点下拉中选择具体设备（当前使用系统混合）');
        } else {
          sel.endpointSelected = true;
          sel.endpointDeviceId = deviceId;
        }
      }
      renderConfig();
      renderStartBar();
    });
    bindCheck(`#cfg-mon-${m.index}-system`, (v) => { sel.systemSelected = v; renderStartBar(); });
    bindCheck(`#cfg-mon-${m.index}-mic`, (v) => { sel.micSelected = v; renderStartBar(); });
    const epSelect = $(`#cfg-mon-${m.index}-endpoint-select`, panel);
    if (epSelect) {
      epSelect.addEventListener('change', () => {
        sel.endpointDeviceId = epSelect.value || null;
        sel.endpointSelected = !!epSelect.value;
        if (!epSelect.value) sel.systemSelected = true;
        renderConfig();
        renderStartBar();
      });
    }
    state.audioSources.forEach((a) => bindCheck(`#cfg-mon-${m.index}-app-${a.pid}`, (v) => {
      v ? sel.apps.add(a.pid) : sel.apps.delete(a.pid);
      renderStartBar();
    }));
  }

  // M18/REQ-23：区域独立音源勾选（仅全音轨显示端点/系统/麦克风；隔离仅应用）。
  if (hasRegionTarget) {
    const ra = state.regionAudio;
    bindCheck('#cfg-region-endpoint', (v) => {
      ra.endpointSelected = v;
      if (!v) ra.endpointDeviceId = '';
      renderConfig();
      renderStartBar();
    });
    const epSelect = $('#cfg-region-endpoint-select', panel);
    if (epSelect) {
      epSelect.addEventListener('change', () => {
        ra.endpointDeviceId = epSelect.value || '';
        ra.endpointSelected = !!epSelect.value;
        renderStartBar();
      });
    }
    bindCheck('#cfg-region-system', (v) => { ra.systemSelected = v; renderStartBar(); });
    bindCheck('#cfg-region-mic', (v) => { ra.micSelected = v; renderStartBar(); });
    state.audioSources.forEach((a) => bindCheck(`#cfg-region-app-${a.pid}`, (v) => {
      v ? ra.apps.add(a.pid) : ra.apps.delete(a.pid);
      renderStartBar();
    }));
  }

  function bindCheck(sel, fn) {
    const el = $(sel, panel);
    if (el) el.addEventListener('change', () => { fn(el.checked); });
  }
}

function checkRow(id, label, checked, disabled = false, sub = '') {
  return `
    <label class="check-row ${disabled ? 'disabled' : ''}">
      <input type="checkbox" id="${id}" ${checked ? 'checked' : ''} ${disabled ? 'disabled' : ''} />
      <span>${label}</span>
      ${sub ? `<span class="sub">${sub}</span>` : ''}
    </label>`;
}

// M16/REQ-10：单显示器音源区（端点自动匹配状态 + 逐项勾选，顺序 endpoint/system/mic/apps）。
function monitorAudioHtml(m, loopbackOk, micOk, micHint) {
  const key = monitorKey(m);
  const sel = state.monitorSel.get(key);
  const match = (sel && sel.match) || matchEndpoint(m, state.renderEndpoints);
  const active = state.renderEndpoints.filter((e) => e.is_active !== false);
  const matchedName = match.endpoint && match.endpoint.friendly_name ? match.endpoint.friendly_name : '';
  const status = match.status === 'matched'
    ? `自动匹配：${matchedName}（ContainerId）`
    : match.status === 'matched_by_hint'
      ? `名称匹配：${matchedName}（仅供参考）`
      : match.status === 'ambiguous'
        ? `未能唯一匹配（${(match.candidates || []).length} 个候选），请确认；确认前使用系统混合`
        : '未能自动匹配；已预选系统混合';
  const endpointId = sel && sel.endpointDeviceId ? sel.endpointDeviceId : '';
  const options = [
    `<option value="" ${endpointId ? '' : 'selected'}>不启用端点（使用系统混合）</option>`,
    ...active.map((e) => `<option value="${esc(e.device_id)}" ${endpointId === e.device_id ? 'selected' : ''}>${esc(e.friendly_name)}${e.is_active ? '' : '（非活动）'}</option>`),
  ].join('');
  const apps = state.audioSources.map((a) =>
    checkRow(`cfg-mon-${m.index}-app-${a.pid}`, `${esc(a.app_name)}`, !!sel && sel.apps.has(a.pid), false, `${esc(a.process_name)} · PID ${a.pid}${a.active ? '' : ' · 未在发声'}`)).join('');
  return `
    <div class="field monitor-audio" data-monitor-key="${esc(key)}" data-monitor-index="${m.index}">
      <label>显示器 ${m.index + 1} · ${esc(m.friendly_name || m.name)} 音源</label>
      <div class="hint" data-match-status>${esc(status)}</div>
      ${loopbackOk ? `
        ${checkRow(`cfg-mon-${m.index}-endpoint`, '该屏输出端点（自动匹配，可手选）', !!sel && sel.endpointSelected)}
        <select id="cfg-mon-${m.index}-endpoint-select" style="margin:2px 0 8px;">${options}</select>` : `
        <div class="notice warn">渲染端点不可用：该屏仅可使用系统/麦克风。</div>`}
      ${checkRow(`cfg-mon-${m.index}-system`, '系统音频（整机混合）', !!sel && sel.systemSelected)}
      ${checkRow(`cfg-mon-${m.index}-mic`, '麦克风（独立音轨）', !!sel && sel.micSelected, !micOk, micHint)}
      <div class="field" style="margin-top:8px;">
        <label>追加应用音源（启动时快照）</label>
        ${apps || '<div class="empty">当前没有正在发声的应用</div>'}
      </div>
    </div>`;
}

// M18/REQ-23：区域音源区（独立分支；隔离仅应用，全音轨可选端点/系统/麦克风/应用）。
function regionAudioHtml(loopbackOk, micOk, micHint) {
  const ra = state.regionAudio;
  const isolated = state.cfg.audioMode === 'isolated' && loopbackOk;
  const apps = state.audioSources.map((a) =>
    checkRow(`cfg-region-app-${a.pid}`, `${esc(a.app_name)}`, ra.apps.has(a.pid), !loopbackOk, `${esc(a.process_name)} · PID ${a.pid}${a.active ? '' : ' · 未在发声'}`)).join('');
  if (isolated) {
    return `
      <div class="field monitor-audio" data-region-audio="isolated">
        <label>区域音源 · 隔离（仅所选应用）</label>
        <div class="hint">仅所选应用各自独立成轨；不隐式加入系统混音/麦克风/端点。</div>
        ${apps || '<div class="empty">当前没有正在发声的应用</div>'}
        <div class="hint">至少选择 1 个应用；否则启动会被拒绝。</div>
      </div>`;
  }
  const active = state.renderEndpoints.filter((e) => e.is_active !== false);
  const endpointId = ra.endpointDeviceId || '';
  const options = [
    `<option value="" ${endpointId ? '' : 'selected'}>不启用端点（使用系统混合）</option>`,
    ...active.map((e) => `<option value="${esc(e.device_id)}" ${endpointId === e.device_id ? 'selected' : ''}>${esc(e.friendly_name)}</option>`),
  ].join('');
  return `
    <div class="field monitor-audio" data-region-audio="all_tracks">
      <label>区域音源 · 全音轨</label>
      <div class="hint">系统 + 麦克风 + 追加应用；可选该屏输出端点（与系统同 ID 时后端去重）。</div>
      ${loopbackOk ? `
        ${checkRow('cfg-region-endpoint', '输出端点（可选，手选）', ra.endpointSelected, !loopbackOk)}
        <select id="cfg-region-endpoint-select" style="margin:2px 0 8px;">${options}</select>` : ''}
      ${checkRow('cfg-region-system', '系统音频（整机混合）', ra.systemSelected)}
      ${checkRow('cfg-region-mic', '麦克风（独立音轨）', ra.micSelected, !micOk, micHint)}
      <div class="field" style="margin-top:8px;">
        <label>追加应用音源（启动时快照）</label>
        ${apps || '<div class="empty">当前没有正在发声的应用</div>'}
      </div>
    </div>`;
}

// 纯录音左栏：音源多选
function renderAudioSourcesPanel(body, store) {
  const micOk = state.caps?.mic_ok === true && !!state.settings?.mic_device;
  const micName = micOk ? esc(state.audioDevices.find((d) => d.id === state.settings.mic_device)?.name || state.settings.mic_device) : '';
  const loopbackOk = state.caps?.loopback_ok !== false;
  const apps = state.audioSources.map((a) =>
    checkRow(`ao-app-${a.pid}`, esc(a.app_name), store.srcApps.has(a.pid), !loopbackOk, `${esc(a.process_name)} · PID ${a.pid}`)).join('');
  body.innerHTML = `
    ${checkRow('ao-system', '系统音频（整机混合）', store.srcSystem)}
    ${checkRow('ao-mic', '麦克风', store.srcMic, !micOk, micOk ? micName : '权限未允许或未选设备')}
    <div class="field" style="margin-top:10px;">
      <label>应用（按进程隔离）</label>
      ${apps || '<div class="empty">当前没有正在发声的应用</div>'}
    </div>
    ${loopbackOk ? '' : '<div class="notice warn">按应用音频在当前系统不可用。</div>'}`;
  const bind = (sel, fn) => { const el = $(sel, body); if (el) el.addEventListener('change', () => { fn(el.checked); renderStartBar(); }); };
  bind('#ao-system', (v) => { store.srcSystem = v; });
  bind('#ao-mic', (v) => { store.srcMic = v; });
  state.audioSources.forEach((a) => bind(`#ao-app-${a.pid}`, (v) => { v ? store.srcApps.add(a.pid) : store.srcApps.delete(a.pid); }));
}

// ---------------------------------------------------------------------------
// 录制视图 — 开始栏与启动
// ---------------------------------------------------------------------------
// M19b2/REQ-3：音源含麦克风/系统/端点 → 开始前需告知确认。
const NOTICE_SOURCE_KINDS = new Set(['mic', 'system', 'render_endpoint']);
const NOTICE_KIND_LABEL = { mic: '麦克风', system: '系统声音', render_endpoint: '显示器输出端点' };

function renderStartBar() {
  const bar = $('#start-bar');
  bar.style.flexWrap = 'wrap'; // 展开摘要面板占整行（inline，不改 styles.css）
  const plan = buildStartPlan();
  // REQ-3：目标/音源/输出/格式任何变化 → 摘要/确认态复位到 Idle，下次启动需重新确认。
  if (state.startConfirm.phase !== 'idle' && state.startConfirm.signature !== plan.signature) {
    state.startConfirm = { phase: 'idle', signature: null };
  }
  const planOpen = state.startConfirm.phase !== 'idle';
  const confirmed = state.startConfirm.phase === 'confirmed';
  const ack = state.settings?.recording_notice_ack === true;
  const confirmPending = confirmed && plan.needs_notice && !ack;
  const label = state.starting
    ? '<span class="spin"></span> 启动中…'
    : confirmPending ? '确认并开始' : plan.buttonLabel;
  bar.innerHTML = `
    <span class="summary">${plan.summary}</span>
    <button class="btn-sm btn-ghost" id="btn-start-detail" ${plan.canExpand || planOpen ? '' : 'disabled'}>${planOpen ? '收起摘要' : '摘要'}</button>
    <span class="muted" style="font-size:12px;white-space:nowrap;" title="全局快捷键可在任意窗口直接开始/停止">Ctrl+Enter · 全局 Ctrl+Shift+R</span>
    <button class="${state.recordMode === 'screen' ? 'btn-rec' : 'btn-primary'}" id="btn-start" ${plan.canStart && !state.starting ? '' : 'disabled'}>${label}</button>
    ${planOpen ? `
      <div id="start-plan" style="flex-basis:100%;border-top:1px solid var(--border);padding-top:8px;">
        ${plan.detail.map((d) => `<div class="hint">${esc(d)}</div>`).join('')}
        ${plan.needs_notice ? `
          <div class="notice warn" id="start-notice" style="margin:6px 0 0;">
            本次录制包含${plan.noticeKinds.map((k) => NOTICE_KIND_LABEL[k]).join('、')}：会记录目标应用之外的声音。
            <div style="margin-top:4px;display:flex;gap:14px;align-items:center;">
              <label style="display:inline-flex;gap:6px;align-items:center;cursor:pointer;">
                <input type="checkbox" id="start-notice-ack" ${ack ? 'checked' : ''} /><span>不再显示此提示</span>
              </label>
              ${confirmPending ? '<button class="btn-sm btn-ghost" id="btn-start-cancel">取消</button>' : ''}
            </div>
          </div>` : ''}
      </div>` : ''}`;
  $('#btn-start').addEventListener('click', onStartClick);
  $('#btn-start-detail').addEventListener('click', () => {
    // 手动摘要只展开内容，不算第一次开始确认；收起/再次点击复位 Idle。
    state.startConfirm = planOpen
      ? { phase: 'idle', signature: null }
      : { phase: 'summary', signature: plan.signature };
    renderStartBar();
  });
  $('#btn-start-cancel')?.addEventListener('click', () => {
    state.startConfirm = { phase: 'idle', signature: null };
    renderStartBar();
  });
  $('#start-notice-ack')?.addEventListener('change', (e) => onNoticeAckChange(e.target));
}

// REQ-4：「不再显示此提示」只保存 ack，不启动；先读当前完整 Settings、
// 仅改该字段再整体保存（保留其他字段）；失败如实提示，不伪装成功。
async function onNoticeAckChange(box) {
  const want = box.checked;
  box.disabled = true;
  try {
    await enqueueSettingsWrite(async () => {
      const cur = await api.getSettings();
      const next = { ...cur, recording_notice_ack: want };
      await api.setSettings(next);
      state.settings = next;
    });
    toast('ok', want ? '已保存：开始前告知不再显示' : '已保存：恢复开始前告知');
  } catch (e) {
    toast('err', `保存失败：${e}`);
  }
  renderStartBar();
}

// M19b2/REQ-3：单一启动计划来源——同时产出启动 DTO、摘要与 needs_notice。
// 覆盖窗口/逐屏/区域/纯录音；纯录音显示 WAV、不含画布/帧率；区域显示最终选区尺寸。
// 零音源不在此拒绝（doStart 保留既有拦截与提示）。
function buildStartPlan() {
  const s = state.settings || {};
  const noticeKindsOf = (sources) =>
    [...new Set(sources.filter((x) => NOTICE_SOURCE_KINDS.has(x.kind)).map((x) => x.kind))];

  if (state.recordMode === 'audio') {
    const a = state.audioOnly;
    const sources = [];
    const labels = [];
    if (a.srcSystem) { sources.push({ kind: 'system' }); labels.push('系统音频'); }
    if (a.srcMic && s.mic_device) { sources.push({ kind: 'mic', device_id: s.mic_device }); labels.push('麦克风'); }
    for (const pid of a.srcApps) {
      const src = state.audioSources.find((x) => x.pid === pid);
      if (src) { sources.push({ kind: 'app', pid: src.pid, created_at_unix_ms: src.created_at_unix_ms ?? 0 }); labels.push(`应用 · ${src.app_name}`); }
    }
    const outDir = a.outputDir.trim() || s.output_dir || '';
    const n = audioOnlySourceCount();
    const dto = [{ sources, output_dir: outDir, _ui_track_labels: labels }];
    const noticeKinds = noticeKindsOf(sources);
    return {
      mode: 'audio',
      dto,
      canStart: n > 0,
      canExpand: n > 0,
      needs_notice: noticeKinds.length > 0,
      noticeKinds,
      buttonLabel: '开始录音',
      summary: n ? `已选 <b>${n}</b> 个音源 · 各输出独立 WAV` : '先在左侧选择至少一个音源',
      detail: [
        `音源：${labels.join('、')}`,
        `输出目录：${outDir} · 格式：WAV（每个来源一个独立文件）`,
      ],
      signature: JSON.stringify({ mode: 'audio', dto }),
    };
  }

  const capLabel = {
    original: '原始尺寸',
    3840: '长边 ≤ 3840',
    2560: '长边 ≤ 2560',
    1920: '长边 ≤ 1920',
    1280: '长边 ≤ 1280',
  }[state.cfg.resolutionCap] || state.cfg.resolutionCap;
  const outDir = state.cfg.outputDir.trim() || s.output_dir || '';
  const fmt = s.output_container === 'mp4' ? 'MP4' : 'MKV';
  const rawTargets = [];
  const routeCfgs = [...state.selected].map((key) => {
    const t = findTarget(key);
    const isViewport = t.hwnd !== undefined && windowModeOf(t.hwnd) === 'viewport';
    const target = t.hwnd !== undefined
      ? { kind: isViewport ? 'viewport' : 'window', hwnd: t.hwnd }
      : { kind: 'monitor', index: t.index };
    rawTargets.push(target);
    const audio = buildAudioPlan(t);
    return {
      target,
      video: {
        resolution_cap: state.cfg.resolutionCap,
        fps: state.cfg.fps,
        cursor: state.cfg.cursor,
        quality: state.cfg.videoQuality || 'hd',
      },
      audio: { mode: audio.mode, sources: audio.sources },
      output_dir: outDir,
      _ui_label: t.hwnd !== undefined
        ? (isViewport ? `${t.app_name} · 网页内容区` : t.app_name)
        : `显示器${t.index + 1} · ${t.name}`,
      _ui_track_labels: audio.labels,
    };
  });
  // M18：区域目标（独立分支；display_device 只用稳定路径或 GDI szDevice）。
  // regionDisplayDevice：null=无区域目标；''=缺稳定标识（doStart 拦截提示）。
  let regionDisplayDevice = null;
  if (state.regionTarget) {
    const rt = state.regionTarget;
    regionDisplayDevice = rt.display?.device_path || rt.display?.device_name || rt.display_device || '';
    const audio = buildRegionAudioPlan();
    const target = {
      kind: 'region',
      display_device: regionDisplayDevice,
      rect: { x: rt.rect.x, y: rt.rect.y, w: rt.rect.w, h: rt.rect.h },
    };
    rawTargets.push(target);
    routeCfgs.push({
      target,
      video: { resolution_cap: state.cfg.resolutionCap, fps: state.cfg.fps, cursor: state.cfg.cursor },
      region_options: { quality: state.cfg.regionQuality, show_border: state.cfg.regionShowBorder },
      audio: { mode: audio.mode, sources: audio.sources },
      output_dir: outDir,
      _ui_label: `区域 ${rt.rect.w}×${rt.rect.h}`,
      _ui_track_labels: audio.labels,
    });
  }
  const planKey = JSON.stringify({ cap: state.cfg.resolutionCap, targets: rawTargets });
  const plannedItems = state.sizePlan.key === planKey ? state.sizePlan.items : [];
  if (plannedItems.length === routeCfgs.length) {
    routeCfgs.forEach((c, i) => {
      if (plannedItems[i]?.source) c.video.expected_source = plannedItems[i].source;
    });
  }
  const sizeBlocked = plannedItems.length === routeCfgs.length
    && plannedItems.some((item) => item && item.status !== 'ok');
  const n = routeCfgs.length;
  const regionBlocked = !!state.regionTarget && regionSourceCount() === 0;
  const canStart = n > 0 && !!state.caps?.encoders.some((e) => e.available) && !regionBlocked && !sizeBlocked;
  const hasNonRegion = routeCfgs.some((route) => route.target.kind !== 'region');
  const targetSummary = [
    hasNonRegion ? `随源比例（${capLabel}）` : '',
    state.regionTarget
      ? `区域 ${state.regionTarget.rect.w}×${state.regionTarget.rect.h} / ${REGION_QUALITY_LABEL[state.cfg.regionQuality]}（${capLabel}）`
      : '',
  ].filter(Boolean).join(' · ');
  let summary = n
    ? `已选 <b>${n}</b> 个目标 · ${targetSummary} · ${state.cfg.fps} fps · 光标：${state.cfg.cursor ? '开' : '关'}${state.regionTarget ? ` · 范围边框：${state.cfg.regionShowBorder ? '开' : '关'}` : ''} · ${state.cfg.audioMode === 'isolated' ? '隔离' : '全音轨'}`
    : '先在左侧选择要录制的窗口或显示器（可多选，每路独立输出）';
  if (regionBlocked) summary += ' · <span class="muted">区域目标尚未选择音源</span>';
  if (sizeBlocked) summary += ' · <span class="muted">存在不可用或不支持的输出尺寸</span>';
  const noticeKinds = noticeKindsOf(routeCfgs.flatMap((c) => c.audio.sources));
  const sizeDesc = (i) => {
    const it = plannedItems[i];
    if (!it) return '';
    if (it.status === 'ok' && it.source && it.output) {
      return ` · 尺寸：${it.source.w}×${it.source.h} → ${it.output.w}×${it.output.h}`;
    }
    return ` · 尺寸不可用：${it.reason || it.status}`;
  };
  return {
    mode: 'screen',
    dto: routeCfgs,
    rawTargets,
    planKey,
    plannedItems,
    regionDisplayDevice,
    canStart,
    canExpand: n > 0,
    needs_notice: noticeKinds.length > 0,
    noticeKinds,
    buttonLabel: n > 1 ? `开始录制（${n} 路）` : '开始录制',
    summary,
    detail: [
      ...routeCfgs.map((c, i) => `目标：${c._ui_label}${sizeDesc(i)} · 音源：${(c._ui_track_labels || []).join('、') || '（无）'}`),
      `输出目录：${outDir} · 成品格式：${fmt} · 输出分辨率：${capLabel} @${state.cfg.fps}fps`,
      ...(state.regionTarget ? [`区域 ${state.regionTarget.rect.w}×${state.regionTarget.rect.h} / ${REGION_QUALITY_LABEL[state.cfg.regionQuality]}：画质只调整编码质量；帧率、分辨率档位与光标为本批视频路共用配置。`] : []),
    ],
    signature: JSON.stringify({ mode: 'screen', dto: routeCfgs, fmt }),
  };
}

let sizePlanSeq = 0;
async function refreshSizePlan() {
  if (state.recordMode !== 'screen' || typeof api.planVideoSizes !== 'function') return;
  const plan = buildStartPlan();
  if (!plan.rawTargets || plan.rawTargets.length === 0) {
    state.sizePlan = { key: '', items: [], loading: false };
    return;
  }
  const seq = ++sizePlanSeq;
  state.sizePlan.loading = true;
  try {
    const items = await api.planVideoSizes(plan.rawTargets, state.cfg.resolutionCap);
    if (seq !== sizePlanSeq) return;
    state.sizePlan = { key: plan.planKey, items: Array.isArray(items) ? items : [], loading: false };
    renderStartBar();
  } catch (_) {
    if (seq === sizePlanSeq) state.sizePlan.loading = false;
  }
}

// M19b2/REQ-3 开始门禁：needs_notice 且未勾选「不再显示」时，
// 第一次点击只展开摘要+告知；第二次「确认并开始」才调用启动 API。
// 仅 app 音源或 ack=true：一次点击启动。Ctrl+Enter 走同一门禁（点按钮）。
async function onStartClick() {
  if (state.starting) return;
  const plan = buildStartPlan();
  if (!plan.canStart) return; // 按钮已禁用；仅作键盘/程序化兜底
  const ack = state.settings?.recording_notice_ack === true;
  if (plan.needs_notice && !ack) {
    if (state.startConfirm.phase !== 'confirmed' || state.startConfirm.signature !== plan.signature) {
      // 首次开始，或手动摘要后的第一次开始：只展开告知，不启动。
      state.startConfirm = { phase: 'confirmed', signature: plan.signature };
      renderStartBar();
      return;
    }
  }
  await doStart(plan);
}

async function doStart(plan) {
  state.starting = true;
  renderStartBar();
  try {
    if (plan.mode === 'screen') {
      if (state.regionTarget && !plan.regionDisplayDevice) {
        toast('warn', '区域目标缺少稳定显示器标识（设备路径/GDI 名称），请重新框选');
        return;
      }
      // 前端预检：任何一路音源为空都会被后端拒绝（批次全成功或回滚），提前拦截并说明
      const empty = plan.dto.filter((c) => c.audio.sources.length === 0);
      if (empty.length) {
        toast('warn', `${empty.map((c) => c._ui_label).join('、')} 没有任何音源：显示器目标请勾选该屏输出端点，或系统音频/麦克风；区域隔离请选择至少一个应用（不静默录制）`);
        return;
      }
      // AC-3：开始前无状态重查一次尺寸计划并与显示值比对；不同则提示重新确认，不启动。
      if (typeof api.planVideoSizes === 'function' && plan.rawTargets?.length) {
        const fresh = await api.planVideoSizes(plan.rawTargets, state.cfg.resolutionCap);
        const prev = plan.plannedItems || [];
        const changed = fresh.length !== plan.dto.length
          || fresh.some((it, i) => !it || it.status !== 'ok'
            || (prev[i]?.source && (it.source?.w !== prev[i].source.w || it.source?.h !== prev[i].source.h)));
        state.sizePlan = { key: plan.planKey, items: fresh, loading: false };
        if (changed) {
          state.startConfirm = { phase: 'idle', signature: null };
          toast('warn', '画面尺寸已变化或不可用，请重新确认');
          return;
        }
        fresh.forEach((it, i) => {
          if (it?.source) plan.dto[i].video.expected_source = it.source;
        });
      }
      const { route_ids } = await api.startRoutes(plan.dto);
      const autoStopSecs = effectiveAutoStopSecs();
      const idleStopSecs = effectiveIdleStopSecs();
      route_ids.forEach((id, i) => registerRoute(id, {
        kind: 'video',
        label: plan.dto[i]._ui_label,
        icon: plan.dto[i].target.kind === 'window' ? ICONS.window : ICONS.monitor,
        trackLabels: plan.dto[i]._ui_track_labels,
        autoStopMs: autoStopSecs > 0 ? autoStopSecs * 1000 : 0,
      }));
      if (autoStopSecs > 0) {
        api.scheduleAutoStop?.(route_ids, autoStopSecs).catch((e) => toast('warn', `定时自动停止设置失败：${e}`));
      }
      if (idleStopSecs > 0) {
        api.setIdleStop?.(route_ids, idleStopSecs).catch((e) => toast('warn', `画面静止停止设置失败：${e}`));
      }
      state.selected.clear();
      state.regionTarget = null;
      state.regionRequestId = null;
      const hints = [
        autoStopSecs > 0 ? `${fmtTime(autoStopSecs * 1000)} 后自动停止` : '',
        idleStopSecs > 0 ? `静止 ${fmtTime(idleStopSecs * 1000)} 自动停止` : '',
      ].filter(Boolean);
      toast('ok', hints.length ? `已开始 ${route_ids.length} 路录制（${hints.join(' · ')}）` : `已开始 ${route_ids.length} 路录制`);
    } else {
      const labels = plan.dto[0]._ui_track_labels;
      // 后端契约：一次调用 N 源 → N 个共享 handle 的 route id（任一停止即整组停止）
      const { route_ids } = await api.startAudioOnly(plan.dto);
      const autoStopSecs = effectiveAutoStopSecs();
      route_ids.forEach((id, i) => registerRoute(id, {
        kind: 'audio',
        label: labels[i] ? `录音 · ${labels[i]}` : `录音 ${i + 1}`,
        icon: ICONS.mic,
        trackLabels: [labels[i] || `来源 ${i + 1}`],
        autoStopMs: autoStopSecs > 0 ? autoStopSecs * 1000 : 0,
      }));
      if (autoStopSecs > 0) {
        api.scheduleAutoStop?.(route_ids, autoStopSecs).catch((e) => toast('warn', `定时自动停止设置失败：${e}`));
      }
      toast('ok', autoStopSecs > 0 ? `已开始录音（${route_ids.length} 个来源，${fmtTime(autoStopSecs * 1000)} 后自动停止）` : `已开始录音（${route_ids.length} 个来源）`);
    }
    renderLeftPanel();
  } catch (e) {
    toast('err', `启动失败：${e}`);
  } finally {
    state.starting = false;
    // REQ-3：启动失败/完成均复位到 Idle；每次新启动尝试都需重新确认。
    state.startConfirm = { phase: 'idle', signature: null };
    renderStartBar();
  }
}

function audioOnlySourceCount() {
  const s = state.audioOnly;
  return (s.srcSystem ? 1 : 0) + (s.srcMic ? 1 : 0) + s.srcApps.size;
}

function buildAudioPlan(target) {
  const cfg = state.cfg;
  const loopbackOk = state.caps?.loopback_ok !== false;
  const isWindow = target?.hwnd !== undefined;
  // M16/REQ-13：显示器目标逐屏独立选择；sources = 恰好所有已勾选条目，
  // 顺序 [endpoint, system, mic, apps]；传输契约固定 mode=all_tracks。
  if (!isWindow) {
    const sel = state.monitorSel.get(monitorKey(target));
    if (sel) {
      const built = buildMonitorSources(
        sel,
        state.renderEndpoints,
        state.settings?.mic_device,
        (pid) => state.audioSources.find((x) => x.pid === pid),
      );
      return { mode: 'all_tracks', sources: built.sources, labels: built.labels };
    }
    // 兜底（理论上 reconcile 已建状态）：按匹配结果预选端点或系统混合。
    const match = matchEndpoint(target, state.renderEndpoints);
    const sources = [];
    const labels = [];
    if (match.status === 'matched' || match.status === 'matched_by_hint') {
      sources.push({ kind: 'render_endpoint', device_id: match.endpoint.device_id });
      labels.push(`端点 · ${match.endpoint.friendly_name}`);
    } else {
      sources.push({ kind: 'system' });
      labels.push('系统音频');
    }
    if (cfg.srcMic && state.settings?.mic_device) {
      sources.push({ kind: 'mic', device_id: state.settings.mic_device });
      labels.push('麦克风');
    }
    return { mode: 'all_tracks', sources, labels };
  }
  // 后端校验（E_INVALID_AUDIO_PLAN）：isolated 不得包含 system 音源（隔离=目标应用轨[+麦克风]）。
  const mode = (loopbackOk && cfg.audioMode === 'isolated' && isWindow) ? 'isolated' : 'all_tracks';
  const sources = [];
  const labels = [];
  const addApp = (pid, created, name) => {
    if (sources.some((s) => s.kind === 'app' && s.pid === pid)) return;
    sources.push({ kind: 'app', pid, created_at_unix_ms: created ?? 0 });
    labels.push(`应用 · ${name}`);
  };
  if (isWindow && loopbackOk) {
    addApp(target.pid, target.created_at_unix_ms, target.app_name);
    if (mode === 'all_tracks' && cfg.srcSystem) { sources.push({ kind: 'system' }); labels.push('系统音频'); }
  } else if (!isWindow && cfg.srcSystem) {
    sources.push({ kind: 'system' });
    labels.push('系统音频');
  } else if (isWindow && !loopbackOk && cfg.srcSystem) {
    // 降级环境（无进程环回）：窗口目标只余系统/麦克风可选
    sources.push({ kind: 'system' });
    labels.push('系统音频');
  }
  if (cfg.srcMic && state.settings?.mic_device) {
    sources.push({ kind: 'mic', device_id: state.settings.mic_device });
    labels.push('麦克风');
  }
  if (mode === 'all_tracks' && loopbackOk) {
    for (const pid of cfg.srcApps) {
      const a = state.audioSources.find((x) => x.pid === pid);
      if (a) addApp(a.pid, a.created_at_unix_ms, a.app_name);
    }
  }
  return { mode, sources, labels };
}

// M18/REQ-23：区域音轨计划独立分支（不得复用显示器 buildAudioPlan）。
function buildRegionAudioPlan() {
  const cfg = state.cfg;
  const ra = state.regionAudio;
  const loopbackOk = state.caps?.loopback_ok !== false;
  const mode = (loopbackOk && cfg.audioMode === 'isolated') ? 'isolated' : 'all_tracks';
  const sources = [];
  const labels = [];
  const addApp = (pid, created, name) => {
    if (sources.some((s) => s.kind === 'app' && s.pid === pid)) return;
    sources.push({ kind: 'app', pid, created_at_unix_ms: created ?? 0 });
    labels.push(`应用 · ${name}`);
  };
  if (mode === 'isolated') {
    // 区域隔离 = 仅所选应用（不隐式设备混音/麦克风/端点）。
    for (const pid of ra.apps) {
      const a = state.audioSources.find((x) => x.pid === pid);
      if (a) addApp(a.pid, a.created_at_unix_ms, a.app_name);
    }
    return { mode, sources, labels };
  }
  // 顺序 [endpoint, system, mic, apps]（与显示器/窗口标签序一致）。
  if (ra.endpointSelected && ra.endpointDeviceId) {
    const ep = state.renderEndpoints.find((e) => e.device_id === ra.endpointDeviceId);
    sources.push({ kind: 'render_endpoint', device_id: ra.endpointDeviceId });
    labels.push(`端点 · ${ep?.friendly_name || ra.endpointDeviceId}`);
  }
  if (ra.systemSelected) {
    sources.push({ kind: 'system' });
    labels.push('系统音频');
  }
  if (ra.micSelected && state.settings?.mic_device) {
    sources.push({ kind: 'mic', device_id: state.settings.mic_device });
    labels.push('麦克风');
  }
  for (const pid of ra.apps) {
    const a = state.audioSources.find((x) => x.pid === pid);
    if (a) addApp(a.pid, a.created_at_unix_ms, a.app_name);
  }
  return { mode, sources, labels };
}

function regionSourceCount() {
  const ra = state.regionAudio;
  if (state.cfg.audioMode === 'isolated' && state.caps?.loopback_ok !== false) return ra.apps.size;
  return (ra.endpointSelected ? 1 : 0) + (ra.systemSelected ? 1 : 0)
    + (ra.micSelected && state.settings?.mic_device ? 1 : 0) + ra.apps.size;
}

// 启动执行已并入 doStart(plan)（M19b2/REQ-3：DTO 由 buildStartPlan 单一来源产出）。

function registerRoute(id, meta) {
  const existing = state.routes.get(id);
  if (existing) {
    // REQ-12：重注册只补充展示元数据，不重置状态/起始时间/成品路径。
    // 已有终态（done/failed）不得因启动回包/快照再次注册而降级。
    Object.assign(existing, meta);
  } else {
    state.routes.set(id, {
      id, ...meta,
      state: 'starting',
      startedAt: Date.now(),
      error: null, progress: 0, path: null, paths: null,
    });
  }
  // 应用先于注册到达的事件（后端可能在 start_routes 返回前已推送终态/recording）
  const pending = pendingStates.get(id);
  if (pending) {
    pendingStates.delete(id);
    applyPending(state.routes.get(id), pending);
  }
  renderRoutes();
}

// 早于注册到达的 route_state/route_error/route_finalized 暂存
// （真实后端下 subscribe 快照与启动回包存在时序竞争；M16/REQ-12）。
const pendingStates = new Map();

function mergePending(id, patch) {
  const prev = pendingStates.get(id) || {};
  const prevVersioned = Number.isFinite(prev.revision);
  const nextVersioned = Number.isFinite(patch.revision);
  // 未知路也遵守单调 revision；旧/重复事件不得复活 shown 或覆盖首因。
  if (prevVersioned && nextVersioned && patch.revision <= prev.revision) return false;
  let accepted = patch;
  if (prevVersioned && !nextVersioned) {
    // 旧无 revision 数据只走状态通道，不覆盖已版本化元数据/诊断。
    accepted = { ...patch };
    delete accepted.region_recording;
    delete accepted.capture_warning;
    delete accepted.revision;
  }
  const incomingState = accepted.state ? mapState(accepted.state) : undefined;
  let nextState = incomingState || prev.state;
  // REQ-12：注册前缓存的事件同样受终态单调护栏约束——已缓存 done/failed 后，
  // 迟到的更早状态不得覆盖；done（成品就绪）优先于 failed。
  if (prev.state && isTerminal(prev.state)) {
    if (!incomingState || !isTerminal(incomingState)) nextState = prev.state;
    else nextState = prev.state === 'done' || incomingState === 'done' ? 'done' : 'failed';
  }
  const previousRegion = prev.region_recording;
  const incomingRegion = accepted.region_recording;
  const regionRecording = incomingRegion
    ? {
        ...(previousRegion || {}),
        ...incomingRegion,
        ...(incomingRegion.border_error === undefined && previousRegion?.border_error
          ? { border_error: previousRegion.border_error }
          : {}),
      }
    : previousRegion;
  pendingStates.set(id, {
    ...prev,
    ...accepted,
    state: nextState,
    error: accepted.error || prev.error,
    paths: accepted.paths || prev.paths,
    final_path: accepted.final_path || prev.final_path,
    stop_notice: prev.stop_notice || accepted.stop_notice,
    region_recording: regionRecording,
    capture_warning: accepted.capture_warning || prev.capture_warning,
  });
  return true;
}

// ---------------------------------------------------------------------------
// 录制视图 — 录制中卡片
// ---------------------------------------------------------------------------
const STATE_LABEL = {
  starting: ['准备中', 'warn'],
  recording: ['录制中', 'rec'],
  paused: ['已暂停', 'warn'],
  stopping: ['停止中', 'warn'],
  finalizing: ['收尾中', 'warn'],
  done: ['已完成', 'ok'],
  failed: ['失败', 'err'],
  error: ['错误', 'err'],
};

function routeElapsedMs(r) {
  const pausedTotal = (r.pausedMs || 0) + (r.pausedAt ? Date.now() - r.pausedAt : 0);
  const end = r.finishedAt || Date.now();
  return Math.max(0, end - r.startedAt - pausedTotal);
}

function formatRouteTimer(r) {
  const elapsed = routeElapsedMs(r);
  return r.autoStopMs > 0 ? `${fmtTime(elapsed)} / ${fmtTime(r.autoStopMs)}` : fmtTime(elapsed);
}

function renderRoutes() {
  const mount = $('#routes-mount');
  const routes = [...state.routes.values()];
  const active = routes.filter((r) => !['done', 'failed'].includes(r.state)).length;
  $('#nav-rec-count').hidden = active === 0;
  $('#nav-rec-count').textContent = active;

  if (!routes.length) { mount.innerHTML = ''; return; }
  const anyActive = routes.some((r) => ['recording', 'paused', 'starting'].includes(r.state));
  const dismissible = routes.filter((r) => ['done', 'failed', 'error'].includes(r.state));
  mount.innerHTML = `
    <div class="routes-head">
      <span class="rec-dot" ${anyActive ? '' : 'style="animation:none;background:var(--text-faint);"'}></span>
      <h3>录制任务（${routes.length}）</h3>
      <span class="spacer" style="flex:1;"></span>
      ${dismissible.length ? `<button class="btn-sm btn-ghost" id="btn-clear-done">一键移除（${dismissible.length}）</button>` : ''}
      <button class="btn-sm btn-rec" id="btn-stop-all" ${anyActive ? '' : 'disabled'}>全部停止</button>
    </div>
    <div class="routes-grid">${routes.map(routeCard).join('')}</div>`;

  $('#btn-clear-done')?.addEventListener('click', () => {
    dismissible.forEach((r) => state.routes.delete(r.id));
    renderRoutes();
  });
  $('#btn-stop-all').addEventListener('click', async () => {
    try { await api.stopAll(); } catch (e) { toast('err', `全部停止失败：${e}`); }
  });
  $$('[data-edit-timer]', mount).forEach((b) => b.addEventListener('click', () => {
    const r = state.routes.get(b.dataset.editTimer);
    if (!r) return;
    r.editingTimer = !r.editingTimer;
    renderRoutes();
  }));
  $$('[data-timer-add]', mount).forEach((b) => b.addEventListener('click', async () => {
    const [id, deltaSecStr] = b.dataset.timerAdd.split(':');
    const r = state.routes.get(id);
    if (!r) return;
    const elapsed = routeElapsedMs(r);
    const deltaMs = Number(deltaSecStr) * 1000;
    const nextMs = (r.autoStopMs > elapsed ? r.autoStopMs : elapsed) + deltaMs;
    const remSecs = Math.max(1, Math.round((nextMs - elapsed) / 1000));
    try {
      await api.scheduleAutoStop?.([id], remSecs);
      r.autoStopMs = nextMs;
      r.autoStopTriggered = false;
      renderRoutes();
      toast('ok', `已更新定时停止：${fmtTime(nextMs)}`);
    } catch (e) { toast('err', `修改定时失败：${e}`); }
  }));
  $$('[data-timer-apply]', mount).forEach((b) => b.addEventListener('click', async () => {
    const id = b.dataset.timerApply;
    const r = state.routes.get(id);
    const inp = $(`[data-timer-input="${id}"]`, mount);
    if (!r || !inp) return;
    const mins = Math.max(1, Math.min(1440, Math.round(Number(inp.value) || 0)));
    const elapsed = routeElapsedMs(r);
    const nextMs = mins * 60_000;
    if (nextMs <= elapsed) {
      toast('warn', `目标总时长须大于当前已录时长（${fmtTime(elapsed)}）`);
      return;
    }
    const remSecs = Math.max(1, Math.round((nextMs - elapsed) / 1000));
    try {
      await api.scheduleAutoStop?.([id], remSecs);
      r.autoStopMs = nextMs;
      r.autoStopTriggered = false;
      r.editingTimer = false;
      renderRoutes();
      toast('ok', `已更新定时停止：${fmtTime(nextMs)}`);
    } catch (e) { toast('err', `修改定时失败：${e}`); }
  }));
  $$('[data-timer-clear]', mount).forEach((b) => b.addEventListener('click', async () => {
    const id = b.dataset.timerClear;
    const r = state.routes.get(id);
    if (!r) return;
    try {
      await api.scheduleAutoStop?.([id], 0);
      r.autoStopMs = 0;
      r.autoStopTriggered = false;
      r.editingTimer = false;
      renderRoutes();
      toast('ok', '已取消定时自动停止');
    } catch (e) { toast('err', `取消定时失败：${e}`); }
  }));
  $$('[data-pause]', mount).forEach((b) => b.addEventListener('click', async () => {
    b.disabled = true;
    try { await api.pauseRoute(b.dataset.pause); } catch (e) { toast('err', `暂停失败：${e}`); b.disabled = false; }
  }));
  $$('[data-resume]', mount).forEach((b) => b.addEventListener('click', async () => {
    b.disabled = true;
    try { await api.resumeRoute(b.dataset.resume); } catch (e) { toast('err', `继续失败：${e}`); b.disabled = false; }
  }));
  $$('[data-stop]', mount).forEach((b) => b.addEventListener('click', async () => {
    b.disabled = true;
    try { await api.stopRoute(b.dataset.stop); } catch (e) { toast('err', `停止失败：${e}`); b.disabled = false; }
  }));
  $$('[data-reveal]', mount).forEach((b) => b.addEventListener('click', () => {
    api.revealFile(b.dataset.reveal).catch((e) => toast('err', `打开位置失败：${e}`));
  }));
  $$('[data-dismiss]', mount).forEach((b) => b.addEventListener('click', () => {
    state.routes.delete(b.dataset.dismiss);
    renderRoutes();
  }));
}

function routeCard(r) {
  const [stateLabel, tone] = STATE_LABEL[r.state] || [r.state, ''];
  const running = ['starting', 'recording', 'paused'].includes(r.state);
  const cls = ['error', 'failed'].includes(r.state) ? 'error' : r.state === 'done' ? 'done' : r.state === 'recording' ? 'recording' : '';
  const timer = r.state === 'done' && r.finishedAt
    ? `<span class="route-timer small">时长 ${fmtTime(routeElapsedMs(r))}</span>`
    : r.state === 'failed'
    ? `<span class="route-timer small muted">已停止</span>`
    : `<span class="route-timer" data-timer="${r.id}">${formatRouteTimer(r)}</span>`;

  const regionMetaHtml = r.regionRecording ? (() => {
    const rr = r.regionRecording;
    const borderLabel = {
      off: '范围边框：关闭', shown: '范围边框：显示中',
      closed: '范围边框：已关闭', unavailable: '范围边框：不可用',
    }[rr.border] || `范围边框：${rr.border || '未知'}`;
    const rect = rr.rect ? `区域 ${rr.rect.w}×${rr.rect.h} · ` : '';
    return `<div class="muted" style="font-size:12px;margin:5px 0;">${esc(rect)}${esc(REGION_QUALITY_LABEL[rr.quality] || rr.quality || '未知画质')} · ${esc(rr.fps)} fps · 光标：${rr.cursor ? '开' : '关'} · ${esc(borderLabel)}</div>`;
  })() : '';

  let bodyHtml = '';
  if (running) {
    // route_level 暂无数据源（M9-B §8-1）：真实模式下录制 3s 无电平事件则如实标注
    bodyHtml = r.levelNote
      ? '<div class="muted" style="font-size:12.5px;">电平读数待管线接入，录制本身不受影响。</div>'
      : r.trackLabels.map((l, i) => `
      <div class="meter-row">
        <span class="lbl" title="${esc(l)}">${esc(l)}</span>
        <span class="meter"><i data-meter="${r.id}:${i}"></i></span>
      </div>`).join('');
  } else if (r.state === 'finalizing') {
    bodyHtml = `
      <div class="muted" style="font-size:12.5px;">正在后台合并分段并校验，可继续进行其它操作。</div>
      <div class="progress"><i style="width:${Math.round((r.progress || 0) * 100)}%"></i></div>`;
  } else if (r.state === 'stopping') {
    bodyHtml = '<div class="muted" style="font-size:12.5px;">已请求停止，正在后台收尾（合并分段并校验）…</div>';
  } else if (r.state === 'done') {
    bodyHtml = (r.paths || [r.path]).filter(Boolean).map((p) => `<div class="route-path">${esc(p)}</div>`).join('');
  }
  const errHtml = r.error ? `<div class="route-err">${esc(r.error.code)}：${esc(r.error.message)}</div>` : '';
  const noticeHtml = r.stopNotice
    ? (['E_IDLE_STOP', 'E_AUTO_STOP'].includes(r.stopNotice.code)
      ? `<div class="notice info" style="margin:6px 0;">${esc(r.stopNotice.detail || '已自动停止并收尾')}</div>`
      : `<div class="route-err">${esc(r.stopNotice.code)}${r.stopNotice.endpoint ? `（${esc(r.stopNotice.endpoint)}）` : ''}：${esc(r.stopNotice.detail || '目标端点已失效；已保留已录制内容')}</div>`)
    : '';
  // B19（REQ-9 / ui-spec §3.5）：error 与 borderError 诊断完全一致（code+message 均相同）时
  // 只渲染一个 route-err（保留先渲染的 r.error 块）；不同诊断各自保留。盲尾缀移除：冻结元数据行
  // 已示「范围边框：异常关闭」，诊断文案本身已含「请检查成品」。仅影响渲染，不改卡片数据。
  const borderSameAsError = r.borderError && r.error
    && r.borderError.code === r.error.code
    && r.borderError.message === r.error.message;
  const borderErrorHtml = r.borderError && !borderSameAsError
    ? `<div class="route-err">${esc(r.borderError.code)}：${esc(r.borderError.message)}</div>`
    : '';
  const captureWarningHtml = r.captureWarning
    ? `<div class="notice warn" style="margin:6px 0;">${esc(r.captureWarning.code)}：${esc(r.captureWarning.message)}</div>`
    : '';

  const firstPath = r.state === 'done' ? (r.paths || [r.path]).filter(Boolean)[0] : '';
  const canEditTimer = ['recording', 'paused'].includes(r.state);
  const suggestMin = Math.max(1, Math.ceil((r.autoStopMs || (routeElapsedMs(r) + 300_000)) / 60_000));
  const timerEditHtml = (canEditTimer && r.editingTimer) ? `
      <div class="timer-edit">
        <button type="button" class="btn-xs" data-timer-add="${r.id}:60">+1分</button>
        <button type="button" class="btn-xs" data-timer-add="${r.id}:300">+5分</button>
        <button type="button" class="btn-xs" data-timer-add="${r.id}:600">+10分</button>
        <input type="number" min="1" max="1440" value="${suggestMin}" data-timer-input="${r.id}" title="目标总时长（分钟）" />
        <span class="muted" style="font-size:11.5px;">分</span>
        <button type="button" class="btn-xs active" data-timer-apply="${r.id}">应用</button>
        ${r.autoStopMs > 0 ? `<button type="button" class="btn-xs" data-timer-clear="${r.id}">取消定时</button>` : ''}
      </div>` : '';
  return `
    <div class="route-card ${cls}">
      <div class="route-head">
        <span class="icon">${r.icon}</span>
        <span class="name" title="${esc(r.label)}">${esc(r.label)}</span>
        <span class="badge ${tone}">${r.state === 'recording' ? '<span class="rec-dot"></span>' : ''}${stateLabel}</span>
      </div>
      ${timer}
      ${regionMetaHtml}
      ${bodyHtml}
      ${timerEditHtml}
      ${errHtml}
      ${noticeHtml}
      ${borderErrorHtml}
      ${captureWarningHtml}
      <div class="route-foot">
        ${canEditTimer ? `<button class="btn-sm btn-ghost" data-edit-timer="${r.id}">${r.autoStopMs > 0 ? '改定时' : '设定时'}</button>` : ''}
        <span class="spacer"></span>
        ${r.state === 'recording' ? `<button class="btn-sm btn-ghost" data-pause="${r.id}">暂停</button>` : ''}
        ${r.state === 'paused' ? `<button class="btn-sm btn-primary" data-resume="${r.id}">继续</button>` : ''}
        ${running ? `<button class="btn-sm btn-rec" data-stop="${r.id}">停止</button>` : ''}
        ${firstPath ? `<button class="btn-sm btn-ghost" data-reveal="${esc(firstPath)}">打开位置</button>` : ''}
        ${['done', 'failed'].includes(r.state) ? `<button class="btn-sm btn-ghost" data-dismiss="${r.id}">移除</button>` : ''}
      </div>
    </div>`;
}

// 计时器：500ms 步进刷新录制中卡片（暂停态冻结时长；mock 模式兜底触发定时自动停止）
setInterval(() => {
  for (const r of state.routes.values()) {
    if (!['starting', 'recording'].includes(r.state)) continue;
    const el = $(`[data-timer="${r.id}"]`);
    if (el) el.textContent = formatRouteTimer(r);
    if (isMock && r.autoStopMs > 0 && !r.autoStopTriggered && routeElapsedMs(r) >= r.autoStopMs) {
      r.autoStopTriggered = true;
      api.stopRoute(r.id).catch(() => {});
    }
    if (!isMock && !r.levelSeen && !r.levelNote && Date.now() - r.startedAt > 3000) {
      r.levelNote = true;
      renderRoutes();
    }
  }
}, 500);

// ---------------------------------------------------------------------------
// 事件（Channel）
// ---------------------------------------------------------------------------
function routeEventMeta(evt) {
  return {
    revision: evt.revision,
    region_recording: evt.region_recording,
    capture_warning: evt.capture_warning,
  };
}

subscribeEvents((evt) => {
  switch (evt.event) {
    case '_snapshot': {
      // subscribe 返回的状态快照（REQ-31 UI 重绑）：重建仍在活动的路由卡片与恢复列表。
      // 快照不含目标名/音轨标签（RouteStateOut 仅 id/state/final_path），重建卡片以 id 为名。
      // M16/REQ-12：迟到旧快照不得覆盖已收到的终态（mergeSnapshotRoute 终态护栏）。
      const snap = evt.snapshot || {};
      for (const rs of snap.routes || []) {
        if (!state.routes.has(rs.id)) {
          registerRoute(rs.id, { kind: 'video', label: rs.id, icon: ICONS.window, trackLabels: [] });
        }
        mergeSnapshotRoute(state.routes.get(rs.id), rs);
      }
      if (Array.isArray(snap.recovery)) {
        state.recovery = snap.recovery;
        renderRecovery();
      }
      renderRoutes();
      break;
    }
    case 'route_state': {
      const r = state.routes.get(evt.id);
      if (!r) {
        mergePending(evt.id, {
          state: evt.state, final_path: evt.final_path, stop_notice: evt.stop_notice,
          ...routeEventMeta(evt),
        });
        return;
      }
      const prevState = r.state;
      applyRouteState(r, evt.state, evt.final_path, evt.stop_notice, routeEventMeta(evt));
      if (prevState !== 'paused' && r.state === 'paused') {
        r.pausedAt = Date.now();
      } else if (prevState === 'paused' && r.state !== 'paused' && r.pausedAt) {
        r.pausedMs = (r.pausedMs || 0) + (Date.now() - r.pausedAt);
        r.pausedAt = null;
      }
      renderRoutes();
      break;
    }
    case 'capture_warning': {
      // 非终态独立诊断：只合并 sticky warning，绝不复用 route_error。
      const r = state.routes.get(evt.id);
      if (!r) {
        mergePending(evt.id, {
          state: evt.state, stop_notice: evt.stop_notice, ...routeEventMeta(evt),
        });
        return;
      }
      applyRouteState(r, evt.state || r.state, evt.final_path || null, evt.stop_notice || null, routeEventMeta(evt));
      renderRoutes();
      break;
    }
    case 'route_level': {
      // track 为 "a0"/"a1"… 字符串（M9-B §3.3）；mock 用数字下标，两种都兼容
      const ti = typeof evt.track === 'number' ? evt.track : Number(String(evt.track).replace(/\D/g, '')) || 0;
      const r = state.routes.get(evt.id);
      if (r) r.levelSeen = true;
      const bar = $(`[data-meter="${evt.id}:${ti}"]`);
      if (bar) bar.style.width = `${Math.round(Math.min(1, evt.rms) * 100)}%`;
      break;
    }
    case 'route_error': {
      const r = state.routes.get(evt.id);
      if (!r) {
        // 终态早于启动回包：先缓存（未知 route_id），注册后应用。
        mergePending(evt.id, {
          state: 'failed',
          error: { code: evt.code, message: evt.message },
          stop_notice: evt.stop_notice,
          ...routeEventMeta(evt),
        });
        return;
      }
      // route_error 为终态事件（M9-B §3.3）；后续若仍有 route_finalized（保留内容的
      // 优雅停止）则以 finalize 为准覆盖状态，错误框保留展示。
      const changed = applyRouteError(r, evt.code, evt.message, evt.severity, routeEventMeta(evt));
      if (!changed) break;
      if (evt.stop_notice && !r.stopNotice) r.stopNotice = evt.stop_notice;
      renderRoutes();
      toast(evt.severity === 'error' ? 'err' : 'warn', `${r.label}：${evt.message}`);
      break;
    }
    case 'route_finalized': {
      const r = state.routes.get(evt.id);
      if (!r) {
        const changed = mergePending(evt.id, {
          state: 'finalized',
          final_path: evt.path,
          path: evt.path,
          paths: evt.paths,
          stop_notice: evt.stop_notice,
          ...routeEventMeta(evt),
        });
        if (changed) toast('ok', '录制已就绪', evt.path);
        renderRoutes();
        break;
      }
      const changed = applyRouteFinalized(r, evt.path, evt.paths, evt.stop_notice, routeEventMeta(evt));
      if (changed) toast('ok', `${r.label}已就绪`, evt.path);
      renderRoutes();
      break;
    }
    case 'recovery_found':
      loadRecovery();
      break;
    case 'merge_progress': {
      // 仅 mock 会发（后端 sr-merge 同步 API 无进度钩子，M9-B §8-3）；
      // 收到事件则从不定态进度条切换为确定进度。
      state.merge.progress = evt.progress;
      const wrap = $('#merge-progress .progress');
      if (wrap) {
        wrap.classList.remove('indet');
        wrap.firstElementChild.style.width = `${Math.round(evt.progress * 100)}%`;
      }
      break;
    }
  }
});

// ---------------------------------------------------------------------------
// 副视图代理（截图 / 合并 / 设置 / 关于 → ui/views.js）
// ---------------------------------------------------------------------------
const views = window.SRViews?.create({
  state, api, $, $$, esc, fmtWhen, fileStamp, ICONS,
  toast, refreshTargets, enqueueSettingsWrite, applySettingsDefaults,
}) || {
  renderScreenshotView() {}, renderShotLists() {}, renderShotHistory() {},
  renderMerge() {}, renderMergeList() {}, renderSettings() {}, renderAbout() {}, bindEvents() {},
};
const renderScreenshotView = () => views.renderScreenshotView();
const renderShotLists = () => views.renderShotLists();
const renderShotHistory = () => views.renderShotHistory();
const renderMerge = () => views.renderMerge();
const renderMergeList = () => views.renderMergeList();
const renderSettings = () => views.renderSettings();
const renderAbout = () => views.renderAbout();

// AC-8 / AC-9：清除已确认未开录的区域目标（只移除区域，不触碰其他选中目标/在录路由/文件，
// 并使任何在途请求代次失效，防迟到确认复活）。
function clearRegionSelection() {
  state.regionTarget = null;
  state.regionRequestId = null;
  state.startConfirm = { phase: 'idle', signature: null };
  renderConfig();
  refreshSizePlan();
  renderStartBar();
}

// M18/REQ-21：主窗先建立监听并确认就绪，再打开 record overlay。
let regionListenerPromise = null;
function ensureRegionTargetListener() {
  if (!regionListenerPromise) {
    regionListenerPromise = Promise.all([
      api.listenRegionTarget((payload) => {
        if (!payload || !payload.rect) return;
        // M18b + 009B AC-9：只接受当前 request_id 的单次交付；stale/已清除后迟到事件忽略。
        if (!state.regionRequestId || payload.request_id !== state.regionRequestId) {
          console.debug('[app] 忽略 stale region_target_added:', payload.request_id, '当前:', state.regionRequestId);
          return;
        }
        state.regionTarget = {
          display: payload.display || { device_name: '', device_path: null },
          rect: payload.rect,
          request_id: payload.request_id,
        };
        state.regionRequestId = null; // 成功交付：当前请求结束
        renderConfig();
        refreshSizePlan();
        renderStartBar();
        toast('ok', `区域已就绪：${payload.rect.w} × ${payload.rect.h}`);
      }),
      api.listenRegionRecordCancelled((payload) => {
        if (!payload || payload.request_id !== state.regionRequestId) return;
        // 009B AC-8：取消本次框选仅结束本次请求，保留既有已确认区域（首次框选时本就为 null）。
        state.regionRequestId = null;
        renderConfig();
        renderStartBar();
      }),
    ]).catch((e) => {
      regionListenerPromise = null;
      throw e;
    });
  }
  return regionListenerPromise;
}

function newRegionRequestId() {
  if (window.crypto && typeof window.crypto.randomUUID === 'function') return window.crypto.randomUUID();
  return `region-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

$('#btn-region-record').addEventListener('click', async (e) => {
  const btn = e.currentTarget;
  btn.disabled = true;
  try {
    await ensureRegionTargetListener();
    // 009B AC-8：重选框选不提前清空旧区域；仅在新区域成功确认时替换，取消/失败保留旧区域。
    const requestId = newRegionRequestId();
    state.regionRequestId = requestId;
    await api.openRegionOverlay('record', requestId);
  } catch (err) {
    state.regionRequestId = null;
    toast('err', `无法打开区域录制覆盖层：${err}`);
  } finally {
    btn.disabled = false;
  }
});

function persistQuickPref(patch) {
  if (!state.settings || !api?.setSettings) return;
  enqueueSettingsWrite(async () => {
    const base = await api.getSettings();
    const next = { ...base, ...patch };
    await api.setSettings(next);
    state.settings = next;
  }).catch(() => {});
}

function applySettingsDefaults() {
  const s = state.settings;
  if (!s) return;
  state.cfg.fps = s.fps;
  state.cfg.cursor = s.cursor;
  state.cfg.audioMode = s.default_audio_mode;
  if (s.video_quality) state.cfg.videoQuality = s.video_quality;
  if (s.region_quality) state.cfg.regionQuality = s.region_quality;
  if (s.resolution_cap) state.cfg.resolutionCap = s.resolution_cap;
  if (Number.isFinite(s.idle_stop_secs)) {
    const secs = Math.max(0, Math.floor(s.idle_stop_secs));
    const preset = AUTO_STOP_OPTIONS.find(([v]) => v !== 'custom' && Number(v) === secs);
    if (preset) {
      state.cfg.idleStopMode = preset[0];
    } else if (secs > 0) {
      state.cfg.idleStopMode = 'custom';
      state.cfg.idleStopCustomMin = Math.max(1, Math.min(1440, Math.round(secs / 60)));
    }
  }
  if (!state.cfg.outputDir) state.cfg.outputDir = s.output_dir;
  if (!state.audioOnly.outputDir) state.audioOnly.outputDir = s.output_dir;
}

// ---------------------------------------------------------------------------
// 恢复横幅（AC-10 / REQ-22）
// ---------------------------------------------------------------------------
async function loadRecovery() {
  try {
    const { sessions } = await api.recoverSessions();
    state.recovery = sessions;
  } catch (e) {
    toast('err', `恢复扫描失败：${e}`);
    state.recovery = [];
  }
  renderRecovery();
}

function renderRecovery() {
  const mount = $('#recovery-mount');
  mount.innerHTML = state.recovery.map((s) => {
    // M9-B §8-7/8-8 规则：
    //  - 全部路由已收尾（final_path 非空 / state=final）→ 已收尾残留，仅给「清理」
    //  - 启动回滚空会话（manifest_ok 且无密封段无尾段）→ 仅给「清理」
    //  - active=true → 不给「丢弃」（discard_session 无条件删目录）
    const allFinal = s.routes.length > 0 && s.routes.every((r) => r.final_path || r.state === 'final');
    const emptyResidue = s.manifest_ok && !(s.sealed_segments && s.sealed_segments.length) && !s.tail_segment;
    const cleanupOnly = allFinal || emptyResidue;
    const title = allFinal ? '历史会话（已收尾，原段保留）'
      : emptyResidue ? '空会话残留（启动失败回滚）'
      : '发现未收尾的录制会话';
    const routeDesc = s.routes.map((r) => `${esc(r.name)}（${r.segments} 段）`).join('、') || '无路由记录';
    const meta = cleanupOnly
      ? `会话 ${esc(s.session_id)} · 开始于 ${fmtWhen(s.created_at)} · ${s.dir ? esc(s.dir) : ''}`
      : `会话 ${esc(s.session_id)} · ${s.routes.length} 路（${routeDesc}）· 开始于 ${fmtWhen(s.created_at)} — 上次程序异常退出，已写入的分段未丢失，可收尾为成品或丢弃。`;
    const buttons = cleanupOnly
      ? '<button class="btn-sm" data-act="discard">清理</button>'
      : `<button class="btn-sm btn-primary" data-act="finalize">收尾</button>
         ${s.active ? '' : '<button class="btn-sm" data-act="discard">丢弃</button>'}`;
    return `
    <div class="recovery-banner" data-session="${esc(s.session_id)}">
      <span class="spin" hidden></span>
      <div class="grow">
        <div class="title">${title}</div>
        <div class="meta">${meta}</div>
      </div>
      ${buttons}
    </div>`;
  }).join('');

  $$('.recovery-banner', mount).forEach((banner) => {
    const id = banner.dataset.session;
    const spin = $('.spin', banner);
    $$('button', banner).forEach((btn) => btn.addEventListener('click', async () => {
      if (btn.dataset.act === 'discard' && btn.dataset.confirm !== '1') {
        btn.dataset.confirm = '1';
        btn.textContent = btn.textContent === '清理' ? '确认清理？（会话目录将删除）' : '确认丢弃？（分段将删除）';
        btn.classList.add('btn-rec');
        return;
      }
      $$('button', banner).forEach((b) => (b.disabled = true));
      spin.hidden = false;
      try {
        if (btn.dataset.act === 'finalize') {
          const res = await api.finalizeSession(id);
          const finals = res?.finals || [];
          toast('ok', `会话收尾完成（${finals.length} 个成品）`, finals[0]?.path);
        } else {
          await api.discardSession(id);
          toast('ok', '已清理该会话的残留分段');
        }
        state.recovery = state.recovery.filter((x) => x.session_id !== id);
        banner.remove();
      } catch (e) {
        spin.hidden = true;
        $$('button', banner).forEach((b) => (b.disabled = false));
        toast('err', `操作失败：${e}（残留分段已保留，可重试）`);
      }
    }));
  });
}

// ---------------------------------------------------------------------------
// 键盘操作
// ---------------------------------------------------------------------------
document.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
    // REQ-3：与开始按钮同一门禁；按住重复触发不算第二次确认。
    if (e.repeat) return;
    if (state.view === 'record') $('#btn-start')?.click();
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r') {
    if (state.view === 'record') { e.preventDefault(); refreshTargets(); }
  }
});

// ---------------------------------------------------------------------------
// 初始化
// ---------------------------------------------------------------------------
async function init() {
  $('#env-badge').textContent = isMock ? '演示数据（mock）' : '已连接后端';
  $('#env-badge').classList.toggle('real', !isMock);

  try { state.settings = await api.getSettings(); } catch (e) { toast('err', `读取设置失败：${e}`); }
  applySettingsDefaults();
  try { state.audioDevices = await api.listAudioDevices(); } catch { state.audioDevices = []; }
  try {
    state.caps = await api.probeCapabilities();
    $('#nav-foot-os').textContent = `Windows ${state.caps.os_build}`;
  } catch (e) {
    state.caps = null;
    toast('err', `环境探测失败：${e}`);
  }

  renderCaps();
  renderLeftPanel();
  renderConfig();
  renderStartBar();
  renderShotHistory();
  loadRecovery();
  refreshTargets();
  // REQ-21 就绪顺序：主窗先建监听（就绪确认）再允许打开 record overlay。
  ensureRegionTargetListener().catch((e) => console.warn('[app] region_target_added 监听失败：', e));
  // 全局快捷键（Ctrl+Shift+R 启停录制 · Ctrl+Shift+S 区域截图）
  api.listenGlobalToggle?.(() => {
    const hasRecording = [...state.routes.values()].some((r) => ['recording', 'paused'].includes(r.state));
    if (hasRecording) {
      api.stopAll().catch((e) => toast('err', `全部停止失败：${e}`));
    } else if (!state.starting) {
      const btn = $('#btn-start');
      if (btn && !btn.disabled) btn.click();
    }
  }).catch(() => {});
  api.listenGlobalRegionShot?.(() => {
    api.openRegionOverlay().catch((e) => toast('err', `无法打开区域截图覆盖层：${e}`));
  }).catch(() => {});

  // 合并视图拖入 .mkv / .mp4 文件（Tauri tauri://drag-drop）
  api.listenFileDrop?.((paths) => {
    if (state.view !== 'merge' || !Array.isArray(paths) || !paths.length) return;
    const valid = paths.filter((p) => /\.(mkv|mp4)$/i.test(p));
    if (!valid.length) { toast('warn', '仅支持拖入 .mkv 或 .mp4 文件'); return; }
    const existing = new Set([
      ...state.recentFiles.map((f) => f.path),
      ...state.merge.extra,
    ]);
    let added = 0;
    for (const p of valid) {
      if (!existing.has(p)) { state.merge.extra.push(p); existing.add(p); added++; }
      state.merge.picked.add(p);
    }
    renderMergeList();
    toast('ok', added ? `已拖入并勾选 ${added} 个文件` : `已勾选 ${valid.length} 个文件`);
  }).catch(() => {});

  // 录制模式切换
  $$('#mode-tabs button').forEach((b) => b.addEventListener('click', () => {
    state.recordMode = b.dataset.mode;
    $$('#mode-tabs button').forEach((x) => x.classList.toggle('active', x === b));
    renderLeftPanel();
    renderConfig();
    renderStartBar();
  }));
  views.bindEvents();
  $('#btn-clear-selected')?.addEventListener('click', () => {
    state.selected.clear();
    updateTargetList();
    renderConfig();
    refreshSizePlan();
    renderStartBar();
  });
  $('#btn-refresh').addEventListener('click', refreshTargets);
}

init();
})();
