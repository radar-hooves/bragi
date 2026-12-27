// Every setting on every tab is still there: rows by their label, in the states
// that show the conditional ones.
import { describe, it, expect, vi } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte';

const state = { connected: true, keyed: true, expired: null as 'jellyfin' | 'opensubsonic' | null };
const backend = () => ({ connected: state.connected, serverUrl: 'https://music.example.net' });
const commands: Record<string, () => unknown> = {
  get_settings: () => ({
    fadeEnabled: true, fadeDurationMs: 300,
    scrobbleEnabled: true, scrobbleThreshold: 50, downloadFormat: 'mp3', downloadBitrate: 256,
    llmProvider: 'openai', llmModel: '', llmBaseUrl: '', llmSystemPrompt: '', llmMaxTokens: 1024,
    librarySyncInterval: 0, recentlyAddedDays: 30, playCountSource: 'auto', themeMode: 'system', lastLibrarySync: null,
  }),
  get_jellyfin_status: () => ({ ...backend(), serverType: 'jellyfin' }),
  get_media_backends: () => ({
    active: state.expired ?? 'jellyfin',
    jellyfin: { ...backend(), authExpired: state.expired === 'jellyfin' },
    opensubsonic: { ...backend(), authExpired: state.expired === 'opensubsonic' },
  }),
  login_jellyfin: () => void (state.expired = null),
  login_subsonic: () => void (state.expired = null),
  quick_connect_check: () => true,
  get_music_service_status: () => ({ connected: state.connected, serviceUrl: 'https://scrobble.example.net' }),
  get_sync_status: () => ({ isConfigured: state.connected, pendingCount: 2 }),
  get_app_info: () => ({ version: '1.2.3', tauriVersion: '2.0.0', platform: 'macos', arch: 'aarch64', dataDir: '/data' }),
  get_developer_info: () => ({ databasePath: '/data/db', databaseSizeBytes: 2048, cacheDir: '/cache', debugMode: false }),
  get_cache_stats: () => ({ trackCount: 3, albumCount: 2, artistCount: 1 }),
  get_cache_settings: () => ({ maxSizeBytes: 1024 ** 3, currentSizeBytes: 1024, cachedTrackCount: 1 }),
  get_keep_library_offline: () => ({ enabled: false, neededBytes: 1, freeBytes: 2 }),
  get_pending_sync_operations: () =>
    Array.from({ length: 11 }, (_, id) => ({ id, operation: 'scrobble', createdAt: 0, attempts: id ? 0 : 5 })),
  get_eq_presets: () => [{ name: 'flat', displayName: 'Flat', builtin: true, bands10: Array(10).fill(0), bands18: Array(18).fill(0) }],
  get_eq_status: () => ({ enabled: true, currentPreset: 'custom', bands: Array(18).fill(0) }),
  'plugin:mcp-server|status': () => ({ enabled: true, clientFile: '/cache/client.json', error: null }),
  'plugin:telemetry|telemetry_get': () => ({ fromEnv: false, savedEndpoint: '', savedHeadersHelper: '' }),
};
vi.mock('@tauri-apps/api/core', async (original) => ({
  ...(await original<object>()),
  invoke: async (command: string) => commands[command]?.() ?? null,
}));

const { loadPreferences } = await import('#lib/stores/preferences.svelte.js');
const { refreshJellyfinStatus } = await import('#lib/stores/jellyfin.svelte.js');
const { refreshServiceStatus, refreshSyncStatus } = await import('#lib/stores/scrobble.svelte.js');
const { default: GeneralPage } = await import('./GeneralPage.svelte');
const { default: PlaybackPage } = await import('./PlaybackPage.svelte');
const { default: LibraryPage } = await import('./LibraryPage.svelte');
const { default: DownloadsPage } = await import('./DownloadsPage.svelte');
const { default: ServicesPage } = await import('./ServicesPage.svelte');
const { default: AboutDialog } = await import('./AboutDialog.svelte');
const { default: JellyfinConnection } = await import('./JellyfinConnection.svelte');
const { default: SubsonicConnection } = await import('./SubsonicConnection.svelte');

async function boot(): Promise<void> {
  await Promise.all([loadPreferences(), refreshJellyfinStatus(), refreshServiceStatus(), refreshSyncStatus()]);
}

async function expectRows(labels: string): Promise<void> {
  await waitFor(() => {
    const rows = [...document.querySelectorAll('[data-slot=settings-row]')].map((row) =>
      row.querySelector('label, .text-body')?.textContent?.trim()
    );
    expect(rows).toEqual(expect.arrayContaining(labels.split('|')));
  });
}

const onPlatform = (agent: string) => vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(agent);

