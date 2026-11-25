// 009A startup-model spike: minimal deterministic coordinator model.
//
// Semantics are fixed by docs/spikes/009a-startup-model/check-ledger-v4.md,
// docs/spikes/009a-startup-model/expected-v4/observations.json,
// docs/spikes/009a-startup-model/check-ledger-v6.md,
// docs/spikes/009a-startup-model/expected-v6/cancel.json,
// docs/spikes/009a-startup-model/check-ledger-v7.md,
// docs/spikes/009a-startup-model/expected-v7/fail.json,
// docs/spikes/009a-startup-model/check-ledger-v8.md and
// docs/spikes/009a-startup-model/expected-v8/commit.json, and
// docs/spikes/009a-startup-model/check-ledger-v9.md and
// docs/spikes/009a-startup-model/expected-v9/stop-publish.json. The model never
// reads case IDs, expectations, or wall-clock time: it only reacts to the
// inputs the driver delivers, one at a time. Its actual actions — audio
// connection requests, media writes, returns, stops — are delivered through
// checker-supplied receivers, so the model keeps no acceptance logs and does
// no content merging. No imports, no timers, no async, no third-party code.

const AUDIO_START_DEADLINE_MS = 5000; // PH-05: unanswered a0 request times out.
const FAILURE_RECLAIM_DELAY_MS = 2000; // OWN-04: bounded failure reclamation.
const PACKET_SAMPLE_COUNT = 96; // Packet P carries 96 synthetic samples.
const DEFAULT_FPS = 30;
const DEFAULT_SAMPLE_RATE = 48000;
const AUDIO_TRACK = 0;

function createModel(init, receivers) {
  const cfg = init || {};
  const held = Array.isArray(cfg.held) ? cfg.held.slice() : [];
  const pending = Array.isArray(cfg.pending) ? cfg.pending.slice() : [];
  return {
    now: 0,
    receivers, // checker-supplied: onAudioRequest, onMediaWrite, onReturn, onStop, onStartOk
    mode: cfg.mode === "naive" ? "naive" : "H6",
    route: typeof cfg.route === "number" ? cfg.route : 0,
    fps: typeof cfg.fps === "number" ? cfg.fps : DEFAULT_FPS,
    sampleRate: typeof cfg.sampleRate === "number" ? cfg.sampleRate : DEFAULT_SAMPLE_RATE,
    routes: {}, // route -> { T0, videoWritten, a0Requested, a0WaitStart, audioConnected }
    audioWritten: {}, // "route:track" -> Set of already-written sample slots
    terminal: null,
    admission: held.length > 0 || pending.length > 0 ? "held" : "free",
    held,
    pending,
    committed: false,
    slot: null, // committed route lifecycle: recording | stopping (v9)
    publishedMedia: 0, // committed route finalize count (v9)
    routeHeld: [], // resources handed over to the committed route (still held)
    routePending: [], // in-flight resources handed over to the committed route
    failAt: null,
    failCode: null,
    failIndexes: null,
    returned: false,
  };
}

function routeState(model, route) {
  const key = String(route);
  if (!model.routes[key]) {
    model.routes[key] = {
      T0: null,
      videoWritten: new Set(),
      a0Requested: false,
      a0WaitStart: null,
      audioConnected: {},
    };
  }
  return model.routes[key];
}

function audioWrittenSet(model, route, track) {
  const key = `${route}:${track}`;
  if (!model.audioWritten[key]) model.audioWritten[key] = new Set();
  return model.audioWritten[key];
}

// The coordinator's own connection request for the a0 input: handed to the
// request receiver (the checker records the registration time and order) and
// it starts the PH-05 wait.
function requestAudio(model, route) {
  const rs = routeState(model, route);
  rs.a0Requested = true;
  rs.a0WaitStart = model.now;
  model.receivers.onAudioRequest(route, AUDIO_TRACK);
}

// Write video slots [0, toSlot] with one material value, one receiver call per
// target slot. Every target slot may be written only once: a duplicate write
// throws. After its first actual video write the H6 model requests the a0
// input itself (the driver must not do it for the model).
function placeVideo(model, route, toSlot, material) {
  if (toSlot < 0) return;
  const rs = routeState(model, route);
  for (let slot = 0; slot <= toSlot; slot += 1) {
    if (rs.videoWritten.has(slot)) {
      throw new Error(`duplicate video write: route ${route} slot ${slot}`);
    }
  }
  for (let slot = 0; slot <= toSlot; slot += 1) {
    rs.videoWritten.add(slot);
    model.receivers.onMediaWrite("video", slot, material);
  }
  if (!rs.a0Requested && model.mode !== "naive") {
    requestAudio(model, route);
  }
}

