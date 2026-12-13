// ============================================================================
// tests/ui/region_controls.test.cjs — 007 区域录制：画质/边框/光标 UI 与路状态
// revision 合约（TDD Red；REQ-1/2/3/4/8/9 + specs/007 §3.4 + docs/design/ui-spec.md §3.5）
//
// 运行：node tests/ui/region_controls.test.cjs      （失败 exit 1）
//
// 三段（全部零第三方依赖）：
//   A) ui/route-state.js revision 合约深测（Node VM，无浏览器）
//   B) ui/app.js buildStartPlan/事件接线（Node VM + 假 document，不执行 init()）
//   C) 真实 ui/index.html mock 模式（headless Chrome CDP，复用 tools/ui/*.mjs 模式）
//
// —— 本文件编码的生产合约（Green 实现须满足，测试不迁就现状）——
// 控件（designer §3.5）：
//   * <select id="cfg-region-quality">：值恰为 standard/hd/high，默认 'hd'；
//   * <input type="checkbox" id="cfg-region-border">：默认不勾选（false）；
//   * 两者仅在存在区域目标时渲染；不添加第二个光标开关（唯一 #cfg-cursor）；
//   * 会话内状态字段：state.cfg.regionQuality（'standard'|'hd'|'high'，默认 'hd'）、
//     state.cfg.regionShowBorder（boolean，默认 false）。
// DTO（007 §3.1/§3.4、REQ-8）：
//   * 仅区域路携带 region_options: { quality, show_border }（恰两键）；
//   * 非区域路（窗口/显示器）一律不携带；cursor 仍走全部视频路共用的 video.cursor；
//   * video 内不出现 quality/show_border 字段。
// 路状态 revision 合约（007 §3.4）——route-state.js 最小扩展（保持旧调用形态兼容）：
//   applyRouteState(r, rawState, finalPath, stopNotice, meta?)
//   applyRouteFinalized(r, path, paths, stopNotice, meta?)
//   applyRouteError(r, code, message, severity, meta?)
//   mergeSnapshotRoute(r, rs) / applyPending(r, pending)   // rs/pending 直接携带下列字段
//     meta / rs / pending 可携带：{ revision, region_recording?, capture_warning? }
//   卡片落卡字段：r.revision、r.regionRecording（rect/quality/fps/cursor/border）、
//     r.borderError（独立诊断，来自 region_recording.border_error）、r.captureWarning。
//   规则：较新同状态合并元数据并提升 revision；较旧 revision 整体拒绝（含 route_error
//   终态路径——迟到的旧版本错误不得把已版本化卡片打成 failed）；相同 revision 幂等；
//   缺字段不清除诊断；无 revision 数据不得覆盖已版本化元数据（状态通道照旧，但
//   capture_warning/route_error 等新诊断/终态事件一律携带 revision+完整可展示元数据，
//   不要求实现接受无 revision 的新事件写入已版本化卡片）；终态护栏保留、旧 shown
//   不复活；stop_notice 首因不被后到终态覆盖；非终态 capture_warning 不使卡片失败。
// ============================================================================
'use strict';

const { createServer } = require('node:http');
const { spawn } = require('node:child_process');
const { readFile, mkdtemp, rm, stat } = require('node:fs/promises');
const { existsSync } = require('node:fs');
const { tmpdir } = require('node:os');
const path = require('node:path');
const vm = require('node:vm');

const ROOT = path.resolve(__dirname, '..', '..');
const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.png': 'image/png',
  '.json': 'application/json',
};

