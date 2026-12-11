// 009A startup-model spike checker (v4 + v6 + v7 + v8 + v9 protocols).
//
// Reads the frozen expectations (expected-v4/observations.json,
// expected-v6/cancel.json, expected-v7/fail.json, expected-v8/commit.json and
// expected-v9/stop-publish.json) and drives each case step by step: one input
// per registration, an immediate receiver-side sampling, deep comparison of
// the listed want fields. The checker owns the virtual clock and the passive
// receivers (request, return, media write, stop, publish, stop scan) and
// injects them into the model, so every log records the actual arguments in
// actual order; the checker expands media values itself from the raw writes.
// Writes a deterministic report (no wall-clock data) to
// docs/spikes/009a-startup-model/raw/report-v9.json and exits 0 only when
// every asserted field of every case matched.

import fs from "node:fs";
import path from "node:path";
import { createModel, register, snapshotModel } from "./model.mjs";

function toPosix(p) {
  return p.split(path.sep).join("/");
}

function repoRootFromArgv1() {
  if (!process.argv[1]) {
    throw new Error("cannot derive repo root: process.argv[1] is empty");
  }
  // <root>/tools/spikes/009a-startup-model/check.mjs -> three levels up.
  const scriptDir = path.dirname(path.resolve(process.argv[1]));
  return path.resolve(scriptDir, "..", "..", "..");
}

function deepEqual(a, b) {
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  if (Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) return false;
    for (let i = 0; i < a.length; i += 1) {
      if (!deepEqual(a[i], b[i])) return false;
    }
    return true;
  }
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") {
    return a === b;
  }
  const keysA = Object.keys(a);
  const keysB = Object.keys(b);
  if (keysA.length !== keysB.length) return false;
  for (const key of keysA) {
    if (!Object.prototype.hasOwnProperty.call(b, key)) return false;
    if (!deepEqual(a[key], b[key])) return false;
  }
  return true;
}

function deepCopy(value) {
  if (Array.isArray(value)) return value.map(deepCopy);
  if (value !== null && typeof value === "object") {
    const copy = {};
    for (const key of Object.keys(value)) copy[key] = deepCopy(value[key]);
    return copy;
  }
  return value;
}

// Passive receivers: record the actual arguments at the current input time,
// make no connection decisions, close no timers, choose no frames, fill no
// silence, trim nothing. The success-receipt receiver reads the model state
// through the getModel closure at the exact call moment and fails the step if
// the receipt is not backed by a complete commit state.
function createReceivers(clock, log, getModel) {
  return {
    onAudioRequest(route, track) {
      log.req.push([clock.now, route, track]);
      log.flow.push(`audio:${route}:${track}`);
    },
    onMediaWrite(track, position, value) {
      log.writes.push([track, position, value]);
      if (track === "video" && !log.sawVideoWrite) {
        log.sawVideoWrite = true;
        log.flow.push("video:first");
      }
    },
    onReturn(code, routeIndexes, cleanupPending) {
      log.returns.push([clock.now, code, routeIndexes, cleanupPending]);
    },
    onStop(id) {
      log.stopHeld.push([clock.now, id]);
    },
    onStartOk(routeIds) {
      const snap = getModel();
      const startupEmpty =
        snap.held.length === 0 && snap.pending.length === 0 && snap.outstanding.length === 0;
      if (
        snap.committed !== true ||
        snap.admission !== "free" ||
        !startupEmpty ||
        !deepEqual(snap.routeHeld, ["dir"]) ||
        !deepEqual(snap.routePending, ["pipe"])
      ) {
        throw new Error(
          `start-ok receipt without complete commit state: ${JSON.stringify({
            committed: snap.committed,
            admission: snap.admission,
            held: snap.held,
            pending: snap.pending,
            outstanding: snap.outstanding,
            routeHeld: snap.routeHeld,
            routePending: snap.routePending,
          })}`,
        );
      }
      log.okReply.push([clock.now, routeIds]);
    },
    onPublish(routeIds, state) {
      log.published.push([clock.now, [...routeIds], state]);
    },
    onStopScan(routeIds) {
      log.requested.push([clock.now, [...routeIds]]);
    },
  };
}

