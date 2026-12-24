<script lang="ts">
  import { Button } from '@poodle64/ui/button';
  import { StatusBadge } from '@poodle64/ui/status-badge';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import CompactSelect from './CompactSelect.svelte';
  import { getIsJellyfinConnected } from '#lib/stores/jellyfin.svelte.js';
  import { syncLibrary, getSettings } from '#lib/services/tauri.js';
  import {
    getIsSyncing,
    getLastSyncResult,
    getLastSyncMetrics,
    getLastSyncedAt,
  } from '#lib/stores/syncStatus.svelte.js';
  import {
    getPreferences,
    setPlayCountSource,
    setLibrarySyncInterval,
    setRecentlyAddedDays,
  } from '#lib/stores/preferences.svelte.js';
  import { Spinner } from '#lib/components/common/index.js';
  import { onMount } from 'svelte';

  // Read from the shared syncStatus store rather than a local
  // flag: this reflects EVERY sync trigger (this button, the toolbar, and a
  // background scheduled sync), not just one triggered from this page.
  const isSyncingLibrary = $derived(getIsSyncing());
  const librarySyncResult = $derived(getLastSyncResult());
  const lastSyncMetrics = $derived(getLastSyncMetrics());
  // The shared store only knows a timestamp once a sync has completed THIS
  // session; the initial value (from a previous session, or one the
  // scheduler ran before this page ever mounted) is read once on mount.
  let initialLastSync = $state<number | null>(null);
  const lastLibrarySync = $derived(getLastSyncedAt() ?? initialLastSync);
  const librarySyncInterval = $derived(getPreferences().librarySyncInterval);
  const recentlyAddedDays = $derived(getPreferences().recentlyAddedDays);

  const syncIntervalOptions = [
    { value: '0', label: 'Manual only' },
    { value: '3600', label: 'Every hour' },
    { value: '21600', label: 'Every 6 hours' },
    { value: '43200', label: 'Every 12 hours' },
    { value: '86400', label: 'Every day' },
    { value: '604800', label: 'Every week' },
  ];

  const recentlyAddedDaysOptions = [
    { value: '7', label: '7 days' },
    { value: '14', label: '14 days' },
    { value: '30', label: '30 days' },
    { value: '60', label: '60 days' },
    { value: '90', label: '90 days' },
  ];

  async function loadLastSync(): Promise<void> {
    try {
      initialLastSync = (await getSettings()).lastLibrarySync;
    } catch (e) {
      console.error('Failed to load settings:', e);
    }
  }

  onMount(loadLastSync);

  function formatLastSync(timestamp: number | null): string {
    if (!timestamp) return 'Never';
    const date = new Date(timestamp * 1000);
    const now = new Date();
    const diffMs = now.getTime() - date.getTime();
    const diffMins = Math.floor(diffMs / 60000);
    const diffHours = Math.floor(diffMs / 3600000);
    const diffDays = Math.floor(diffMs / 86400000);

    if (diffMins < 1) return 'Just now';
    if (diffMins < 60) return `${diffMins} minute${diffMins === 1 ? '' : 's'} ago`;
    if (diffHours < 24) return `${diffHours} hour${diffHours === 1 ? '' : 's'} ago`;
    if (diffDays < 7) return `${diffDays} day${diffDays === 1 ? '' : 's'} ago`;
    return date.toLocaleDateString('en-AU', { day: 'numeric', month: 'short', year: 'numeric' });
  }

  function formatDuration(ms: number): string {
    if (ms < 1000) return `${ms}ms`;
    const seconds = (ms / 1000).toFixed(1);
    return `${seconds}s`;
  }

  // Where play counts come from (used by AI-playlist "most played" sorting).
  // Lives here, not General: it is a library-data-source question, the same
  // family as sync interval and recently-added, not an appearance/startup toggle.
  const PLAY_COUNT_SOURCES: { value: 'auto' | 'jellyfin' | 'earworm'; label: string }[] = [
    { value: 'auto', label: 'Auto (media server, then scrobble server)' },
    { value: 'jellyfin', label: 'Media server only' },
    { value: 'earworm', label: 'Scrobble server only' },
  ];
  function handlePlayCountSourceChange(value: string): void {
    if (value === 'auto' || value === 'jellyfin' || value === 'earworm') {
      setPlayCountSource(value);
    }
  }

  const syncTiming = $derived.by(() => {
    const m = lastSyncMetrics;
    if (!getIsJellyfinConnected() || !m || librarySyncResult !== 'success') return undefined;
    const parts = [`Fetch ${formatDuration(m.fetchTimeMs)}`, `DB ${formatDuration(m.dbTimeMs)}`, `${m.apiRequests} API calls`];
    if (m.staleArtists > 0 || m.staleAlbums > 0 || m.staleTracks > 0) parts.push(`${m.staleTracks} tracks removed`);
    if (m.failedFetches > 0) parts.push(`${m.failedFetches} albums failed`);
    return parts.join(' · ');
  });

  // Fires the sync; the button's spinner, the result banner and the metrics
  // below all update off the shared syncStatus store's library-sync-*
  // events, not this function's return value — so they update the same way
  // whether this click, the toolbar button, or the scheduler started it.
  async function handleSyncLibrary(): Promise<void> {
    if (isSyncingLibrary) return;
    try {
      await syncLibrary();
    } catch (e) {
      console.error('Library sync failed:', e);
    }
  }