let failed = 0;
function check(name, ok, detail = '') {
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${ok ? '' : ` — ${detail}`}`);
  if (!ok) failed++;
}
const norm = (s) => String(s ?? '').replace(/\s+/g, '');
const okOpts = (o, q, b) =>
  !!o && typeof o === 'object' && !Array.isArray(o) &&
  o.quality === q && o.show_border === b && Object.keys(o).length === 2;

async function main() {
// ── 生产源码 ────────────────────────────────────────────────────────────────
const routeStateSrc = await readFile(path.join(ROOT, 'ui', 'route-state.js'), 'utf8');
const endpointSrc = await readFile(path.join(ROOT, 'ui', 'endpoint-match.js'), 'utf8');
const appSrc = await readFile(path.join(ROOT, 'ui', 'app.js'), 'utf8');
const apiSrc = await readFile(path.join(ROOT, 'ui', 'api.js'), 'utf8');

// ============================================================================
// A) ui/route-state.js — revision 合约（Node VM）
// ============================================================================
function loadRouteState() {
  const sandbox = {};
  sandbox.globalThis = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(routeStateSrc, sandbox, { filename: 'ui/route-state.js' });
  return sandbox.SRRouteState;
}

function newCard(state = 'starting') {
  return {
    id: 'r1', kind: 'video', label: 'L', icon: 'i', trackLabels: [],
    state, startedAt: 1000, error: null, progress: 0, path: null, paths: null,
  };
}
/** region_recording 样例（007 §3.4 DTO 形状） */
const rr = (border, withError = false) => ({
  rect: { x: 10, y: 20, w: 1280, h: 720 },
  quality: 'hd', fps: 30, cursor: true, border,
  ...(withError ? { border_error: { code: 'E_REGION_BORDER_LOST', message: '范围边框异常关闭' } } : {}),
});

console.log('── A. route-state.js revision 合约 ──');
{
  const RS = loadRouteState();

  // A1 较新同状态合并元数据
  {
    const r = newCard('recording');
    const ret1 = RS.applyRouteState(r, 'recording', null, null,
      { revision: 3, region_recording: rr('shown') });
    const t1 = ret1 === true && r.revision === 3 &&
      r.regionRecording?.border === 'shown' && r.regionRecording?.quality === 'hd';
    const ret2 = RS.applyRouteState(r, 'recording', null, null,
      { revision: 5, region_recording: rr('closed', true) });
    const t2 = ret2 === true && r.state === 'recording' && r.revision === 5 &&
      r.regionRecording?.border === 'closed' && r.borderError?.code === 'E_REGION_BORDER_LOST';
    check('[A/007§3.4/REQ-7] 较新同状态事件合并元数据并提升 revision', t1 && t2,
      `rev=${r.revision} border=${r.regionRecording?.border} err=${r.borderError?.code}`);
  }

  // A2 较旧 revision 整体拒绝
  {
    const r = newCard('recording');
    RS.applyRouteState(r, 'recording', null, null, { revision: 5, region_recording: rr('closed') });
    const ret = RS.applyRouteState(r, 'stopping', 'p.mkv', { code: 'E_USER_STOP' },
      { revision: 2, region_recording: rr('shown') });
    check('[A/007§3.4] 较旧 revision 整体拒绝（状态/路径/notice/元数据均不回退）',
      ret === false && r.state === 'recording' && r.revision === 5 &&
      r.regionRecording?.border === 'closed' && r.path === null && !r.stopNotice,
      `ret=${ret} state=${r.state} rev=${r.revision} border=${r.regionRecording?.border}`);
  }

  // A3 相同 revision 幂等
  {
    const r = newCard('recording');
    RS.applyRouteState(r, 'recording', null, null, { revision: 5, region_recording: rr('closed') });
    const ret = RS.applyRouteState(r, 'recording', null, null,
      { revision: 5, region_recording: rr('shown') });
    check('[A/007§3.4] 相同 revision 幂等（不重放/不覆盖元数据）',
      ret === false && r.regionRecording?.border === 'closed',
      `ret=${ret} border=${r.regionRecording?.border}`);
  }

  // A4 缺字段不清除诊断
  {
    const r = newCard('recording');
    RS.applyRouteState(r, 'recording', null, null,
      { revision: 5, region_recording: rr('closed', true) });
    RS.applyRouteState(r, 'recording', null, null,
      { revision: 7, capture_warning: { code: 'E_REGION_BORDER_LOST', message: '请检查成品' } });
    const t1 = r.regionRecording?.border === 'closed' && r.borderError?.code === 'E_REGION_BORDER_LOST' &&
      r.captureWarning?.code === 'E_REGION_BORDER_LOST';
    RS.applyRouteState(r, 'recording', null, null, { revision: 9 });
    const t2 = r.regionRecording?.border === 'closed' && r.borderError?.code === 'E_REGION_BORDER_LOST' &&
      r.captureWarning?.code === 'E_REGION_BORDER_LOST';
    check('[A/007§3.4/REQ-7] 缺失字段不清除独立 border_error / capture_warning', t1 && t2,
      `border=${r.regionRecording?.border} err=${r.borderError?.code} warn=${r.captureWarning?.code}`);
  }

  // A5 旧无 revision 不能覆盖已版本化
  {
    const r = newCard('recording');
    RS.applyRouteState(r, 'recording', null, null, { revision: 9, region_recording: rr('closed') });
    RS.mergeSnapshotRoute(r, { state: 'recording', region_recording: rr('shown'), capture_warning: { code: 'X' } });
    const t1 = r.revision === 9 && r.regionRecording?.border === 'closed' && !r.captureWarning;
    // 状态通道兼容：无 revision 旧事件的 state/final_path 仍按既有规则生效
    const r2 = newCard('recording');
    r2.revision = 2;
    RS.mergeSnapshotRoute(r2, { state: 'stopping', final_path: 'f.mkv' });
    const t2 = r2.state === 'stopping' && r2.path === 'f.mkv';
    check('[A/007§3.4] 旧无 revision 数据不能覆盖已版本化元数据（状态通道照旧）', t1 && t2,
      `rev=${r.revision} border=${r.regionRecording?.border} r2=${r2.state}/${r2.path}`);
  }

  // A6 无版本卡片可接收无 revision 元数据（旧事件/mock 同形兼容）
  {
    const r = newCard('recording');
    RS.mergeSnapshotRoute(r, { state: 'recording', region_recording: rr('shown') });
    check('[A/007§3.4] 无版本卡片可接收无 revision 元数据（mock/旧事件兼容）',
      r.regionRecording?.border === 'shown',
      `border=${r.regionRecording?.border}`);
  }

  // A7 pending 未知路缓存保留元数据与首因 notice
  {
    const r = newCard('starting');
    RS.applyPending(r, {
      state: 'recording', revision: 2,
      stop_notice: { code: 'E_USER_STOP', detail: '首因' },
      region_recording: rr('shown'),
      capture_warning: { code: 'E_REGION_BORDER_LOST', message: 'w' },
    });
    const t1 = r.state === 'recording' && r.revision === 2 && r.regionRecording?.border === 'shown' &&
      r.captureWarning?.code === 'E_REGION_BORDER_LOST' && r.stopNotice?.code === 'E_USER_STOP';
    // 首因保留：后到不同 stop_notice 不得覆盖
    RS.applyRouteState(r, 'recording', null, { code: 'E_ENDPOINT_LOST' }, { revision: 3 });
    const t2 = r.stopNotice?.code === 'E_USER_STOP';
    check('[A/007§3.4/§3.3] pending 未知路缓存保留元数据与首因 stop_notice', t1 && t2,
      `state=${r.state} rev=${r.revision} notice=${r.stopNotice?.code} warn=${r.captureWarning?.code}`);
  }

  // A8 终态保留冻结配置；finalize 不覆盖已有首因
  {
    const r = newCard('recording');
    RS.applyRouteState(r, 'recording', null, { code: 'E_USER_STOP', detail: 'a' },
      { revision: 2, region_recording: rr('shown') });
    RS.applyRouteFinalized(r, 'f.mkv', ['f.mkv'], { code: 'E_TARGET_LOST', detail: 'b' },
      { revision: 3, region_recording: rr('closed') });
    check('[A/007§3.4/REQ-2] 终态保留冻结启动配置；finalize 首因 notice 不被覆盖',
      r.state === 'done' && r.path === 'f.mkv' && r.stopNotice?.code === 'E_USER_STOP' &&
      r.regionRecording?.border === 'closed' && r.regionRecording?.quality === 'hd' &&
      r.regionRecording?.fps === 30 && r.regionRecording?.cursor === true,
      `state=${r.state} notice=${r.stopNotice?.code} border=${r.regionRecording?.border} q=${r.regionRecording?.quality}`);
  }

  // A9 终态护栏：迟到 shown / 旧非终态不复活
  {
    const r = newCard('recording');
    RS.applyRouteFinalized(r, 'f.mkv', null, null, { revision: 3, region_recording: rr('closed') });
    const ret = RS.applyRouteState(r, 'recording', null, null, { revision: 2, region_recording: rr('shown') });
    RS.mergeSnapshotRoute(r, { state: 'recording', region_recording: rr('shown') });
    RS.applyRouteState(r, 'recording', null, null);
    check('[A/007§3.4] 终态护栏：较旧/无 revision 的 shown 与旧非终态不得复活',
      ret === false && r.state === 'done' && r.regionRecording?.border === 'closed',
      `ret=${ret} state=${r.state} border=${r.regionRecording?.border}`);
  }

  // A10 非终态 capture_warning 不失败
  {
    const r = newCard('recording');
    r.revision = 1;
    RS.applyRouteState(r, 'recording', null, null,
      { revision: 2, capture_warning: { code: 'E_REGION_BORDER_LOST', message: 'w' } });
    const t1 = r.state === 'recording' && !r.error && r.captureWarning?.code === 'E_REGION_BORDER_LOST';
    RS.applyRouteFinalized(r, 'g.mkv', null, null,
      { revision: 3, capture_warning: { code: 'E_REGION_BORDER_LOST', message: 'w2' } });
    check('[A/007§3.4/REQ-7] 非终态 capture_warning 不使卡片失败（done 卡仍保留警告）',
      t1 && r.state === 'done' && !r.error && r.captureWarning?.code === 'E_REGION_BORDER_LOST',
      `state=${r.state} error=${JSON.stringify(r.error)} warn=${r.captureWarning?.code}`);
  }

  // A11 旧调用形态兼容（回归护栏：现有 runner 依赖的 3/4 参形态不变）
  {
    const r = newCard('starting');
    const c1 = RS.applyRouteState(r, 'recording', null, null) === true;
    const c2 = RS.applyRouteState(r, 'finalized', 'p.mkv', { code: 'S' }) === true &&
      r.state === 'done' && r.path === 'p.mkv';
    const c3 = RS.mergeSnapshotRoute(r, { state: 'failed' }) === false && r.state === 'done';
    const e = newCard('recording');
    RS.applyRouteError(e, 'E_X', 'm');
    const c4 = e.state === 'failed' && e.error?.code === 'E_X';
    const p = newCard('starting');
    RS.applyPending(p, { state: 'finalized', final_path: 'q.mkv' });
    const c5 = p.state === 'done' && p.path === 'q.mkv';
    check('[A/回归] 旧调用形态保持兼容（4 参 applyRouteState / 3 参 finalize / 2 参 snapshot / pending）',
      c1 && c2 && c3 && c4 && c5, `${c1},${c2},${c3},${c4},${c5}`);
  }
}

// ============================================================================
// B) ui/app.js — buildStartPlan 矩阵 / 摘要 / 签名 / 事件接线（Node VM，不跑 init）
// ============================================================================
function fakeElement() {
  return {
    innerHTML: '', textContent: '', value: '', hidden: false, checked: false, disabled: false,
    style: {}, dataset: {}, firstChild: { textContent: '' },
    classList: { toggle() {}, add() {}, remove() {}, contains() { return false; } },
    addEventListener() {}, removeEventListener() {}, appendChild() {}, remove() {},
    querySelector() { return fakeElement(); }, querySelectorAll() { return []; },
  };
}
function fakeDocument() {
  return {
    querySelector() { return fakeElement(); },
    querySelectorAll() { return []; },
    createElement() { return fakeElement(); },
    addEventListener() {},
  };
}

function loadApp() {
  const sandbox = {
    console,
    setTimeout: () => 0, clearTimeout: () => {},
    setInterval: () => 0, clearInterval: () => {},
    location: { search: '' },
    document: fakeDocument(),
    SR: {
      api: {
        listenRegionTarget: async () => () => {},
        listenRegionRecordCancelled: async () => () => {},
      },
      isMock: true,
      subscribeEvents: (fn) => { sandbox.__evt007 = fn; return () => {}; },
    },
  };
  sandbox.window = sandbox;
  sandbox.globalThis = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(endpointSrc, sandbox, { filename: 'ui/endpoint-match.js' });
  vm.runInContext(routeStateSrc, sandbox, { filename: 'ui/route-state.js' });
  const marker = '\ninit();';
  const idx = appSrc.lastIndexOf(marker);
  if (idx < 0) throw new Error('app.js 未找到 init() 引导调用');
  const instrumented = `${appSrc.slice(0, idx)}
window.__APP007__ = { state, buildStartPlan, renderStartBar, registerRoute, routeCard };
${appSrc.slice(idx + marker.length)}`;
  vm.runInContext(instrumented, sandbox, { filename: 'ui/app.js' });
  return { app: sandbox.__APP007__, dispatch: (evt) => sandbox.__evt007(evt) };
}

function primeScene(app, { withMonitor = false, withRegion = true } = {}) {
  const s = app.state;
  s.settings = {
    fps: 30, cursor: true, default_audio_mode: 'isolated', output_dir: 'C:\\rec',
    mic_device: 'mic-1', output_container: 'mkv', recording_notice_ack: false,
  };
  s.caps = {
    loopback_ok: true, mic_ok: true, os_build: '19045',
    encoders: [{ name: 'h264_nvenc', available: true }],
    canvas_limits: { max_w: 3840, max_h: 2160 },
  };
  s.windows = [{ hwnd: 66050, title: 'Doc', app_name: 'App', process_name: 'app.exe', pid: 123, created_at_unix_ms: 1 }];
  s.monitors = withMonitor
    ? [{ index: 0, name: '主屏', device_path: 'DP-1', width: 1920, height: 1080, primary: true }]
    : [];
  s.monitorSel = withMonitor
    ? new Map([['path:DP-1', { endpointSelected: false, endpointDeviceId: '', systemSelected: true, micSelected: false }]])
    : new Map();
  s.audioSources = [{ pid: 123, app_name: 'App', process_name: 'app.exe', created_at_unix_ms: 1, active: true }];
  s.renderEndpoints = [];
  s.regionAudio = { endpointSelected: false, endpointDeviceId: '', systemSelected: true, micSelected: false, apps: new Set([123]) };
  s.regionTarget = withRegion
    ? { display: { device_name: '\\\\.\\DISPLAY1', device_path: 'DP-1' }, rect: { x: 10, y: 20, w: 1280, h: 720 }, request_id: 'req-1' }
    : null;
  const sel = new Set(['window:66050']);
  if (withMonitor) sel.add('monitor:0');
  s.selected = sel;
  s.cfg.canvas = '1920x1080';
  s.cfg.fps = 30;
  s.cfg.cursor = true;
  s.cfg.audioMode = 'isolated';
}

console.log('── B. app.js buildStartPlan / 事件接线 ──');
{
  // B1 默认 DTO
  {
    const { app } = loadApp();
    primeScene(app);
    const plan = app.buildStartPlan();
    const region = plan.dto.find((c) => c.target.kind === 'region');
    const win = plan.dto.find((c) => c.target.kind === 'window');
    check('[B/REQ-1/4] 默认 DTO：区域路 region_options={quality:"hd",show_border:false}（恰两键）',
      !!region && okOpts(region.region_options, 'hd', false) && !!win,
      `region_options=${JSON.stringify(region?.region_options)}`);
  }

  // B2 3×2×2×2 矩阵
  {
    const { app } = loadApp();
    primeScene(app);
    let mOpt = true, mWin = true, mCur = true, mFps = true, mVid = true, bad = '';
    for (const q of ['standard', 'hd', 'high']) {
      for (const b of [false, true]) {
        for (const c of [false, true]) {
          for (const f of [30, 60]) {
            app.state.cfg.regionQuality = q;
            app.state.cfg.regionShowBorder = b;
            app.state.cfg.cursor = c;
            app.state.cfg.fps = f;
            const plan = app.buildStartPlan();
            const region = plan.dto.find((x) => x.target.kind === 'region');
            const win = plan.dto.find((x) => x.target.kind === 'window');
            if (!region || !win || !okOpts(region.region_options, q, b)) { mOpt = false; bad ||= `${q}/${b}/${c}/${f}`; }
            if (win && ('region_options' in win)) { mWin = false; bad ||= `${q}/${b}/${c}/${f}`; }
            if (region && win && (region.video.cursor !== c || win.video.cursor !== c)) { mCur = false; bad ||= `${q}/${b}/${c}/${f}`; }
            if (region && region.video.fps !== f) { mFps = false; bad ||= `${q}/${b}/${c}/${f}`; }
            if (region && ('quality' in region.video || 'show_border' in region.video)) { mVid = false; bad ||= `${q}/${b}/${c}/${f}`; }
          }
        }
      }
    }
    check('[B/REQ-1/4] 3×2×2×2 矩阵：区域路 region_options 随画质/边框组合（恰两键）', mOpt, bad);
    check('[B/REQ-8] 3×2×2×2 矩阵：窗口路一律不携带 region_options', mWin, bad);
    check('[B/REQ-3] 3×2×2×2 矩阵：cursor 为全部视频路共用（video.cursor，含区域路）', mCur, bad);
    check('[B/REQ-2] 3×2×2×2 矩阵：fps 进入区域路 video.fps', mFps, bad);
    check('[B/REQ-1] 3×2×2×2 矩阵：video 内不出现 quality/show_border 字段', mVid, bad);
  }

  // B3 混合窗口+显示器+区域：窗口/显示器 DTO 不变
  {
    const { app } = loadApp();
    primeScene(app, { withMonitor: true });
    app.state.cfg.regionQuality = 'high';
    app.state.cfg.regionShowBorder = true;
    app.state.cfg.cursor = false;
    const plan = app.buildStartPlan();
    const others = plan.dto.filter((c) => c.target.kind !== 'region');
    const t1 = others.length === 2 && others.every((c) => !('region_options' in c));
    const t2 = others.every((c) => c.video.resolution_cap === 'original' &&
      c.video.fps === 30 && c.video.cursor === false);
    const region = plan.dto.find((c) => c.target.kind === 'region');
    const t3 = okOpts(region?.region_options, 'high', true);
    check('[B/REQ-8] 混合批次：窗口/显示器 DTO 不变（无 region_options、画布/fps/cursor 不受区域档位影响）',
      t1 && t2 && t3, `others=${JSON.stringify(others.map((c) => Object.keys(c)))}`);
  }

  // B4 无区域目标批次
  {
    const { app } = loadApp();
    primeScene(app, { withMonitor: true, withRegion: false });
    app.state.cfg.regionQuality = 'high';
    app.state.cfg.regionShowBorder = true;
    const plan = app.buildStartPlan();
    check('[B/REQ-8] 无区域目标批次：所有路均不携带 region_options',
      plan.dto.length === 2 && plan.dto.every((c) => !('region_options' in c)),
      JSON.stringify(plan.dto.map((c) => c.target.kind)));
  }

  // B5 短摘要（区域在场）
  {
    const { app } = loadApp();
    primeScene(app); // 区域+窗口
    app.state.selected = new Set(); // 仅区域
    const cases = [
      { q: 'hd', b: true, c: true, want: ['区域1280×720', '高清', '范围边框：开', '光标：开'] },
      { q: 'standard', b: false, c: false, want: ['区域1280×720', '标准', '范围边框：关', '光标：关'] },
      { q: 'high', b: false, c: true, want: ['高质量', '范围边框：关'] },
    ];
    let ok = true; let want = '';
    for (const cs of cases) {
      app.state.cfg.regionQuality = cs.q;
      app.state.cfg.regionShowBorder = cs.b;
      app.state.cfg.cursor = cs.c;
      const summary = norm(app.buildStartPlan().summary);
      const miss = cs.want.filter((w) => !summary.includes(norm(w)));
      if (miss.length) { ok = false; want = `${cs.q}/${cs.b}/${cs.c} 缺 ${miss.join('|')} 实际=${summary}`; break; }
    }
    check('[B/REQ-9] 短摘要含区域尺寸/画质/边框/光标状态（hd·standard·high 文案）', ok, want);
  }

  // B6 混合目标作用域分离
  {
    const { app } = loadApp();
    primeScene(app, { withMonitor: true });
    app.state.cfg.regionQuality = 'hd';
    app.state.cfg.regionShowBorder = false;
    const summary = norm(app.buildStartPlan().summary);
    const t = ['原始尺寸', '区域1280×720', '高清'].every((w) => summary.includes(norm(w)));
    check('[B/REQ-9] 混合目标摘要按作用域分别描述（画布与区域画质不跨作用域）', t, summary);
  }

  // B7 详细摘要
  {
    const { app } = loadApp();
    primeScene(app, { withMonitor: true });
    const detail = norm(app.buildStartPlan().detail.join('·'));
    const t = ['区域1280×720', '高清', '画质只调整编码质量', '原始尺寸'].every((w) => detail.includes(norm(w)));
    check('[B/REQ-9] 详细摘要补充区域物理尺寸/画质只调编码/画布作用域', t, detail.slice(0, 160));
  }

  // B8 签名
  {
    const { app } = loadApp();
    primeScene(app);
    const sig = (q, b, c, f) => {
      app.state.cfg.regionQuality = q; app.state.cfg.regionShowBorder = b;
      app.state.cfg.cursor = c; app.state.cfg.fps = f;
      return app.buildStartPlan().signature;
    };
    const t1 = sig('standard', false, true, 30) !== sig('hd', false, true, 30) &&
      sig('hd', false, true, 30) !== sig('high', false, true, 30);
    const t2 = sig('hd', false, true, 30) !== sig('hd', true, true, 30);
    const t3 = sig('hd', false, true, 30) !== sig('hd', false, false, 30);
    const t4 = sig('hd', false, true, 30) !== sig('hd', false, true, 60);
    check('[B/REQ-2/9] 画质/边框/光标/fps 均进入启动签名', t1 && t2 && t3 && t4,
      `quality=${t1} border=${t2} cursor=${t3} fps=${t4}`);
  }

  // B9 配置变化使已展开确认复位
  {
    const { app } = loadApp();
    primeScene(app);
    app.state.cfg.regionQuality = 'hd';
    app.state.startConfirm = { phase: 'summary', signature: app.buildStartPlan().signature };
    app.state.cfg.regionQuality = 'standard';
    app.renderStartBar();
    check('[B/REQ-2/9] 画质变化使已展开的启动确认失效（startConfirm 复位 Idle）',
      app.state.startConfirm.phase === 'idle' && app.state.startConfirm.signature === null,
      JSON.stringify(app.state.startConfirm));
  }

  // B10 快照携带 revision/region_recording
  {
    const { app, dispatch } = loadApp();
    primeScene(app);
    app.state.routes.clear();
    dispatch({
      event: '_snapshot',
      snapshot: {
        routes: [{ id: 'r1', state: 'recording', revision: 1, region_recording: rr('shown') }],
        recovery: [],
      },
    });
    const r = app.state.routes.get('r1');
    const sizeBefore = app.state.routes.size;
    dispatch({
      event: '_snapshot',
      snapshot: {
        routes: [{ id: 'r1', state: 'recording', revision: 1, region_recording: rr('shown') }],
        recovery: [],
      },
    });
    check('[B/007§3.4] 快照携带 revision/region_recording → 落卡且重放不重复建卡',
      r?.state === 'recording' && r?.revision === 1 && r?.regionRecording?.border === 'shown' &&
      r?.regionRecording?.quality === 'hd' && app.state.routes.size === sizeBefore,
      `state=${r?.state} rev=${r?.revision} meta=${JSON.stringify(r?.regionRecording)}`);
  }

  // B11 route_state 事件元数据合并
  {
    const { app, dispatch } = loadApp();
    primeScene(app);
    app.state.routes.clear();
    dispatch({
      event: '_snapshot',
      snapshot: { routes: [{ id: 'r1', state: 'recording', revision: 1, region_recording: rr('shown') }], recovery: [] },
    });
    dispatch({
      event: 'route_state', id: 'r1', state: 'recording', revision: 2,
      region_recording: rr('closed', true),
    });
    const r = app.state.routes.get('r1');
    check('[B/007§3.4] route_state 事件元数据合并（shown→closed + 独立 border_error）',
      r?.revision === 2 && r?.regionRecording?.border === 'closed' &&
      r?.borderError?.code === 'E_REGION_BORDER_LOST' && r?.state === 'recording',
      `rev=${r?.revision} border=${r?.regionRecording?.border} err=${r?.borderError?.code}`);
  }

  // B12 capture_warning 事件（§3.4：新诊断事件必须携带 revision + 完整可展示元数据）
  {
    const { app, dispatch } = loadApp();
    primeScene(app);
    app.state.routes.clear();
    dispatch({
      event: '_snapshot',
      snapshot: { routes: [{ id: 'r1', state: 'recording', revision: 1, region_recording: rr('shown') }], recovery: [] },
    });
    dispatch({
      event: 'capture_warning', id: 'r1', state: 'recording', revision: 2,
      capture_warning: { code: 'E_REGION_BORDER_LOST', message: '范围边框异常，本次录制可能受影响，请检查成品。' },
      region_recording: rr('shown'),
    });
    const r = app.state.routes.get('r1');
    check('[B/007§3.4] capture_warning 事件（携带 revision/完整元数据）：非终态、不失败、落卡警告',
      r?.state === 'recording' && !r?.error && r?.captureWarning?.code === 'E_REGION_BORDER_LOST' &&
      r?.revision === 2 && r?.regionRecording?.border === 'shown',
      `state=${r?.state} error=${JSON.stringify(r?.error)} rev=${r?.revision} warn=${JSON.stringify(r?.captureWarning)} meta=${JSON.stringify(r?.regionRecording)}`);
  }

  // B13 未知路 pending 缓存 + 快照注册
  {
    const { app, dispatch } = loadApp();
    primeScene(app);
    app.state.routes.clear();
    dispatch({
      event: 'route_state', id: 'rx', state: 'recording', revision: 7,
      region_recording: rr('shown'),
      capture_warning: { code: 'E_REGION_BORDER_LOST', message: 'w' },
    });
    dispatch({
      event: '_snapshot',
      snapshot: { routes: [{ id: 'rx', state: 'recording' }], recovery: [] },
    });
    const r = app.state.routes.get('rx');
    check('[B/007§3.4] 未知路 pending 缓存 + 快照注册保留元数据（缺字段快照不清除）',
      r?.state === 'recording' && r?.revision === 7 && r?.regionRecording?.border === 'shown' &&
      r?.captureWarning?.code === 'E_REGION_BORDER_LOST',
      `state=${r?.state} rev=${r?.revision} meta=${JSON.stringify(r?.regionRecording)} warn=${JSON.stringify(r?.captureWarning)}`);
  }

  // B14 route_finalized 保留冻结配置；迟到 shown 不复活
  {
    const { app, dispatch } = loadApp();
    primeScene(app);
    app.state.routes.clear();
    dispatch({
      event: '_snapshot',
      snapshot: { routes: [{ id: 'r1', state: 'recording', revision: 2, region_recording: rr('shown') }], recovery: [] },
    });
    dispatch({
      event: 'route_finalized', id: 'r1', path: 'out/final.mkv', paths: ['out/final.mkv'],
      revision: 3, region_recording: rr('closed'),
    });
    const r1 = app.state.routes.get('r1');
    const t1 = r1?.state === 'done' && r1?.path === 'out/final.mkv' &&
      r1?.regionRecording?.border === 'closed' && r1?.regionRecording?.quality === 'hd';
    dispatch({
      event: 'route_state', id: 'r1', state: 'recording', revision: 2,
      region_recording: rr('shown'),
    });
    const r2 = app.state.routes.get('r1');
    check('[B/007§3.4] route_finalized 保留冻结配置；迟到较旧 shown 不复活',
      t1 && r2?.state === 'done' && r2?.regionRecording?.border === 'closed',
      `t1=${t1} state=${r2?.state} border=${r2?.regionRecording?.border}`);
  }

  // B15 启动回包重绑不重置（UI 重载护栏）
  {
    const { app, dispatch } = loadApp();
    primeScene(app);
    app.state.routes.clear();
    dispatch({
      event: '_snapshot',
      snapshot: { routes: [{ id: 'r1', state: 'recording', revision: 2, region_recording: rr('shown') }], recovery: [] },
    });
    const before = app.state.routes.get('r1');
    app.registerRoute('r1', { kind: 'video', label: '窗口 A', icon: 'i', trackLabels: [] });
    const after = app.state.routes.get('r1');
    check('[B/007§3.4] 启动回包重绑不重置状态/元数据、不重复建卡',
      after === before && after?.state === 'recording' && after?.regionRecording?.border === 'shown' &&
      app.state.routes.size === 1,
      `state=${after?.state} meta=${JSON.stringify(after?.regionRecording)} size=${app.state.routes.size}`);
  }

  // B16 route_error 终态路径同样走 revision（applyRouteError 可选 meta，保持 4 参兼容）
  {
    const { app, dispatch } = loadApp();
    primeScene(app);
    app.state.routes.clear();
    dispatch({
      event: '_snapshot',
      snapshot: {
        routes: [{
          id: 'r1', state: 'recording', revision: 2, region_recording: rr('shown'),
          capture_warning: { code: 'E_REGION_BORDER_LOST', message: 'w' },
        }],
        recovery: [],
      },
    });
    // 较旧 revision 的 route_error 整体拒绝：不得把已版本化卡片打成 failed
    dispatch({ event: 'route_error', id: 'r1', code: 'E_STALE', message: '迟到错误', revision: 1 });
    const r1 = app.state.routes.get('r1');
    check('[B/007§3.4] 较旧 revision 的 route_error 不使卡片失败（终态错误路径同样拒绝旧版本）',
      r1?.state === 'recording' && !r1?.error && r1?.revision === 2,
      `state=${r1?.state} error=${JSON.stringify(r1?.error)} rev=${r1?.revision}`);
    // 较新 route_error：终态 failed 生效，同时更新区域元数据并保留独立警告（缺 capture_warning 字段不清除）
    dispatch({
      event: 'route_error', id: 'r1', code: 'E_TARGET_LOST', message: '目标丢失', severity: 'error',
      revision: 4, region_recording: rr('unavailable', true),
    });
    const r2 = app.state.routes.get('r1');
    check('[B/007§3.4] 较新 route_error 终态生效且保留区域元数据/独立警告（缺字段不清除）',
      r2?.state === 'failed' && r2?.error?.code === 'E_TARGET_LOST' &&
      r2?.regionRecording?.border === 'unavailable' && r2?.borderError?.code === 'E_REGION_BORDER_LOST' &&
      r2?.captureWarning?.code === 'E_REGION_BORDER_LOST' && r2?.revision === 4,
      `state=${r2?.state} err=${r2?.error?.code} border=${r2?.regionRecording?.border} be=${r2?.borderError?.code} warn=${r2?.captureWarning?.code} rev=${r2?.revision}`);
  }

  // B17 未知路多条 pending 事件串行合并：缺字段不得清除已缓存的粘性诊断
  //（§3.4：pending 缓存同样遵守“缺字段不清除”——较新事件不带 border_error /
  //  capture_warning 时，rev 早期写入的独立诊断必须跨 pending 合并与注册保留）
  {
    const { app, dispatch } = loadApp();
    primeScene(app);
    app.state.routes.clear();
    // 未知路 rev2：unavailable + 独立 border_error + sticky capture_warning
    dispatch({
      event: 'route_state', id: 'ry', state: 'recording', revision: 2,
      region_recording: rr('unavailable', true),
      capture_warning: { code: 'E_REGION_BORDER_LOST', message: '范围边框异常，请检查成品' },
    });
    // 同一未知路 rev3：仅携带 region_recording（无 border_error / 无 capture_warning 字段）
    dispatch({
      event: 'route_state', id: 'ry', state: 'recording', revision: 3,
      region_recording: rr('unavailable'),
    });
    // 无版本快照注册：pending 缓存应用到卡片
    dispatch({
      event: '_snapshot',
      snapshot: { routes: [{ id: 'ry', state: 'recording' }], recovery: [] },
    });
    const r = app.state.routes.get('ry');
    check('[B/007§3.4] 未知路较新 pending 事件缺字段不清除 border_error/capture_warning（粘性诊断跨 pending 合并保留到注册）',
      r?.state === 'recording' && r?.revision === 3 &&
      r?.regionRecording?.border === 'unavailable' && r?.regionRecording?.quality === 'hd' &&
      r?.regionRecording?.fps === 30 && r?.regionRecording?.cursor === true &&
      r?.borderError?.code === 'E_REGION_BORDER_LOST' && r?.captureWarning?.code === 'E_REGION_BORDER_LOST',
      `state=${r?.state} rev=${r?.revision} border=${r?.regionRecording?.border} q=${r?.regionRecording?.quality} be=${r?.borderError?.code} warn=${r?.captureWarning?.code}`);
  }

  // B18 pending 缓存的 revision 侵蚀防护：无版本旧事件不得把已版本化缓存降级为无版本，
  // 从而放行较旧版本事件复活 shown（§3.4：旧无 revision 数据不能覆盖已版本化元数据；
  // 未知路 pending 与卡片同一合并规则）
  {
    const { app, dispatch } = loadApp();
    primeScene(app);
    app.state.routes.clear();
    // 未知路 rev3：unavailable + 独立 border_error + sticky capture_warning
    dispatch({
      event: 'route_state', id: 'rz', state: 'recording', revision: 3,
      region_recording: rr('unavailable', true),
      capture_warning: { code: 'E_REGION_BORDER_LOST', message: '范围边框异常，请检查成品' },
    });
    // 旧无 revision 事件（仅状态通道）：不得侵蚀已缓存 revision/元数据
    dispatch({ event: 'route_state', id: 'rz', state: 'recording' });
    // 较旧版本事件（rev2 < 已缓存 rev3）：必须被单调 revision 拒绝，shown 不得复活
    dispatch({
      event: 'route_state', id: 'rz', state: 'recording', revision: 2,
      region_recording: rr('shown'),
    });
    // 无版本快照注册：pending 缓存应用到卡片
    dispatch({
      event: '_snapshot',
      snapshot: { routes: [{ id: 'rz', state: 'recording' }], recovery: [] },
    });
    const r = app.state.routes.get('rz');
    check('[B/007§3.4] 旧无 revision pending 事件不降级缓存 revision，较旧版本事件不得复活 shown（粘性诊断保留）',
      r?.state === 'recording' && r?.revision === 3 &&
      r?.regionRecording?.border === 'unavailable' &&
      r?.borderError?.code === 'E_REGION_BORDER_LOST' && r?.captureWarning?.code === 'E_REGION_BORDER_LOST',
      `state=${r?.state} rev=${r?.revision} border=${r?.regionRecording?.border} be=${r?.borderError?.code} warn=${r?.captureWarning?.code}`);
  }

  // B19 诊断文案视觉去重（REQ-9 / designer ui-spec §3.5）：error 与 borderError 同 code/message
  // 时卡片只呈现一个同码错误块；文案已含“请检查成品”不得再以盲尾缀重复；冻结元数据仍显示
  // 范围边框：不可用；渲染不得改动卡片数据（error/borderError/stopNotice 原样保留）。
  {
    const { app } = loadApp();
    primeScene(app);
    const DIAG = { code: 'E_REGION_BORDER_LOST', message: '范围边框异常，本次录制可能受影响，请检查成品。' };
    const r = {
      ...newCard('failed'),
      error: { ...DIAG },
      borderError: { ...DIAG },
      stopNotice: { code: 'E_USER_STOP', detail: '用户停止' },
      regionRecording: rr('unavailable'),
    };
    const before = JSON.stringify({ error: r.error, borderError: r.borderError, stopNotice: r.stopNotice });
    const html = app.routeCard(r);
    const blocks = html.split('<div class="route-err">').slice(1);
    const lostBlocks = blocks.filter((b) => b.includes('E_REGION_BORDER_LOST')).length;
    const checkCopies = html.split('请检查成品').length - 1;
    const unchanged = JSON.stringify({ error: r.error, borderError: r.borderError, stopNotice: r.stopNotice }) === before;
    check('[B/REQ-9/§3.5] 相同 error/borderError 视觉去重：仅 1 个同码错误块、请检查成品不重复、元数据仍示不可用且不改动卡片数据',
      lostBlocks === 1 && checkCopies === 1 && unchanged &&
        html.includes('范围边框：不可用') && html.includes('E_USER_STOP'),
      `lostBlocks=${lostBlocks} checkCopies=${checkCopies} unchanged=${unchanged} meta=${html.includes('范围边框：不可用')}`);
  }

  // B19-guard：error 与 borderError 为不同 code/message 时两块诊断都必须渲染且数据不被改动
  {
    const { app } = loadApp();
    primeScene(app);
    const r = {
      ...newCard('failed'),
      error: { code: 'E_TARGET_LOST', message: '目标丢失，录制已停止' },
      borderError: { code: 'E_REGION_BORDER_LOST', message: '范围边框异常关闭' },
      regionRecording: rr('unavailable'),
    };
    const before = JSON.stringify({ error: r.error, borderError: r.borderError });
    const html = app.routeCard(r);
    const blocks = html.split('<div class="route-err">').slice(1);
    const hasLost = blocks.some((b) => b.includes('E_TARGET_LOST'));
    const hasBorder = blocks.some((b) => b.includes('E_REGION_BORDER_LOST'));
    const unchanged = JSON.stringify({ error: r.error, borderError: r.borderError }) === before;
    check('[B/REQ-9/§3.5] guard：error 与 borderError 不同 code/message 时两块诊断均渲染且数据不被改动',
      hasLost && hasBorder && unchanged,
      `hasLost=${hasLost} hasBorder=${hasBorder} unchanged=${unchanged}`);
  }

  // B20_unavailable_does_not_claim_destroyed（B3-AC13 / REQ-7/9）：
  // cleanup 未确认时，活动与终态卡片均只把权威 border=unavailable 显示为“不可用”；
  // 状态标签不得假称异常关闭/已关闭/Destroyed，原始独立诊断中的合法“异常关闭”文本保留。
  {
    const { app } = loadApp();
    primeScene(app);
    const metadataOf = (html) =>
      html.match(/<div class="muted" style="font-size:12px;margin:5px 0;">([\s\S]*?)<\/div>/)?.[1] || '';
    const failures = [];
    for (const [routeState, stateBadge] of [['recording', '录制中'], ['done', '已完成']]) {
      const r = {
        ...newCard(routeState),
        path: routeState === 'done' ? 'out/final.mkv' : null,
        paths: routeState === 'done' ? ['out/final.mkv'] : null,
        finishedAt: routeState === 'done' ? 31_000 : undefined,
        regionRecording: rr('unavailable'),
        borderError: {
          code: 'E_REGION_BORDER_LOST',
          message: '范围边框异常关闭；撤下未确认，清理结果未知，请检查成品。',
        },
        captureWarning: {
          code: 'E_REGION_BORDER_LOST',
          message: '范围边框异常，本次录制可能受影响，请检查成品。',
        },
        stopNotice: { code: 'E_USER_STOP', detail: '用户停止（首因保留）' },
      };
      const before = JSON.stringify({
        state: r.state, regionRecording: r.regionRecording, borderError: r.borderError,
        captureWarning: r.captureWarning, stopNotice: r.stopNotice, error: r.error,
      });
      const html = app.routeCard(r);
      const meta = metadataOf(html);
      const statusOk = meta.includes('范围边框：不可用') &&
        !meta.includes('范围边框：异常关闭') && !meta.includes('范围边框：已关闭');
      const noDestroyedClaim = ['Destroyed', '已销毁', '已撤框', '已撤下', '清理完成']
        .every((text) => !meta.includes(text));
      const frozen = ['区域 1280×720', '高清', '30 fps', '光标：开']
        .every((text) => meta.includes(text));
      const diagnostics = html.split('E_REGION_BORDER_LOST').length - 1 === 2 &&
        html.includes('撤下未确认，清理结果未知') &&
        html.includes('本次录制可能受影响') && html.includes('E_USER_STOP');
      const after = JSON.stringify({
        state: r.state, regionRecording: r.regionRecording, borderError: r.borderError,
        captureWarning: r.captureWarning, stopNotice: r.stopNotice, error: r.error,
      });
      const unchanged = after === before && r.state === routeState;
      if (!(statusOk && noDestroyedClaim && frozen && diagnostics && unchanged && html.includes(stateBadge))) {
        failures.push(`${routeState}: meta=${meta} status=${statusOk} destroyed=${noDestroyedClaim} frozen=${frozen} diagnostics=${diagnostics} unchanged=${unchanged}`);
      }
    }
    // 正常 off/closed 标签保持原义，不因 unavailable 的清理未知文案而改动。
    const offMeta = metadataOf(app.routeCard({ ...newCard('recording'), regionRecording: rr('off') }));
    const closedMeta = metadataOf(app.routeCard({ ...newCard('done'), regionRecording: rr('closed') }));
    const normalLabelsUnchanged = offMeta.includes('范围边框：关闭') &&
      closedMeta.includes('范围边框：已关闭') &&
      !offMeta.includes('范围边框：不可用') && !closedMeta.includes('范围边框：不可用');
    check('B20_unavailable_does_not_claim_destroyed [B3-AC13/REQ-7/9] 活动/终态 cleanup-unknown 仅示不可用，冻结配置/独立诊断/警告/状态保留且正常 off/closed 不变',
      failures.length === 0 && normalLabelsUnchanged,
      `${failures.join(' | ')} normalLabelsUnchanged=${normalLabelsUnchanged}`);
  }
}

// ============================================================================
// C) 真实 ui/index.html（mock 模式）headless Chrome — 控件可见性/默认值/端到端 DTO
// ============================================================================
function startStaticServer() {
  const server = createServer(async (req, res) => {
    try {
      const url = new URL(req.url, 'http://127.0.0.1');
      let rel = decodeURIComponent(url.pathname);
      if (rel === '/') rel = '/ui/index.html';
      const file = path.resolve(ROOT, rel.replace(/^\/+/, ''));
      if (!file.startsWith(ROOT + path.sep)) {
        res.writeHead(403).end('forbidden');
        return;
      }
      const info = await stat(file);
      if (!info.isFile()) {
        res.writeHead(404).end('not found');
        return;
      }
      res.writeHead(200, { 'content-type': MIME[path.extname(file)] || 'application/octet-stream' });
      res.end(await readFile(file));
    } catch {
      res.writeHead(404).end('not found');
    }
  });
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => resolve({ server, port: server.address().port }));
  });
}

function findChrome() {
  const candidates = [
    process.env.CHROME_PATH,
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
  ].filter(Boolean);
  return candidates.find((p) => existsSync(p));
}

async function waitForDebugPort(port, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json/version`);
      if (res.ok) return await res.json();
    } catch { /* not ready */ }
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`Chrome 调试端口 ${port} 未就绪`);
}