// Expand the raw media writes into content segments, by track and target
// position. Every target slot must carry exactly one value: duplicates and
// holes throw here and can never be masked by a last-write-wins. Adjacent
// equal values merge as const, consecutively increasing values as rampFrom;
// chunk boundaries never influence the result.
function contentFromWrites(writes) {
  const byTrack = new Map();
  for (const entry of writes) {
    const [track, position, value] = entry;
    if (!byTrack.has(track)) byTrack.set(track, []);
    byTrack.get(track).push([position, value]);
  }
  const trackOrder = (a, b) => {
    if (a === b) return 0;
    if (a === "video") return -1;
    if (b === "video") return 1;
    return a < b ? -1 : 1;
  };
  const segments = [];
  for (const track of Array.from(byTrack.keys()).sort(trackOrder)) {
    const slots = byTrack.get(track).slice().sort((a, b) => a[0] - b[0]);
    const seen = new Set();
    for (const slot of slots) {
      if (seen.has(slot[0])) {
        throw new Error(`duplicate media write: track ${track} slot ${slot[0]}`);
      }
      seen.add(slot[0]);
    }
    let expected = 0;
    for (const slot of slots) {
      if (slot[0] !== expected) {
        throw new Error(`media write hole: track ${track} expects slot ${expected}, got ${slot[0]}`);
      }
      expected += 1;
    }
    const values = slots.map((slot) => slot[1]);
    let index = 0;
    while (index < values.length) {
      let end = index + 1;
      while (end < values.length && values[end] === values[end - 1]) end += 1;
      if (end - index >= 2) {
        segments.push([track, index, end, { const: values[index] }]);
        index = end;
        continue;
      }
      end = index + 1;
      while (end < values.length && values[end] === values[end - 1] + 1) end += 1;
      if (end - index >= 2) {
        segments.push([track, index, end, { rampFrom: values[index] }]);
        index = end;
        continue;
      }
      segments.push([track, index, index + 1, { const: values[index] }]);
      index += 1;
    }
  }
  return segments;
}

function runCase(testCase) {
  const clock = { now: 0 };
  const log = {
    req: [],
    flow: [],
    returns: [],
    stopHeld: [],
    okReply: [],
    writes: [],
    sawVideoWrite: false,
    published: [],
    requested: [],
  };
  // The receivers are built before the model exists; getModel resolves the
  // reference only when a receiver actually fires (always after assignment).
  let model;
  const getModel = () => snapshotModel(model);
  model = createModel(testCase.init, createReceivers(clock, log, getModel));
  const steps = [];
  for (let index = 0; index < testCase.steps.length; index += 1) {
    const step = testCase.steps[index];
    const record = { step: index, in: step.in, ok: true };
    try {
      clock.now = step.in[0];
      register(model, step.in);
      if (step.in[1] === "commit" || (step.in[1] === "advance" && testCase.steps[index - 1] && testCase.steps[index - 1].in[1] === "commit")) {
        const slotSnap = snapshotModel(model);
        if (slotSnap.slot !== "recording") {
          record.ok = false;
          record.error = `commit/advance did not establish a recording slot: got ${JSON.stringify(slotSnap.slot)}`;
        }
      }
      if (Object.prototype.hasOwnProperty.call(step, "want")) {
        // An immutable sample: model state plus the receiver logs, with
        // content derived independently from the raw media writes.
        const snap = {
          ...snapshotModel(model),
          req: deepCopy(log.req),
          flow: log.flow.slice(),
          returns: deepCopy(log.returns),
          stopHeld: deepCopy(log.stopHeld),
          okReply: deepCopy(log.okReply),
          published: deepCopy(log.published),
          requested: deepCopy(log.requested),
          content: contentFromWrites(log.writes),
        };
        const mismatches = [];
        for (const field of Object.keys(step.want)) {
          if (!deepEqual(snap[field], step.want[field])) {
            mismatches.push({ field, want: step.want[field], got: snap[field] });
          }
        }
        if (mismatches.length > 0) {
          record.ok = false;
          record.mismatches = mismatches;
        }
      }
    } catch (err) {
      record.ok = false;
      record.error = err && err.message ? err.message : String(err);
    }
    steps.push(record);
    if (!record.ok) break; // do not deliver later inputs after a failed step
  }
  return { id: testCase.id, ok: steps.every((s) => s.ok), steps };
}

