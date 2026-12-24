// What one window does with what another tells it.
import { describe, it, expect, vi, beforeAll } from 'vitest';

const handlers = new Map<string, (event: { payload: unknown }) => unknown>();
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (name: string, handler: (event: { payload: unknown }) => unknown) => {
    handlers.set(name, handler);
    return () => {};
  }),
  emit: vi.fn(),
}));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ label: 'main' }) }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(async (command: string) => {
    if (command === 'get_jellyfin_status') return { connected: true };
    if (command === 'get_media_backends') return { jellyfin: { connected: true }, opensubsonic: { connected: false } };
    return undefined;
  }),
}));

const { invoke } = await import('@tauri-apps/api/core');
const { setupEventListeners } = await import('./events');
const { getAuthExpired, setAuthExpired } = await import('#lib/stores/jellyfin.svelte.js');

describe('cross-window events in main', () => {
  beforeAll(async () => {
    await setupEventListeners();
  });

  const invoked = () => vi.mocked(invoke).mock.calls.map(([command]) => command);

  // A full play and a short one; distinct ids get past the repeat guard.
  function finishTwoTracks(prefix: string): void {
    for (const [jellyfinId, playedMs] of [[`${prefix}-full`, 200_000], [`${prefix}-short`, 1_000]] as const) {
      handlers.get('track-finished')!({
        payload: { type: 'trackFinished', track: { jellyfinId, durationMs: 200_000 }, playedMs, finishedAt: 1 },
      });
    }
  }

  const setScrobbling = (scrobbleEnabled: boolean) =>
    handlers.get('settings-changed')!({ payload: { from: 'settings', settings: { scrobbleEnabled } } });

  it('with scrobbling on, a finished track is scrobbled or skipped', () => {
    setScrobbling(true);
    vi.mocked(invoke).mockClear();

    finishTwoTracks('on');

    expect(invoked()).toEqual(expect.arrayContaining(['scrobble_track', 'skip_track']));
  });

  it('turning scrobbling off in Settings sends neither a scrobble nor a skip', () => {
    setScrobbling(false);
    vi.mocked(invoke).mockClear();

    finishTwoTracks('off');

    expect(invoked()).not.toContain('scrobble_track');
    expect(invoked()).not.toContain('skip_track');
  });

  it("a 'scrobble' change leaves the media server alone", async () => {
    vi.mocked(invoke).mockClear();

    handlers.get('connection-changed')!({ payload: 'scrobble' });

    await vi.waitFor(() => expect(invoked()).toEqual(expect.arrayContaining(['get_music_service_status', 'get_sync_status'])));
    expect(invoked()).not.toContain('get_jellyfin_status');
    expect(invoked()).not.toContain('get_media_backends');
  });

  it("a 'connected' change clears the expired session", async () => {
    setAuthExpired(true);
    vi.mocked(invoke).mockClear();

    handlers.get('connection-changed')!({ payload: 'connected' });

    await vi.waitFor(() => expect(getAuthExpired()).toBe(false));
    expect(invoked()).toEqual(expect.arrayContaining(['get_jellyfin_status', 'get_media_backends']));
  });
});