class Cdp {
  constructor(wsUrl) {
    this.nextId = 1;
    this.pending = new Map();
    this.events = new Map();
    this.ws = new WebSocket(wsUrl);
    this.ready = new Promise((resolve, reject) => {
      this.ws.addEventListener('open', () => resolve());
      this.ws.addEventListener('error', (e) => reject(new Error(`CDP WebSocket 错误: ${e.message || e}`)));
    });
    this.ws.addEventListener('message', (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.id) {
        const p = this.pending.get(msg.id);
        if (!p) return;
        this.pending.delete(msg.id);
        if (msg.error) p.reject(new Error(`${msg.error.message} (${msg.error.code})`));
        else p.resolve(msg.result);
      } else if (msg.method) {
        for (const fn of this.events.get(msg.method) || []) fn(msg.params);
      }
    });
  }
  async send(method, params = {}) {
    await this.ready;
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  on(method, fn) {
    const arr = this.events.get(method) || [];
    arr.push(fn);
    this.events.set(method, arr);
  }
  async evaluate(expression) {
    const res = await this.send('Runtime.evaluate', {
      expression, awaitPromise: true, returnByValue: true,
    });
    if (res.exceptionDetails) {
      throw new Error(`页面 JS 异常: ${res.exceptionDetails.text || res.exceptionDetails.exception?.description}`);
    }
    return res.result?.value;
  }
  async navigate(url) {
    const loaded = new Promise((resolve) => {
      const fn = () => resolve();
      this.on('Page.loadEventFired', fn);
    });
    await this.send('Page.navigate', { url });
    await Promise.race([loaded, new Promise((r) => setTimeout(r, 5000))]);
    const deadline = Date.now() + 10000;
    while (Date.now() < deadline) {
      if (await this.evaluate("document.readyState === 'complete'")) break;
      await new Promise((r) => setTimeout(r, 100));
    }
  }
  close() {
    try { this.ws.close(); } catch { /* ignore */ }
  }
}