</script>

<svelte:window onfocus={loadLastSync} />

<SettingsGroup title="Sync">
  <SettingsRow
    label="Sync now"
    description={!getIsJellyfinConnected()
      ? 'Connect a Jellyfin server first'
      : librarySyncResult === 'success' && lastSyncMetrics
        ? `Synced ${lastSyncMetrics.artistCount} artists, ${lastSyncMetrics.albumCount} albums, ${lastSyncMetrics.trackCount} tracks in ${formatDuration(lastSyncMetrics.durationMs)}`
        : librarySyncResult === 'success'
          ? 'Library synced'
          : librarySyncResult === 'skipped'
            ? 'A sync is already in progress'
            : librarySyncResult === 'error'
              ? 'Sync failed'
              : undefined}
  >
    {#if (librarySyncResult === 'success' || librarySyncResult === 'error') && getIsJellyfinConnected()}
      <StatusBadge
        status={librarySyncResult === 'success' ? 'success' : 'error'}
        label={librarySyncResult === 'success' ? 'Synced' : 'Failed'}
      />
    {/if}
    <Button variant="outline" size="sm" onclick={handleSyncLibrary} disabled={isSyncingLibrary || !getIsJellyfinConnected()}>
      {#if isSyncingLibrary}<Spinner size={14} /> Syncing...{:else}Sync Now{/if}
    </Button>
  </SettingsRow>

  <SettingsRow label="Auto-sync" controlId="auto-sync">
    <CompactSelect
      id="auto-sync"
      value={String(librarySyncInterval)}
      options={syncIntervalOptions}
      placeholder="Manual only"
      onchange={(value) => setLibrarySyncInterval(parseInt(value, 10))}
    />
  </SettingsRow>

  <SettingsRow label="Last synced" description={syncTiming}>
    <span class="text-muted-foreground text-xs tabular-nums">{formatLastSync(lastLibrarySync)}</span>
  </SettingsRow>
</SettingsGroup>

<SettingsGroup title="Library options">
  <SettingsRow label="Recently added period" controlId="recently-added-days">
    <CompactSelect
      id="recently-added-days"
      value={String(recentlyAddedDays)}
      options={recentlyAddedDaysOptions}
      placeholder="30 days"
      onchange={(value) => setRecentlyAddedDays(parseInt(value, 10))}
    />
  </SettingsRow>

  <SettingsRow label="Play count source" description={'Used for "most played", e.g. by AI playlists'} controlId="play-count-source">
    <CompactSelect
      id="play-count-source"
      value={getPreferences().playCountSource}
      options={PLAY_COUNT_SOURCES}
      placeholder="Auto"
      onchange={handlePlayCountSourceChange}
    />
  </SettingsRow>
</SettingsGroup>