describe('Settings tabs', () => {
  it('General, with Advanced opened, on macOS and Linux', async () => {
    await boot();
    onPlatform('Macintosh');
    const mac = render(GeneralPage);
    await fireEvent.click(screen.getByRole('button', { name: /Advanced/ }));
    await expectRows(
      'Appearance|Accent colour|UI scale|Show status bar|Launch at login|Start minimised|Close to tray|Minimise to tray|' +
        'Song changes|Test notifications|Bragi 1.2.3|Endpoint|Authorisation helper|Save or test|Debug mode|Device ID|' +
        'Data directory|Audio cache|Database size|Pending operations|Failed operations|Scrobble|' +
        'Play or pause|Next track|Previous track|Play or pause in the app|Search library|Show or hide Up Next|' +
        'Zoom in|Zoom out|Reset zoom to 100%'
    );
    for (const name of ['Blue', 'Teal', 'Release notes', 'Check now', 'Refresh', 'Clear 1']) {
      expect(screen.getByRole(name === 'Release notes' ? 'link' : 'button', { name })).toBeInTheDocument();
    }
    expect(screen.getByText('Always')).toBeInTheDocument();
    expect(screen.getByText('+1 more operations')).toBeInTheDocument();
    mac.unmount();

    onPlatform('Linux');
    render(GeneralPage);
    await fireEvent.click(screen.getByRole('button', { name: /Advanced/ }));
    await expectRows('Window decorations|Close to tray|Quit');
  });

  it('Playback', async () => {
    await boot();
    render(PlaybackPage);
    await expectRows(
      'Fade on pause|Fade duration|Enable equalizer|Bands|Preset|Custom profile|Reset to flat'
    );
    for (const gone of ['Crossfade', 'Crossfade duration', 'Gapless playback', 'Volume normalisation', 'Preamp']) {
      expect(screen.queryByText(gone)).not.toBeInTheDocument();
    }
    expect(screen.queryByText('Volume')).not.toBeInTheDocument();
    expect(screen.getAllByRole('slider', { name: /Gain for/ })).toHaveLength(10);
  });

  it('Library, connected and not', async () => {
    await boot();
    const connected = render(LibraryPage);
    await expectRows('Active server|Status|Connection|Sync now|Auto-sync|Last synced|Recently added period|Play count source');
    expect(screen.getAllByText('Status')).toHaveLength(2);
    connected.unmount();

    state.connected = false;
    await boot();
    render(LibraryPage);
    await expectRows('Sign-in method|Quick Connect|Sign in');
    // Both servers label their fields alike, so each is asserted by its id.
    for (const id of ['jellyfin-url', 'jellyfin-username', 'jellyfin-password', 'subsonic-url', 'subsonic-username', 'subsonic-password']) {
      expect(document.getElementById(id), id).toBeInTheDocument();
    }
    state.connected = true;
  });

  it.each([
    ['jellyfin', JellyfinConnection],
    ['subsonic', SubsonicConnection],
  ] as const)('an expired %s session asks for sign-in at the same address', async (server, Connection) => {
    state.expired = server === 'jellyfin' ? 'jellyfin' : 'opensubsonic';
    await boot();
    render(Connection);

    expect(screen.getByText('Your session has expired. Sign in again.')).toBeInTheDocument();
    const url = document.getElementById(`${server}-url`) as HTMLInputElement;
    expect(url.value).toBe('https://music.example.net');
    expect(screen.getByRole('button', { name: 'Disconnect' })).toBeInTheDocument();
    if (server === 'jellyfin') {
      expect(await screen.findByText('Quick Connect available')).toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'Start Quick Connect' })).toBeEnabled();
      await fireEvent.click(screen.getByRole('tab', { name: 'Username & Password' }));
    }

    // A later status refresh leaves an edited address alone.
    await fireEvent.input(url, { target: { value: '' } });
    await refreshJellyfinStatus();
    expect(url.value).toBe('');

    await fireEvent.input(url, { target: { value: 'https://music.example.net' } });
    for (const field of ['username', 'password']) {
      await fireEvent.input(document.getElementById(`${server}-${field}`)!, { target: { value: 'demo' } });
    }
    await fireEvent.click(screen.getByRole('button', { name: 'Log In' }));

    await expectRows('Status|Connection');
    expect(screen.queryByText(/session has expired/)).not.toBeInTheDocument();
  });

  it('Downloads', async () => {
    await boot();
    render(DownloadsPage);
    await expectRows(
      'Cache usage|Keep whole library offline|Maximum cache size|Download format|Download bitrate|Cache location|Clear cache'
    );
    expect(await screen.findByRole('progressbar', { name: 'Cache usage' })).toBeInTheDocument();
  });

  it('Services, connected and not', async () => {
    await boot();
    const connected = render(ServicesPage);
    await expectRows(
      'Enable scrobbling|Scrobble threshold|Offline queue|Status|Connection|Enable AI Playlists|Provider|Endpoint URL|' +
        'API Key|Test connection|Model|Response length budget|Curation prompt (advanced)|MCP server|Connection file'
    );
    connected.unmount();

    state.connected = false;
    await boot();
    render(ServicesPage);
    await expectRows('Service URL|API token|Connect');
    state.connected = true;
  });

  it('About', async () => {
    render(AboutDialog, { open: true });
    await waitFor(() => expect(screen.getByText('/data')).toBeInTheDocument());
    for (const text of ['1.2.3', 'Tauri version', 'Platform', 'Data directory', 'Tracks', 'Albums', 'Artists']) {
      expect(screen.getByText(text)).toBeInTheDocument();
    }
    for (const name of ['GitHub', 'MIT licence', 'Releases']) {
      expect(screen.getByRole('link', { name })).toBeInTheDocument();
    }
    expect(screen.getByRole('button', { name: 'Copy diagnostics' })).toBeInTheDocument();
  });
});