// Dynamic receiver-copy assertion: mutate each caller-owned array after the
// callback and prove the recorded log did not change. This is deliberately
// outside the JSON report, so the frozen ten trajectories remain byte-identical.
function verifyReceiverCopies() {
  const clock = { now: 10112 };
  const log = {
    req: [],
    flow: [],
    returns: [],
    stopHeld: [],
    okReply: [],
    writes: [],
    sawVideoWrite: false,
    published: [],
    requested: [],
  };
  const receivers = createReceivers(clock, log, () => ({}));

  const publishedIds = ["r0"];
  receivers.onPublish(publishedIds, "recording");
  publishedIds[0] = "mutated";
  if (log.published[0][1][0] !== "r0") {
    throw new Error("onPublish log changed after caller mutated routeIds");
  }

  const stopIds = ["r1"];
  receivers.onStopScan(stopIds);
  stopIds[0] = "mutated";
  if (log.requested[0][1][0] !== "r1") {
    throw new Error("onStopScan log changed after caller mutated routeIds");
  }
  console.log("PASS RECEIVER-COPY");
}

function main() {
  verifyReceiverCopies();
  const root = repoRootFromArgv1();
  const expectedPaths = [
    path.join(root, "docs", "spikes", "009a-startup-model", "expected-v4", "observations.json"),
    path.join(root, "docs", "spikes", "009a-startup-model", "expected-v6", "cancel.json"),
    path.join(root, "docs", "spikes", "009a-startup-model", "expected-v7", "fail.json"),
    path.join(root, "docs", "spikes", "009a-startup-model", "expected-v8", "commit.json"),
    path.join(root, "docs", "spikes", "009a-startup-model", "expected-v9", "stop-publish.json"),
  ];
  const reportPath = path.join(root, "docs", "spikes", "009a-startup-model", "raw", "report-v9.json");
  const expected = {
    cases: expectedPaths.flatMap(
      (expectedPath) => JSON.parse(fs.readFileSync(expectedPath, "utf8")).cases,
    ),
  };

  const cases = expected.cases.map(runCase);
  const ok = cases.every((c) => c.ok);

  const report = {
    schema: 1,
    check: "009a-startup-model",
    expected: expectedPaths.map((expectedPath) => toPosix(path.relative(root, expectedPath))),
    ok,
    cases,
  };
  fs.mkdirSync(path.dirname(reportPath), { recursive: true });
  fs.writeFileSync(reportPath, `${JSON.stringify(report, null, 2)}\n`);

  for (const result of cases) {
    if (result.ok) {
      console.log(`PASS ${result.id}`);
      continue;
    }
    console.log(`FAIL ${result.id}`);
    for (const step of result.steps) {
      if (step.ok) continue;
      console.log(`  step ${step.step} in ${JSON.stringify(step.in)}`);
      if (step.error) console.log(`    error: ${step.error}`);
      for (const m of step.mismatches || []) {
        console.log(`    ${m.field}: want ${JSON.stringify(m.want)} got ${JSON.stringify(m.got)}`);
      }
    }
  }
  console.log(`report: ${toPosix(path.relative(root, reportPath))}`);
  process.exitCode = ok ? 0 : 1;
}

main();
