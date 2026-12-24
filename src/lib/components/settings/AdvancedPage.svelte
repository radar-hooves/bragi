<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { onMount } from 'svelte';
  import { toast } from 'svelte-sonner';
  import { Button } from '@poodle64/ui/button';
  import { StatusBadge } from '@poodle64/ui/status-badge';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import TelemetryConnection from './TelemetryConnection.svelte';
  import { formatBytes } from './formatBytes.js';
  import { formatTimestampSecs } from '#lib/utils/formatTimestamp.js';
  import {
    getDeveloperInfo,
    getAppInfo,
    openDataDirectory,
    openCacheDirectory,
    getPendingSyncOperations,
    clearFailedSyncOperations,
  } from '#lib/services/tauri.js';
  import type { DeveloperInfo, QueuedOperation } from '#lib/types/tauri.js';

  const isMac = navigator.userAgent.toLowerCase().includes('mac');
  const mod = isMac ? '⌘' : 'Ctrl';

  const shortcuts: { keys: string[]; action: string }[] = [
    { keys: ['Media Play/Pause'], action: 'Play or pause' },
    { keys: ['Media Next Track'], action: 'Next track' },
    { keys: ['Media Previous Track'], action: 'Previous track' },
    { keys: ['Space'], action: 'Play or pause in the app' },
    { keys: [mod, 'F'], action: 'Search library' },
    { keys: [mod, 'U'], action: 'Show or hide Up Next' },
    { keys: [mod, '+'], action: 'Zoom in' },
    { keys: [mod, '−'], action: 'Zoom out' },
    { keys: [mod, '0'], action: 'Reset zoom to 100%' },
    ...(isMac ? [] : [{ keys: ['Ctrl', 'Q'], action: 'Quit' }]),
  ];
  const operationLabels: Record<string, string> = { scrobble: 'Scrobble', skip: 'Skip' };

  let open = $state(false);
  let developerInfo = $state<DeveloperInfo | null>(null);
  let dataDir = $state<string | null>(null);
  let pendingOperations = $state<QueuedOperation[]>([]);
  let clearing = $state(false);
  let refreshing = $state(false);

  // An operation is failed after 5 attempts.
  const failedCount = $derived(pendingOperations.filter((op) => op.attempts >= 5).length);

  onMount(loadData);

  async function loadData(): Promise<void> {
    try {
      const [info, app, operations] = await Promise.all([
        getDeveloperInfo(),
        getAppInfo(),
        getPendingSyncOperations(),
      ]);
      developerInfo = info;
      dataDir = app.dataDir;
      pendingOperations = operations;
    } catch (e) {
      console.error('Failed to load developer info:', e);
    }
  }

  async function handleRefresh(): Promise<void> {
    refreshing = true;
    await loadData();
    refreshing = false;
  }

  async function openFolder(openIt: () => Promise<void>, failure: string): Promise<void> {
    try {
      await openIt();
    } catch (e) {
      console.error(failure, e);
      toast.error(failure, { description: e instanceof Error ? e.message : String(e) });
    }
  }

  async function handleClearFailed(): Promise<void> {
    clearing = true;
    try {
      if ((await clearFailedSyncOperations()) > 0) await loadData();
    } catch (e) {
      console.error('Failed to clear failed operations:', e);
      toast.error('Could not clear the failed operations', {
        description: e instanceof Error ? e.message : String(e),
      });
    } finally {
      clearing = false;
    }
  }
</script>

<svelte:window onfocus={loadData} />

<SettingsGroup>
  <button
    type="button"
    class="focus-visible:ring-ring flex min-h-10 w-full items-center gap-2 rounded-lg px-3.5 text-left outline-none focus-visible:ring-2"
    aria-expanded={open}
    onclick={() => (open = !open)}
  >
    <ChevronRight class="size-3.5 transition-transform {open ? 'rotate-90' : ''}" />
    <span class="flex-1 text-[0.8125rem] font-semibold">Advanced</span>
    {#if !open}
      <span class="text-muted-foreground text-xs">Telemetry, diagnostics, files, sync queue, shortcuts</span>
    {/if}
  </button>
</SettingsGroup>

{#if open}
  <TelemetryConnection />

  <SettingsGroup title="Diagnostics">
    <SettingsRow label="Debug mode">
      <StatusBadge
        status={developerInfo?.debugMode ? 'success' : 'neutral'}
        label={developerInfo?.debugMode ? 'Enabled' : 'Disabled'}
      />
    </SettingsRow>
    <SettingsRow label="Device ID">
      <span class="text-muted-foreground font-mono text-xs break-all">{developerInfo?.deviceId ?? 'Not set'}</span>
    </SettingsRow>
  </SettingsGroup>

  <SettingsGroup title="Files">
    <SettingsRow label="Data directory" description={dataDir ?? '…'} class="[&_p]:break-all">
      <Button variant="outline" size="sm" onclick={() => openFolder(openDataDirectory, 'Could not open the data folder')}>
        Open
      </Button>
    </SettingsRow>
    <SettingsRow label="Audio cache" description={developerInfo?.cacheDir ?? '…'} class="[&_p]:break-all">
      <Button variant="outline" size="sm" onclick={() => openFolder(openCacheDirectory, 'Could not open the cache folder')}>
        Open
      </Button>
    </SettingsRow>
    <SettingsRow label="Database size" description={developerInfo?.databasePath} class="[&_p]:break-all">
      <span class="text-muted-foreground text-xs tabular-nums">
        {developerInfo ? formatBytes(developerInfo.databaseSizeBytes) : '…'}
      </span>
    </SettingsRow>
  </SettingsGroup>

  <SettingsGroup title="Sync queue">
    <SettingsRow label="Pending operations" description="Waiting to sync with the server">
      <span class="text-muted-foreground text-xs tabular-nums">{pendingOperations.length}</span>
      <Button variant="outline" size="sm" onclick={handleRefresh} disabled={refreshing}>Refresh</Button>
    </SettingsRow>

    {#if failedCount > 0}
      <SettingsRow label="Failed operations" description="Out of retries">
        <Button variant="destructive" size="sm" onclick={handleClearFailed} disabled={clearing}>
          Clear {failedCount}
        </Button>
      </SettingsRow>
    {/if}

    {#each pendingOperations.slice(0, 10) as op}
      <SettingsRow
        label={operationLabels[op.operation] ?? op.operation}
        description={formatTimestampSecs(op.createdAt)}
      >
        {#if op.attempts >= 5}
          <StatusBadge status="error" label="Failed" />
        {:else if op.attempts > 0}
          <StatusBadge status="warning" label="Retry {op.attempts}" />
        {:else}
          <StatusBadge status="neutral" label="Pending" />
        {/if}
      </SettingsRow>
    {/each}
    {#if pendingOperations.length > 10}
      <p class="text-muted-foreground px-3.5 py-2 text-xs">+{pendingOperations.length - 10} more operations</p>
    {/if}
  </SettingsGroup>

  <SettingsGroup title="Keyboard shortcuts">
    {#each shortcuts as shortcut (shortcut.action)}
      <SettingsRow label={shortcut.action}>
        {#each shortcut.keys as key (key)}
          <kbd class="bg-muted border-border rounded-sm border px-1.5 font-sans text-xs">{key}</kbd>
        {/each}
      </SettingsRow>
    {/each}
  </SettingsGroup>
{/if}
