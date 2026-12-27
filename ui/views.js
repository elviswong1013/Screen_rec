// ============================================================================
// ui/views.js — 独立副视图（截图 / 合并 / 设置 / 关于）
// 零构建依赖；由 ui/app.js 通过 SRViews.create(ctx) 注入共享上下文。
// ============================================================================
'use strict';

window.SRViews = (() => {
  function create(ctx) {
    const {
      state, api, $, $$, esc, fmtWhen, fileStamp, ICONS,
      toast, refreshTargets, enqueueSettingsWrite, applySettingsDefaults,
    } = ctx;

    // -------------------------------------------------------------------------
    // 截图视图
    // -------------------------------------------------------------------------
    function renderScreenshotView() {
      renderShotLists();
      renderShotHistory();
    }

    function renderShotLists() {
      const mon = $('#shot-monitors');
      const win = $('#shot-windows');
      if (!mon || !win) return;
      mon.innerHTML = state.monitors.length
        ? state.monitors.map((m) => `
          <div class="shot-row">
            <span class="main"><span class="name">${esc(m.name)}${m.primary ? '（主）' : ''}</span>
            <span class="meta" style="display:block;">${m.width}×${m.height}</span></span>
            <button class="btn-sm" data-shot-monitor="${m.index}">截图</button>
          </div>`).join('')
        : `<div class="empty">${ICONS.inbox}<br>${state.targetsLoading ? '加载中…' : '未发现显示器'}</div>`;
      win.innerHTML = state.windows.length
        ? state.windows.map((w) => `
          <div class="shot-row">
            <span class="main"><span class="name">${esc(w.title)}</span>
            <span class="meta" style="display:block;">${esc(w.app_name)} · ${esc(w.process_name)}</span></span>
            <button class="btn-sm" data-shot-window="${w.hwnd}">截图</button>
          </div>`).join('')
        : `<div class="empty">${ICONS.inbox}<br>${state.targetsLoading ? '加载中…' : '未发现窗口'}</div>`;

      $$('[data-shot-monitor]', mon).forEach((b) => b.addEventListener('click', () => doScreenshot({ kind: 'monitor', index: Number(b.dataset.shotMonitor) }, b)));
      $$('[data-shot-window]', win).forEach((b) => b.addEventListener('click', () => doScreenshot({ kind: 'window', hwnd: Number(b.dataset.shotWindow) }, b)));
    }

    async function doScreenshot(req, btn) {
      if (btn) { btn.disabled = true; btn.innerHTML = '<span class="spin"></span>'; }
      try {
        const { path } = await api.takeScreenshot(req);
        state.shotHistory.unshift({ path, when: Date.now(), kind: req.kind });
        toast('ok', '截图已保存', path);
        renderShotHistory();
      } catch (e) {
        toast('err', `截图失败：${e}`);
      }
      if (btn) { btn.disabled = false; btn.textContent = '截图'; }
    }

    function renderShotHistory() {
      const el = $('#shot-history');
      if (!el) return;
      el.innerHTML = state.shotHistory.length
        ? state.shotHistory.map((h) => `
          <div class="history-item">
            <span class="when">${fmtWhen(h.when)}</span>
            <span class="path" title="${esc(h.path)}">${esc(h.path)}</span>
            <button type="button" class="btn-sm btn-ghost" data-reveal="${esc(h.path)}">打开位置</button>
          </div>`).join('')
        : `<div class="empty">${ICONS.inbox}<br>本次会话还没有截图</div>`;
      $$('[data-reveal]', el).forEach((b) => b.addEventListener('click', () => {
        api.revealFile(b.dataset.reveal).catch((e) => toast('err', `打开位置失败：${e}`));
      }));
    }

    // -------------------------------------------------------------------------
    // 合并视图
    // -------------------------------------------------------------------------
    async function renderMerge() {
      const list = $('#merge-list');
      list.innerHTML = '<div class="skel"></div>'.repeat(3);
      try { state.recentFiles = await api.recentRecordings(); } catch { state.recentFiles = []; }
      if (!$('#merge-out').value && state.settings) {
        $('#merge-out').value = `${state.settings.output_dir}\\merged_${fileStamp()}.mkv`;
      }
      renderMergeList();
    }

    function renderMergeList() {
      const list = $('#merge-list');
      const items = [
        ...state.recentFiles.filter((f) => f.kind !== 'shot').map((f) => ({ path: f.path, meta: `${f.kind === 'audio' ? '音频' : '视频'} · ${fmtWhen(f.when)}` })),
        ...state.merge.extra.map((p) => ({ path: p, meta: '手动添加' })),
      ];
      list.innerHTML = items.length
        ? items.map((f) => {
          const order = [...state.merge.picked].indexOf(f.path);
          return `
            <div class="history-item">
              <input type="checkbox" data-merge-pick="${esc(f.path)}" ${state.merge.picked.has(f.path) ? 'checked' : ''} />
              ${order >= 0 ? `<span class="merge-order">${order + 1}</span>` : ''}
              <span class="path" title="${esc(f.path)}">${esc(f.path)}</span>
              <span class="when">${f.meta}</span>
            </div>`;
        }).join('')
        : `<div class="empty">${ICONS.inbox}<br>暂无可合并的录制文件；可在上方手动添加或拖入文件</div>`;

      $$('[data-merge-pick]', list).forEach((cb) => cb.addEventListener('change', () => {
        cb.checked ? state.merge.picked.add(cb.dataset.mergePick) : state.merge.picked.delete(cb.dataset.mergePick);
        renderMergeList();
      }));
      $('#btn-merge').disabled = state.merge.picked.size < 2 || state.merge.running;
    }

    // -------------------------------------------------------------------------
    // 设置视图
    // -------------------------------------------------------------------------
    function renderSampleRateNote() {
      const note = $('#set-sample-rate-note');
      if (!note) return;
      const selected = Number($('#set-sr')?.value || state.settings?.audio_sample_rate || 48000);
      const info = state.endpointRates;
      const describe = (label, status, value, error) => {
        if (status === 'loading') return `${label}：查询中…`;
        if (status === 'error') return `${label}：未知（查询失败${error ? `：${error}` : ''}）`;
        if (status === 'ok' && value) return `${label}：${value.rate} Hz（${value.device_name}）`;
        if (status === 'unknown') return `${label}：未知`;
        return `${label}：未查询`;
      };
      const parts = [];
      parts.push(describe('渲染端点原生混音率', info.renderStatus, info.render, info.renderError));
      const micDevice = $('#set-mic')?.value || null;
      if (!micDevice) parts.push('麦克风采集：未启用');
      else parts.push(describe('麦克风原生混音率', info.micStatus, info.mic, info.micError));
      parts.push('进程环回：跟随引擎混音率（通常 48k）');

      const known = [];
      if (info.renderStatus === 'ok' && info.render) known.push({ label: '渲染端点', rate: info.render.rate });
      if (micDevice && info.micStatus === 'ok' && info.mic) known.push({ label: '麦克风', rate: info.mic.rate });
      const exceeded = known.filter((k) => selected > k.rate);
      if (exceeded.length) {
        parts.push(`升采样（不提升真实音质）：所选 ${selected} Hz 高于${exceeded.map((k) => `${k.label}原生 ${k.rate} Hz`).join('、')}。`);
      }
      note.textContent = parts.join(' ｜ ');
    }

    async function refreshSampleRates() {
      const note = $('#set-sample-rate-note');
      if (!note) return;
      const micDevice = $('#set-mic')?.value || null;
      const seq = ++state.endpointRates.seq;
      state.endpointRates.micDevice = micDevice;
      state.endpointRates.renderStatus = 'loading';
      state.endpointRates.micStatus = micDevice ? 'loading' : 'idle';
      state.endpointRates.renderError = null;
      state.endpointRates.micError = null;
      renderSampleRateNote();

      const probe = async (deviceId) => {
        try {
          const value = await api.getEndpointMixRate(deviceId);
          return value ? { status: 'ok', value } : { status: 'unknown', value: null };
        } catch (e) {
          return { status: 'error', value: null, error: String(e) };
        }
      };
      const [render, mic] = await Promise.all([
        probe(null),
        micDevice ? probe(micDevice) : Promise.resolve({ status: 'idle', value: null }),
      ]);
      if (seq !== state.endpointRates.seq) return;
      state.endpointRates.render = render.value;
      state.endpointRates.renderStatus = render.status;
      state.endpointRates.renderError = render.error || null;
      state.endpointRates.mic = mic.value;
      state.endpointRates.micStatus = mic.status;
      state.endpointRates.micError = mic.error || null;
      renderSampleRateNote();
    }

    function renderSettings() {
      const s = state.settings;
      const panel = $('#settings-panel');
      if (!s) { panel.innerHTML = '<div class="skel"></div>'.repeat(4); return; }
      const encs = state.caps?.encoders || [];
      panel.innerHTML = `
        <div class="field">
          <label>输出目录</label>
          <div class="input-action-row">
            <input type="text" id="set-outdir" value="${esc(s.output_dir)}" />
            <button type="button" class="btn-sm btn-ghost" id="btn-browse-set-outdir">浏览…</button>
          </div>
          <div class="hint">分段临时目录位于同卷 &lt;输出目录&gt;\\.screenrec_tmp，保证收尾原子提交。</div>
        </div>
        <div class="field-row">
          <div class="field"><label>默认帧率</label>
            <select id="set-fps">
              <option value="30" ${s.fps === 30 ? 'selected' : ''}>30 fps</option>
              <option value="60" ${s.fps === 60 ? 'selected' : ''}>60 fps</option>
            </select>
          </div>
          <div class="field"><label>成品格式</label>
            <select id="set-container">
              <option value="mkv" ${(s.output_container || 'mkv') === 'mkv' ? 'selected' : ''}>MKV（默认）</option>
              <option value="mp4" ${s.output_container === 'mp4' ? 'selected' : ''}>MP4</option>
            </select>
          </div>
        </div>
        <div class="field-row">
          <div class="field"><label>默认音轨模式</label>
            <select id="set-audiomode">
              <option value="isolated" ${s.default_audio_mode === 'isolated' ? 'selected' : ''}>应用隔离</option>
              <option value="all_tracks" ${s.default_audio_mode === 'all_tracks' ? 'selected' : ''}>全音轨</option>
            </select>
          </div>
          <div class="field"><label>麦克风设备</label>
            <select id="set-mic">
              <option value="">不启用</option>
              ${state.audioDevices.map((d) => `<option value="${esc(d.id)}" ${s.mic_device === d.id ? 'selected' : ''}>${esc(d.name)}</option>`).join('')}
            </select>
          </div>
        </div>
        <label class="check-row"><input type="checkbox" id="set-cursor" ${s.cursor ? 'checked' : ''} /><span>默认捕获光标</span></label>
        <label class="check-row"><input type="checkbox" id="set-wgc-border" ${s.wgc_border !== false ? 'checked' : ''} /><span>显示 Windows 捕获黄框（Win11 可关闭）</span></label>
        <label class="check-row"><input type="checkbox" id="set-global-hotkey" ${s.global_hotkey_enabled !== false ? 'checked' : ''} /><span>启用全局快捷键（Ctrl+Shift+R 启停录制 · Ctrl+Shift+S 区域截图）</span></label>

        <details class="settings-advanced">
          <summary>高级选项（采样率、编码器、分段与文件名）</summary>
          <div class="field-row" style="margin-top:10px;">
            <div class="field"><label>录制音频采样率</label>
              <select id="set-sr">
                <option value="44100" ${(s.audio_sample_rate || 48000) === 44100 ? 'selected' : ''}>44.1 kHz</option>
                <option value="48000" ${(s.audio_sample_rate || 48000) === 48000 ? 'selected' : ''}>48 kHz（默认）</option>
                <option value="88200" ${(s.audio_sample_rate || 48000) === 88200 ? 'selected' : ''}>88.2 kHz</option>
                <option value="96000" ${(s.audio_sample_rate || 48000) === 96000 ? 'selected' : ''}>96 kHz</option>
              </select>
            </div>
            <div class="field"><label>分段时长（秒）</label>
              <input type="number" id="set-seg" min="1" max="60" value="${s.segment_secs}" />
            </div>
          </div>
          <div class="hint" id="set-sample-rate-note" style="margin:-4px 0 10px;">原生混音率查询中…</div>
          <div class="field">
            <label>编码器</label>
            <select id="set-enc">
              <option value="auto" ${s.encoder === 'auto' ? 'selected' : ''}>自动（nvenc → qsv → amf → h264_mf）</option>
              ${encs.map((e) => `<option value="${esc(e.name)}" ${s.encoder === e.name ? 'selected' : ''} ${e.available ? '' : 'disabled'}>${esc(e.name)}${e.available ? '' : '（本机不可用）'}</option>`).join('')}
            </select>
          </div>
          <label class="check-row"><input type="checkbox" id="set-keep-segments" ${s.keep_segments ? 'checked' : ''} /><span>保留原始分段（调试/排查用）</span></label>
          <label class="check-row"><input type="checkbox" id="set-window-title" ${s.include_window_title_in_filename ? 'checked' : ''} /><span>成品文件名包含窗口标题</span></label>
        </details>

        <div style="margin-top:16px;display:flex;gap:10px;align-items:center;">
          <button class="btn-primary" id="btn-save-settings">保存设置</button>
          <span id="settings-msg" class="muted" style="font-size:12.5px;"></span>
        </div>`;

      $('#btn-browse-set-outdir')?.addEventListener('click', async () => {
        try {
          const picked = await api.pickDirectory($('#set-outdir')?.value || s.output_dir || null);
          if (picked && $('#set-outdir')) $('#set-outdir').value = picked;
        } catch (e) { toast('err', `选择目录失败：${e}`); }
      });

      $('#btn-save-settings').addEventListener('click', async () => {
        const form = {
          output_dir: $('#set-outdir').value.trim(),
          fps: Number($('#set-fps').value),
          audio_sample_rate: Number($('#set-sr').value),
          output_container: $('#set-container').value,
          cursor: $('#set-cursor').checked,
          default_audio_mode: $('#set-audiomode').value,
          mic_device: $('#set-mic').value || null,
          encoder: $('#set-enc').value,
          segment_secs: Math.max(1, Number($('#set-seg').value) || 5),
          keep_segments: $('#set-keep-segments').checked,
          include_window_title_in_filename: $('#set-window-title').checked,
          wgc_border: $('#set-wgc-border').checked,
          global_hotkey_enabled: $('#set-global-hotkey').checked,
        };
        const msg = $('#settings-msg');
        try {
          await enqueueSettingsWrite(async () => {
            const base = await api.getSettings();
            const next = { ...base, ...form };
            await api.setSettings(next);
            state.settings = next;
          });
          applySettingsDefaults();
          msg.textContent = '已保存';
          toast('ok', '设置已保存');
        } catch (e) {
          msg.textContent = `保存失败：${e}`;
          toast('err', `保存失败：${e}`);
        }
      });

      $('#set-sr').addEventListener('change', () => renderSampleRateNote());
      $('#set-mic').addEventListener('change', () => refreshSampleRates());
      refreshSampleRates();
    }

    // -------------------------------------------------------------------------
    // 关于视图
    // -------------------------------------------------------------------------
    async function renderAbout() {
      const meta = $('#about-meta');
      const docs = $('#about-docs');
      const pre = $('#about-doc-text');
      if (!meta || !docs || !pre) return;

      if (!state.about.info && !state.about.loading) {
        state.about.loading = true;
        meta.textContent = '加载中…';
        try {
          state.about.info = await api.getAppInfo();
        } catch {
          meta.textContent = '读取关于信息失败';
          state.about.loading = false;
          return;
        }
        state.about.loading = false;
      }
      if (!state.about.info) return;
      const info = state.about.info;
      meta.innerHTML = `
        <div class="hint">版本：${esc(info.version || 'unknown')}</div>
        <div class="hint">Windows：${esc(state.caps?.os_build || '未知')}</div>
        <div class="hint">FFmpeg：${esc(info.ffmpeg_build || 'unknown')}</div>
        <div class="hint">本版本只展示已随包的 FFmpeg 文档；第三方通知、EULA、隐私条款不在本页。</div>`;
      docs.innerHTML = (info.docs || []).map((d) => `
        <div class="hint" style="margin:8px 0;">
          <button class="btn-sm btn-ghost" data-about-doc="${esc(d.id)}">${esc(d.title)}</button>
          <span class="muted" style="font-size:12px;margin-left:8px;">${esc(d.status)} · ${Number(d.bytes) || 0} B</span>
        </div>`).join('');
      $$('#about-docs [data-about-doc]').forEach((btn) => {
        btn.addEventListener('click', () => loadAboutDoc(btn.dataset.aboutDoc, false));
      });
      if (state.about.selected) loadAboutDoc(state.about.selected, true);
    }

    async function loadAboutDoc(id, quiet) {
      const pre = $('#about-doc-text');
      if (!pre) return;
      pre.hidden = false;
      pre.textContent = '加载中…';
      try {
        const doc = await api.readLegalDoc(id);
        pre.textContent = doc.text;
        state.about.selected = id;
      } catch {
        pre.textContent = '文档不可用';
        if (!quiet) toast('err', '读取文档失败');
      }
    }

    // -------------------------------------------------------------------------
    // 一次性静态按钮绑定（截图 / 合并）
    // -------------------------------------------------------------------------
    function bindEvents() {
      $('#btn-shot-refresh')?.addEventListener('click', () => refreshTargets());

      $('#btn-region-shot')?.addEventListener('click', async (e) => {
        const btn = e.currentTarget;
        btn.disabled = true;
        try {
          await api.openRegionOverlay();
        } catch (err) {
          toast('err', `无法打开区域截图覆盖层：${err}`);
        } finally {
          btn.disabled = false;
        }
      });

      $('#merge-add-btn')?.addEventListener('click', () => {
        const v = $('#merge-add-input').value.trim();
        if (!v) return;
        state.merge.extra.push(v);
        state.merge.picked.add(v);
        $('#merge-add-input').value = '';
        renderMergeList();
      });

      $('#btn-merge')?.addEventListener('click', async () => {
        const paths = [...state.merge.picked];
        const out = $('#merge-out').value.trim();
        if (!out) { toast('warn', '请填写输出路径'); return; }
        if (paths.includes(out)) { toast('warn', '输出路径不能与输入文件相同'); return; }
        state.merge.running = true;
        state.merge.progress = 0;
        $('#btn-merge').disabled = true;
        $('#merge-progress').innerHTML = `
          <div class="muted" style="font-size:12.5px;margin-bottom:6px;">合并中（流拷贝，不重编码）…</div>
          <div class="progress indet"><i></i></div>`;
        try {
          const res = await api.mergeRecordings(paths, out);
          $('#merge-progress').innerHTML = `
            <div class="notice info" style="margin:0;display:flex;align-items:center;justify-content:space-between;gap:10px;">
              <div style="min-width:0;">合并完成<span class="mono" style="display:block;margin-top:4px;word-break:break-all;">${esc(res.out)}</span></div>
              <button type="button" class="btn-sm btn-ghost" id="btn-merge-reveal" style="flex:none;">打开位置</button>
            </div>`;
          $('#btn-merge-reveal')?.addEventListener('click', () => {
            api.revealFile(res.out).catch((e) => toast('err', `打开位置失败：${e}`));
          });
          state.merge.picked.clear();
          toast('ok', '合并完成', res.out);
        } catch (e) {
          $('#merge-progress').innerHTML = `<div class="notice err" style="margin:0;">合并失败：${esc(e)}（输入文件已保留）</div>`;
          toast('err', `合并失败：${e}`);
        }
        state.merge.running = false;
        renderMergeList();
      });
    }

    return {
      renderScreenshotView,
      renderShotLists,
      renderShotHistory,
      renderMerge,
      renderMergeList,
      renderSettings,
      renderAbout,
      bindEvents,
    };
  }

  return { create };
})();
