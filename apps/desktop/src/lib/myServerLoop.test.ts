// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import { setIdentityChecker } from './myServer';
import { refreshMyServers } from './myServerLoop';
import { loadNetworkConfig, saveMyServers, serverInfo } from './network';

afterEach(() => {
  setIdentityChecker(null);
  saveMyServers([]);
  vi.unstubAllGlobals();
});

it('enables a verified relay while the first saved origin is still waiting', async () => {
  const slow = 'https://slow.example';
  const healthy = 'https://healthy.example';
  const key = 'a'.repeat(64);
  saveMyServers([
    { name: 'Slow', base: slow, key, token: '', capabilitiesRequired: true },
    { name: 'Healthy', base: healthy, key, token: '', capabilitiesRequired: true },
  ]);
  setIdentityChecker({
    fingerprint: async () => key.slice(0, 20),
    verify: async () => true,
    verifyCapabilities: async () => true,
  });
  let finishSlow = () => {};
  const unavailable = new Promise<Response>((resolve) => {
    finishSlow = () => resolve(new Response(null, { status: 503 }));
  });
  vi.stubGlobal('fetch', vi.fn(async (url: string) => {
    const request = new URL(url);
    if (request.origin === slow) return unavailable;
    const nonce = request.searchParams.get('nonce') ?? '';
    switch (request.pathname) {
      case '/.well-known/privcord-server':
        return Response.json({ name: 'privcord-server', capability_proof_version: 1 });
      case '/identity':
        return Response.json({ key });
      case '/identity/prove':
        return Response.json({ key, nonce, sig: 'proof' });
      case '/identity/capabilities':
        return Response.json({ capabilities: { relay: true, turn: false, requires_token: false } });
      default:
        return new Response(null, { status: 404 });
    }
  }));
  const applied = vi.fn();
  const checking = refreshMyServers(true, applied);
  try {
    await vi.waitFor(() => expect(applied).toHaveBeenCalledTimes(1));
    expect(serverInfo(slow)).toBeNull();
    expect(serverInfo(healthy)?.capabilitiesVerified).toBe(true);
    expect(loadNetworkConfig().signaling).toContainEqual({ kind: 'relay', url: 'wss://healthy.example' });
    expect(loadNetworkConfig().signaling).not.toContainEqual({ kind: 'relay', url: 'wss://slow.example' });
  } finally {
    finishSlow();
    await checking;
  }
  expect(applied).toHaveBeenCalledTimes(2);
  expect(serverInfo(slow)?.error).toContain('503');
});
