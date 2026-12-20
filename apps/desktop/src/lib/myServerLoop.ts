import { refresh, needsRefresh } from './myServer';
import { loadMyServers, saveMyServers, serverInfo, setServerInfo } from './network';

/** Asks every saved server for what it offers when that is due. Returns whether anything changed. */
export async function refreshMyServers(force = false): Promise<boolean> {
  let changed = false;
  for (const saved of loadMyServers()) {
    const before = serverInfo(saved.base);
    if (!force && !needsRefresh(before)) continue;
    const info = await refresh(saved, before, (url, init) => fetch(url, init));
    const entries = loadMyServers();
    const current = entries.find((s) => s.base === saved.base);
    if (!current || current.token !== saved.token || current.key !== saved.key
        || current.capabilitiesRequired !== saved.capabilitiesRequired) continue;
    setServerInfo(saved.base, info);
    // A server added before it had an identity (or by an older app) is pinned the first time it proves one.
    const key = info.identity?.key;
    if (!info.error && key && (!saved.key || (info.capabilitiesVerified && !saved.capabilitiesRequired))) {
      saveMyServers(entries.map((s) => s.base === saved.base
        ? { ...s, key, ...(info.capabilitiesVerified ? { capabilitiesRequired: true } : {}) } : s));
    }
    changed = true;
  }
  return changed;
}

/** Looks now and then every few minutes; `onChange` runs after a new answer so the engine can pick it up. */
export function watchMyServers(onChange: () => void): () => void {
  let stopped = false;
  let running = false;
  const tick = async () => {
    // One look at a time (a slow server), and none that lands after the watch ended goes to the engine it was for.
    if (stopped || running) return;
    running = true;
    try {
      const changed = await refreshMyServers();
      if (!stopped && changed) onChange();
    } finally {
      running = false;
    }
  };
  void tick();
  const id = setInterval(() => void tick(), 5 * 60_000);
  return () => {
    stopped = true;
    clearInterval(id);
  };
}