function onVideoConnected(model, route) {
  routeState(model, route).T0 = model.now;
  // Naive is the counterfactual fixture: video connection alone triggers the
  // a0 request. H6 must keep waiting until it has actually written video.
  if (model.mode === "naive" && model.terminal === null && !routeState(model, route).a0Requested) {
    requestAudio(model, route);
  }
}

function onFresh(model, route, ts, material) {
  if (model.terminal !== null) return; // late frames after terminal: ignored
  const rs = routeState(model, route);
  if (rs.T0 === null) return; // video not connected on this route yet
  const slot = Math.floor(((ts - rs.T0) * model.fps) / 1000);
  if (slot >= 0) placeVideo(model, route, slot, material);
}

// A B seed is never a media input: it only proves that the frozen geometry is
// readable. It must not write video slots, even when its timestamp is valid.
function onSeed() {}

function onAudioConnected(model, route, track) {
  routeState(model, route).audioConnected[track] = true;
}

// The model starts supplying audio itself: silence from T0 up to the
// activation moment, target sample slots from 0, one receiver call per slot.
// Already written positions are not rewritten.
function onAudioActivated(model, route, track) {
  if (model.terminal !== null) return; // no new media after the terminal
  const rs = routeState(model, route);
  if (rs.T0 === null) return;
  const written = audioWrittenSet(model, route, track);
  const endSlot = Math.floor(((model.now - rs.T0) * model.sampleRate) / 1000);
  for (let slot = 0; slot < endSlot; slot += 1) {
    if (!written.has(slot)) {
      written.add(slot);
      model.receivers.onMediaWrite(`a${track}`, slot, 0);
    }
  }
}

// Packet P: the sample at in-packet offset i carries the value i+1 (1..96).
// Only the actual values of still-unwritten target positions are handed to
// the media receiver — never a source offset or a packet name as an answer.
function onPacket(model, sourceStart) {
  if (model.terminal !== null) return; // no new media after the terminal
  const written = audioWrittenSet(model, model.route, AUDIO_TRACK);
  for (let i = 0; i < PACKET_SAMPLE_COUNT; i += 1) {
    const position = sourceStart + i;
    if (!written.has(position)) {
      written.add(position);
      model.receivers.onMediaWrite(`a${AUDIO_TRACK}`, position, i + 1);
    }
  }
}

// The first terminal wins: it fixes the returned [code, indexes, kind] triple,
// stamps the reclamation clock, and stops every currently held resource
// (healthy siblings included); pending in-flight acquisitions stay counted in
// outstanding. Later terminal events have no effect.
function beginTerminal(model, code, indexes, kind) {
  if (model.terminal !== null) return;
  model.terminal = [code, indexes, kind];
  model.failAt = model.now;
  model.failCode = code;
  model.failIndexes = indexes;
  for (const id of model.held) model.receivers.onStop(id);
}

function onFail(model, route, code) {
  beginTerminal(model, code, [route], "event");
}

// A driver-cancelled start: the terminal indexes stay null (there is no failed
// route) and the same bounded reclamation logic applies from here on.
function onCancel(model) {
  beginTerminal(model, "E_START_CANCELLED", null, "event");
}

// The single legal commit of the D_READY fixture: the startup transaction's
// resources are handed over to the committed route (never reclaimed on the
// startup side), admission frees with no terminal and no failure reclaim, and
// the route receives exactly one success receipt with its projected id.
function onCommit(model) {
  model.committed = true;
  model.slot = "recording";
  model.routeHeld = model.held.slice();
  model.routePending = model.pending.slice();
  model.held = [];
  model.pending = [];
  model.admission = "free";
  model.receivers.onStartOk([`r${model.route}`]);
}

// v9: post-commit publish/stop-scan/finalize. The publish and stop-scan
// parameters are derived only from the model's own committed slot state, never
// from the input label or case id. Repeated stopAll still reports one scan;
// when the slot is already stopping the scan result is empty.
function onPublish(model) {
  if (!model.committed) return;
  model.receivers.onPublish([`r${model.route}`], model.slot);
}

function onStopAll(model) {
  if (!model.committed) return;
  const routeIds = model.slot === "recording" ? [`r${model.route}`] : [];
  model.receivers.onStopScan(routeIds);
  if (model.slot === "recording") model.slot = "stopping";
}

function onFinalize(model) {
  if (!model.committed) return;
  if (model.publishedMedia === 0) model.publishedMedia = 1;
}