async function softWait(cdp, expression, timeoutMs = 8000, intervalMs = 100) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const v = await cdp.evaluate(expression);
    if (v) return v;
    await new Promise((r) => setTimeout(r, intervalMs));
  }
  return null;
}

async function runBrowserPart() {
  const chrome = findChrome();
  if (!chrome) {
    check('[C/环境] 找到 Chrome/Edge（可用 CHROME_PATH 指定）', false, 'headless 浏览器场景无法执行');
    return;
  }

  const { server, port: httpPort } = await startStaticServer();
  const base = `http://127.0.0.1:${httpPort}/ui/index.html`;
  const profile = await mkdtemp(path.join(tmpdir(), 'sr-007-ui-'));
  const debugPort = 9850 + Math.floor(Math.random() * 140);
  const child = spawn(chrome, [
    '--headless=new',
    `--remote-debugging-port=${debugPort}`,
    `--user-data-dir=${profile}`,
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-gpu',
    '--hide-scrollbars',
    '--window-size=1280,900',
    'about:blank',
  ], { stdio: 'ignore' });

  let cdp;
  try {
    await waitForDebugPort(debugPort);
    const tabRes = await fetch(`http://127.0.0.1:${debugPort}/json/new?${encodeURIComponent('about:blank')}`, { method: 'PUT' });
    const tab = await tabRes.json();
    cdp = new Cdp(tab.webSocketDebuggerUrl);
    await cdp.send('Runtime.enable');
    await cdp.send('Page.enable');
    await cdp.navigate(base);
    await softWait(cdp, "!!window.SR && !!(document.querySelector('#env-badge')||{}).textContent", 10000);
    await softWait(cdp, "(() => { const b = document.querySelector('#left-panel-body'); return !!b && !!b.querySelector('.tgt-row') && !b.querySelector('.skel'); })()", 15000);
    await new Promise((r) => setTimeout(r, 300));

    // C1/C2 无区域目标：控件不出现 + 唯一 cfg-cursor（guard）
    const noRegion = await cdp.evaluate(`(() => ({
      q: document.querySelectorAll('#cfg-region-quality').length,
      b: document.querySelectorAll('#cfg-region-border').length,
      cur: document.querySelectorAll('#cfg-cursor').length,
    }))()`);
    check('[C/REQ-9] 无区域目标：区域画质/范围边框控件不出现', noRegion.q === 0 && noRegion.b === 0,
      JSON.stringify(noRegion));
    check('[C/REQ-3] 无区域目标：唯一 cfg-cursor 开关', noRegion.cur === 1, JSON.stringify(noRegion));

    // 注入区域目标：点「框选区域录制」→ 捕获 requestId → mock confirm（不发真实窗口）
    await cdp.evaluate(`(() => {
      window.__regionOpen = [];
      window.SR.api.openRegionOverlay = async (mode, requestId) => { window.__regionOpen.push({ mode, requestId }); return null; };
      document.querySelector('#btn-region-record').click();
    })()`);
    const opened = await softWait(cdp, 'window.__regionOpen.length > 0 ? window.__regionOpen[0] : null', 5000);
    let regionReady = false;
    if (opened && opened.mode === 'record' && opened.requestId) {
      await cdp.evaluate(`window.SR.api.confirmRegionRecord(${JSON.stringify(opened.requestId)}, { x: 10, y: 20, w: 1280, h: 720 })`);
      regionReady = !!(await softWait(cdp,
        `(() => { return [...document.querySelectorAll('.toast')].some(t => t.textContent.includes('区域已就绪')) || !!document.querySelector('#cfg-region-quality'); })()`,
        5000));
    }

    // C3 控件出现 + 默认值
    const ctl = regionReady
      ? await cdp.evaluate(`(() => {
          const q = document.querySelector('#cfg-region-quality');
          const b = document.querySelector('#cfg-region-border');
          return { hasQ: !!q, qVal: q ? q.value : null, hasB: !!b, bChecked: b ? b.checked : null };
        })()`)
      : null;
    check('[C/REQ-9] 框选确认后出现区域画质下拉（默认 hd）与范围边框复选框（默认关）',
      !!ctl && ctl.hasQ && ctl.qVal === 'hd' && ctl.hasB && ctl.bChecked === false,
      regionReady ? JSON.stringify(ctl) : '区域目标注入失败（record overlay 请求未见/未确认）');

    if (ctl && ctl.hasQ && ctl.hasB) {
      // C4 画质下拉选项
      const opts = await cdp.evaluate(`[...document.querySelectorAll('#cfg-region-quality option')].map(o => ({ value: o.value, text: o.textContent.replace(/\\s+/g, '') }))`);
      const want = [
        { value: 'standard', text: '标准（6Mbps）' },
        { value: 'hd', text: '高清（12Mbps）' },
        { value: 'high', text: '高质量（20Mbps）' },
        { value: 'ultra', text: '超高（35Mbps）' },
        { value: 'extreme', text: '极致（50Mbps）' },
        { value: 'max', text: '旗舰（80Mbps）' },
      ];
      const same = opts.length === 6 && want.every((w, i) => opts[i].value === w.value && opts[i].text === w.text);
      check('[C/REQ-1] 画质下拉选项=standard/hd/high/ultra/extreme/max（6/12/20/35/50/80 Mbps）',
        same, JSON.stringify(opts));

      // C5 设计文案（designer §3.5）
      const panelTxt = norm(await cdp.evaluate(`document.querySelector('#config-panel').textContent`));
      check('[C/REQ-1/4/3] 设计文案：画质/边框/光标提示（帧率单独设置/不拦截鼠标/不影响桌面鼠标）',
        panelTxt.includes(norm('帧率单独设置')) && panelTxt.includes(norm('不拦截鼠标')) &&
        panelTxt.includes(norm('不影响桌面鼠标')) &&
        panelTxt.includes(norm('沿实际选区显示')),
        panelTxt.slice(0, 200));

      // C6 区域在场仍唯一光标开关（含标签文本扫描，不出现第二个区域光标开关）
      const cursorCount = await cdp.evaluate(`(() => {
        const ids = document.querySelectorAll('input#cfg-cursor').length;
        const labelScan = [...document.querySelectorAll('#config-panel input[type="checkbox"]')]
          .filter(i => (i.closest('label') || {}).textContent && i.closest('label').textContent.includes('光标')).length;
        return { ids, labelScan };
      })()`);
      check('[C/REQ-3] 区域在场仍唯一光标开关（不添加区域专用 cursor 复选框）',
        cursorCount.ids === 1 && cursorCount.labelScan === 1, JSON.stringify(cursorCount));

      // C7 开始摘要
      const summary = norm(await cdp.evaluate(`(document.querySelector('#start-bar .summary')||{}).textContent || ''`));
      check('[C/REQ-9] 开始摘要含区域尺寸/高清/范围边框：关/光标：开',
        ['区域1280×720', '高清', '范围边框：关', '光标：开'].every((w) => summary.includes(norm(w))),
        summary);

      // C8 修改画质 → 已展开确认复位 + 摘要更新
      await cdp.evaluate(`document.querySelector('#btn-start-detail').click()`);
      const planOpen = !!(await cdp.evaluate(`document.querySelector('#start-plan')`));
      await cdp.evaluate(`(() => {
        const sel = document.querySelector('#cfg-region-quality');
        sel.value = 'high';
        sel.dispatchEvent(new Event('change', { bubbles: true }));
      })()`);
      await new Promise((r) => setTimeout(r, 250));
      const after = await cdp.evaluate(`(() => ({
        plan: !!document.querySelector('#start-plan'),
        summary: (document.querySelector('#start-bar .summary')||{}).textContent || '',
      }))()`);
      check('[C/REQ-2/9] 修改画质使已展开摘要确认复位并更新摘要为高质量',
        planOpen && !after.plan && norm(after.summary).includes(norm('高质量')),
        `planOpen=${planOpen} after=${JSON.stringify(after)}`);

      // C9 端到端 DTO：切全音轨（区域默认系统音源）→ high/边框开/光标关 → 启动捕获
      await cdp.evaluate(`(() => {
        window.__starts = [];
        window.SR.api.startRoutes = async (routes) => {
          window.__starts.push(routes);
          return { route_ids: routes.map((_, i) => 'c9-' + i) };
        };
        const radio = document.querySelector('input[name="audio-mode"][value="all_tracks"]');
        if (radio) radio.click();
      })()`);
      await new Promise((r) => setTimeout(r, 300));
      await cdp.evaluate(`(() => {
        const sel = document.querySelector('#cfg-region-quality');
        sel.value = 'high';
        sel.dispatchEvent(new Event('change', { bubbles: true }));
        const border = document.querySelector('#cfg-region-border');
        if (border && !border.checked) border.click();
        const cursor = document.querySelector('#cfg-cursor');
        if (cursor && cursor.checked) cursor.click();
      })()`);
      await new Promise((r) => setTimeout(r, 250));
      await cdp.evaluate(`document.querySelector('#btn-start').click()`);
      await new Promise((r) => setTimeout(r, 300));
      await cdp.evaluate(`document.querySelector('#btn-start').click()`);
      const started = await softWait(cdp, 'window.__starts.length > 0 ? window.__starts[0] : null', 5000);
      if (started) {
        const region = started.find((c) => c.target && c.target.kind === 'region');
        check('[C/REQ-1/4/3/9] 端到端 DTO：high/边框开 → region_options；光标关 → video.cursor=false（仅 1 路）',
          started.length === 1 && !!region && okOpts(region.region_options, 'high', true) &&
          region.video.cursor === false && region.video.fps === 30,
          JSON.stringify(started.map((c) => ({ kind: c.target?.kind, ro: c.region_options, cur: c.video?.cursor }))));
      } else {
        check('[C/REQ-1/4/3/9] 端到端 DTO：high/边框开 → region_options；光标关 → video.cursor=false（仅 1 路）',
          false, '未捕获 start_routes 载荷（启动被前置门禁拦截或按钮禁用）');
      }
    } else {
      const why = regionReady ? '区域控件未渲染' : '区域目标注入失败';
      for (const name of [
        '[C/REQ-1] 画质下拉选项=standard/hd/high/ultra/extreme/max（6/12/20/35/50/80 Mbps）',
        '[C/REQ-1/4/3] 设计文案：画质/边框/光标提示（帧率单独设置/不拦截鼠标/不影响桌面鼠标）',
        '[C/REQ-3] 区域在场仍唯一光标开关（不添加区域专用 cursor 复选框）',
        '[C/REQ-9] 开始摘要含区域尺寸/高清/范围边框：关/光标：开',
        '[C/REQ-2/9] 修改画质使已展开摘要确认复位并更新摘要为高质量',
        '[C/REQ-1/4/3/9] 端到端 DTO：high/边框开 → region_options；光标关 → video.cursor=false（仅 1 路）',
      ]) check(name, false, `前置失败：${why}`);
    }
  } finally {
    if (cdp) cdp.close();
    try { child.kill(); } catch { /* ignore */ }
    server.close();
    await rm(profile, { recursive: true, force: true }).catch(() => {});
  }
}

