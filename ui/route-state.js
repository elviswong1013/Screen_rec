// ============================================================================
// ui/route-state.js — 录制卡片终态护栏（M16/REQ-12）与版本化元数据（007）
//
// 规则：**迟到旧快照不得覆盖已收到的终态**。终态（done/failed）一旦到达：
// - 非终态事件/快照（recording/stopping/…）一律忽略；
// - 终态与终态之间只补全缺失字段（path / stop_notice），不互相降级。
// - revision 较旧/相同的事件幂等拒绝；较新事件即使同状态也合并权威元数据。
//
// 同时被浏览器（经典 <script>）与 Node runner（globalThis）使用。
// ============================================================================
(function (root) {
  'use strict';

  const TERMINAL = new Set(['done', 'failed']);

  function mapState(rawState) {
    if (rawState === 'finalized') return 'done';
    if (rawState === 'failed') return 'failed';
    return rawState;
  }

  function isTerminal(value) {
    if (typeof value === 'string') return TERMINAL.has(value);
    return !!value && TERMINAL.has(value.state);
  }

  function hasRevision(value) {
    return !!value && Number.isFinite(value.revision);
  }

  // 较旧/相同 revision 在修改任何状态、路径、首因或元数据之前整体拒绝。
  function acceptsRevision(r, meta) {
    return !hasRevision(r) || !hasRevision(meta) || meta.revision > r.revision;
  }

  // 无 revision 的旧快照仍可推进旧状态通道，但不得覆盖已版本化卡片元数据。
  function mergeMetadata(r, meta) {
    if (!meta || (hasRevision(r) && !hasRevision(meta))) return false;
    let changed = false;
    if (hasRevision(meta)) {
      r.revision = meta.revision;
      changed = true;
    }
    if (meta.region_recording) {
      r.regionRecording = meta.region_recording;
      if (meta.region_recording.border_error) r.borderError = meta.region_recording.border_error;
      changed = true;
    }
    if (meta.capture_warning) {
      r.captureWarning = meta.capture_warning;
      changed = true;
    }
    return changed;
  }

  /**
   * 应用状态（事件/快照共用）。返回是否发生可见变更。
   * @param {object} r 卡片状态
   * @param {string} rawState 后端状态（recording/stopping/finalized/failed）
   * @param {string|null} finalPath
   * @param {object|null} stopNotice
   * @param {object|null} meta {revision, region_recording?, capture_warning?}
   */
  function applyRouteState(r, rawState, finalPath, stopNotice, meta = null) {
    if (!r || !acceptsRevision(r, meta)) return false;
    const next = mapState(rawState);
    // REQ-12：已终态 → 旧的非终态快照/事件不得回退。
    if (isTerminal(r.state) && !isTerminal(next)) return false;
    if (isTerminal(r.state) && isTerminal(next)) {
      // 终态之间只补全，不降级/不覆盖已有路径；较新元数据仍可合并。
      let changed = mergeMetadata(r, meta);
      if (!r.path && finalPath) {
        r.path = finalPath;
        r.paths = r.paths || [finalPath];
        changed = true;
      }
      if (!r.stopNotice && stopNotice) {
        r.stopNotice = stopNotice;
        changed = true;
      }
      return changed;
    }
    if (r.state === next && !finalPath && !stopNotice && !meta) return false;
    let changed = mergeMetadata(r, meta);
    if (r.state !== next) {
      r.state = next;
      changed = true;
    }
    if (finalPath) {
      r.path = finalPath;
      r.paths = r.paths || [finalPath];
      changed = true;
    }
    // 停止首因 first-write-wins；后续事件只补充独立诊断。
    if (stopNotice && !r.stopNotice) {
      r.stopNotice = stopNotice;
      changed = true;
    }
    if (isTerminal(r.state) && !r.finishedAt) r.finishedAt = Date.now();
    return changed;
  }

  /** route_error：告警+终态；已完成后再报错只保留错误展示，不回退状态。 */
  function applyRouteError(r, code, message, severity, meta = null) {
    if (!r || !acceptsRevision(r, meta)) return false;
    mergeMetadata(r, meta);
    r.error = { code, message };
    if (!isTerminal(r.state)) {
      r.state = 'failed';
      r.finishedAt = r.finishedAt || Date.now();
    }
    return true;
  }

  /** route_finalized：成品就绪（即使此前失败，也以成品路径为准 → done）。 */
  function applyRouteFinalized(r, path, paths, stopNotice, meta = null) {
    if (!r || !acceptsRevision(r, meta)) return false;
    mergeMetadata(r, meta);
    r.state = 'done';
    if (path) {
      r.path = path;
      r.paths = paths || [path];
    }
    if (stopNotice && !r.stopNotice) r.stopNotice = stopNotice;
    r.finishedAt = r.finishedAt || Date.now();
    return true;
  }

  /** 早于卡片注册到达的事件/启动回包（未知 route_id 缓存）。 */
  function applyPending(r, pending) {
    if (!r || !pending) return false;
    const state = pending.state || (pending.path ? 'finalized' : 'recording');
    const path = pending.final_path || pending.path || null;
    // 成品路径是最终结果：即使先收到 route_error（failed），finalized 也以 done 为准。
    if (state === 'finalized' || state === 'done' || path) {
      const changed = applyRouteFinalized(r, path, pending.paths, pending.stop_notice || null, pending);
      if (changed && pending.error && !r.error) r.error = pending.error;
      return changed;
    }
    if (pending.error) {
      const changed = applyRouteError(
        r, pending.error.code, pending.error.message, pending.error.severity, pending,
      );
      if (changed && pending.stop_notice && !r.stopNotice) r.stopNotice = pending.stop_notice;
      return changed;
    }
    return applyRouteState(r, state, null, pending.stop_notice || null, pending);
  }

  /** 快照路由条目合并（终态护栏 + revision/权威元数据）。 */
  function mergeSnapshotRoute(r, rs) {
    if (!r || !rs) return false;
    return applyRouteState(r, rs.state, rs.final_path, rs.stop_notice, rs);
  }

  root.SRRouteState = {
    mapState,
    isTerminal,
    applyRouteState,
    applyRouteError,
    applyRouteFinalized,
    applyPending,
    mergeSnapshotRoute,
  };
})(typeof window !== 'undefined' ? window : globalThis);