function onBegin(model, id) {
  if (model.terminal !== null) return; // no new acquisition after the terminal
  if (!model.pending.includes(id) && !model.held.includes(id)) model.pending.push(id);
}

function onAcquired(model, id) {
  const index = model.pending.indexOf(id);
  if (index < 0) return; // unmatched notification leaves state untouched
  model.pending.splice(index, 1);
  model.held.push(id);
  if (model.terminal !== null) model.receivers.onStop(id);
}

function onReleaseProof(model, id) {
  const heldIndex = model.held.indexOf(id);
  const pendingIndex = model.pending.indexOf(id);
  if (heldIndex < 0 && pendingIndex < 0) return; // unrelated id: no effect
  if (heldIndex >= 0) model.held.splice(heldIndex, 1);
  if (pendingIndex >= 0) model.pending.splice(pendingIndex, 1);
  if (model.held.length === 0 && model.pending.length === 0) {
    model.admission = "free";
    // An early all-released proof returns immediately with cleanup_pending
    // false; after a pending=true receipt the proof only frees admission.
    if (!model.returned && model.failAt !== null) {
      model.returned = true;
      model.receivers.onReturn(model.failCode, model.failIndexes, false);
    }
  }
}

// Synchronous deadline effects of the current clock: the PH-05 start timeout
// and the OWN-04 bounded failure reclamation. Runs after every delivered
// input so a sampled snapshot never misses an effect the clock has passed.
function runDeadlines(model) {
  if (model.terminal === null) {
    for (const key of Object.keys(model.routes)) {
      const rs = model.routes[key];
      if (
        rs.a0Requested &&
        rs.a0WaitStart !== null &&
        !rs.audioConnected[AUDIO_TRACK] &&
        model.now - rs.a0WaitStart >= AUDIO_START_DEADLINE_MS
      ) {
        model.terminal = ["E_START_FAILED", [Number(key)], "ph05"];
        break;
      }
    }
  }
  if (
    model.failAt !== null &&
    !model.returned &&
    model.held.length + model.pending.length > 0 &&
    model.now - model.failAt >= FAILURE_RECLAIM_DELAY_MS
  ) {
    model.returned = true;
    model.receivers.onReturn(model.failCode, model.failIndexes, true);
  }
}

function register(model, input) {
  if (!Array.isArray(input) || input.length < 2 || !Number.isInteger(input[0])) {
    throw new Error(`invalid input: ${JSON.stringify(input)}`);
  }
  model.now = input[0];
  const label = input[1];
  const args = input.slice(2);
  switch (label) {
    case "advance":
      break;
    case "videoConnected":
      onVideoConnected(model, args[0]);
      break;
    case "fresh":
      onFresh(model, args[0], args[1], args[2]);
      break;
    case "seed":
      onSeed(model, args[0], args[1], args[2]);
      break;
    case "audioConnected":
      onAudioConnected(model, args[0], args[1]);
      break;
    case "audioActivated":
      onAudioActivated(model, args[0], args[1]);
      break;
    case "packet":
      onPacket(model, args[1]);
      break;
    case "fail":
      onFail(model, args[0], args[1]);
      break;
    case "cancel":
      onCancel(model);
      break;
    case "commit":
      onCommit(model);
      break;
    case "begin":
      onBegin(model, args[0]);
      break;
    case "acquired":
      onAcquired(model, args[0]);
      break;
    case "releaseProof":
      onReleaseProof(model, args[0]);
      break;
    case "publish":
      onPublish(model);
      break;
    case "stopAll":
      onStopAll(model);
      break;
    case "finalize":
      onFinalize(model);
      break;
    default:
      throw new Error(`unknown input label: ${label}`);
  }
  runDeadlines(model);
}

function copyValue(value) {
  if (Array.isArray(value)) return value.map(copyValue);
  if (value !== null && typeof value === "object") {
    const copy = {};
    for (const key of Object.keys(value)) copy[key] = copyValue(value[key]);
    return copy;
  }
  return value;
}

// The model exposes only its own coordination state; every observation log
// lives on the checker's side of the receiver boundary.
function snapshotModel(model) {
  return {
    terminal: copyValue(model.terminal),
    admission: model.admission,
    held: copyValue(model.held),
    pending: copyValue(model.pending),
    outstanding: copyValue(model.held.concat(model.pending)),
    committed: model.committed,
    slot: model.slot,
    publishedMedia: model.publishedMedia,
    routeHeld: copyValue(model.routeHeld),
    routePending: copyValue(model.routePending),
  };
}

export { createModel, register, snapshotModel };