console.log('── C. 真实 index.html（mock）headless Chrome ──');
try {
  await runBrowserPart();
} catch (e) {
  check('[C/环境] 浏览器场景执行完成（无基础设施异常）', false, String((e && e.stack) || e));
}

// 静态 guard：stripUiMeta 只剥离 _ui_* 前缀（正式字段 region_options 等保留）
check('[C/REQ-9] api.js stripUiMeta 只剥离 _ui_* 前缀（正式字段保留，静态 guard）',
  /function stripUiMeta[\s\S]{0,400}startsWith\('_ui_'\)/.test(apiSrc),
  'stripUiMeta 实现需仅按 _ui_ 前缀剥离');

// ── D. 009B AC-7 / AC-8 / AC-9 回归断言 ──
console.log('── D. 009B AC-7/8/9 选区取消/清除/重选保留 ──');
{
  const nodeFs = require('node:fs');
  const nodePath = require('node:path');
  const regionHtml = nodeFs.readFileSync(nodePath.join(__dirname, '..', '..', 'ui', 'region.html'), 'utf8');
  const regionJs = nodeFs.readFileSync(nodePath.join(__dirname, '..', '..', 'ui', 'region.js'), 'utf8');
  check('[D/009B AC-7] region.html 含可点击取消按钮 #btn-cancel',
    /id="btn-cancel"/.test(regionHtml) && /id="hint-text"/.test(regionHtml));
  check('[D/009B AC-7] region.js 取消按钮阻断拖拽冒泡且取消失败显式可见',
    /cancelBtn\.addEventListener\(ev,\s*\(e\)\s*=>\s*e\.stopPropagation\(\)\)/.test(regionJs)
    && /showError\(`取消失败：/.test(regionJs));
  check('[D/009B AC-8] app.js 含清除选区按钮与 clearRegionSelection（不清空 state.selected）',
    /id="btn-clear-region"/.test(appSrc)
    && /function clearRegionSelection\(\)[\s\S]{0,260}state\.regionTarget = null;[\s\S]{0,100}state\.regionRequestId = null;/.test(appSrc)
    && !/function clearRegionSelection\(\)[\s\S]{0,260}state\.selected\.clear/.test(appSrc));
  check('[D/009B AC-8/9] 重选取消保留旧 regionTarget 且不提前清空',
    !/#btn-region-record[\s\S]{0,300}state\.regionTarget = null/.test(appSrc)
    && !/listenRegionRecordCancelled[\s\S]{0,260}state\.regionTarget = null/.test(appSrc));
}

// ── E. 008-B 网页内容区显式切换与 DTO 断言 ──
console.log('── E. 008-B 网页内容区（viewport）切换与 DTO ──');
{
  check('[E/008B AC-7] app.js 含显式 整窗 / 网页内容区 切换按钮且默认 window',
    /data-win-mode="window">整窗</.test(appSrc)
    && /data-win-mode="viewport">网页内容区</.test(appSrc)
    && /windowModeOf\(hwnd\)[\s\S]{0,120}\? 'viewport' : 'window'/.test(appSrc));
  const { app } = loadApp();
  primeScene(app, { withRegion: false });
  app.state.windows = [{ hwnd: 77001, title: 'Chrome Demo', app_name: 'Chrome', process_name: 'chrome.exe', pid: 4321, created_at_unix_ms: 100 }];
  app.state.selected = new Set(['window:77001']);
  const planWin = app.buildStartPlan();
  check('[E/008B AC-7/8] 默认窗口目标 DTO 为 kind=window 且不携带 region_options',
    planWin.dto.length === 1
    && planWin.dto[0].target.kind === 'window'
    && planWin.dto[0].region_options === undefined);
  app.state.windowModes.set(77001, 'viewport');
  app.state.cfg.videoQuality = 'max';
  const planVp = app.buildStartPlan();
  check('[E/008B AC-7/8] 切换网页内容区后 DTO 为 kind=viewport 且透传 video.quality（不携带 region_options）',
    planVp.dto.length === 1
    && planVp.dto[0].target.kind === 'viewport'
    && planVp.dto[0].target.hwnd === 77001
    && planVp.dto[0].video.quality === 'max'
    && planVp.dto[0].region_options === undefined
    && /网页内容区/.test(planVp.dto[0]._ui_label));
  check('[E/008B UI] 窗口列表标注 Chrome/Edge 支持网页内容区且含共享视频画质下拉 #cfg-video-quality',
    /isViewportBrowser\(w\)[\s\S]{0,120}支持网页内容区/.test(appSrc)
    && /id="cfg-video-quality"/.test(appSrc));
}
}

main().then(() => {
  console.log(failed === 0 ? '\n全部通过' : `\n失败 ${failed} 项`);
  process.exit(failed === 0 ? 0 : 1);
}, (e) => {
  console.error(`RUNNER_ERROR  ${e && e.stack || e}`);
  process.exit(1);
});
