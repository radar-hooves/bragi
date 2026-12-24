<script lang="ts">
  import { Button } from '@poodle64/ui/button';
  import { Progress } from '@poodle64/ui/progress';
  import { Switch } from '@poodle64/ui/switch';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import CompactSelect from './CompactSelect.svelte';
  import { formatBytes } from './formatBytes.js';
  import {
    getCacheSettings,
    setCacheSettings,
    clearCache,
    getDeveloperInfo,
    getKeepLibraryOffline,
    setKeepLibraryOffline,
  } from '#lib/services/tauri.js';
  import { getPreferences, setDownloadFormat, setDownloadBitrate } from '#lib/stores/preferences.svelte.js';
  import { Spinner } from '#lib/components/common/index.js';
  import { onMount } from 'svelte';
  import { toast } from 'svelte-sonner';
  import type { CacheSettings, KeepLibraryOffline } from '#lib/types/tauri.js';

  type DownloadFormat = 'original' | 'flac' | 'mp3' | 'aac' | 'opus';

  let cacheSettings = $state<CacheSettings | null>(null);
  let cacheDir = $state<string | null>(null);
  let keepOffline = $state<KeepLibraryOffline | null>(null);
  let isClearingCache = $state(false);
  let showClearConfirm = $state(false);
  let cacheSizeLimit = $state<number>(5 * 1024 * 1024 * 1024); // 5GB default
  const downloadFormat = $derived(getPreferences().downloadFormat);
  const downloadBitrate = $derived(getPreferences().downloadBitrate);

  const cacheSizeLimitOptions = [1, 2, 5, 10, 20, 50]
    .map((gb) => ({ value: String(gb * 1024 * 1024 * 1024), label: `${gb} GB` }))
    .concat({ value: '0', label: 'Unlimited' });

  const downloadFormatOptions: { value: DownloadFormat; label: string }[] = [
    { value: 'original', label: 'Original (no transcode)' },
    { value: 'flac', label: 'FLAC (lossless)' },
    { value: 'mp3', label: 'MP3' },
    { value: 'aac', label: 'AAC' },
    { value: 'opus', label: 'Opus' },
  ];

  const downloadBitrateOptions = [128, 192, 256, 320].map((kbps) => ({ value: String(kbps), label: `${kbps} kbps` }));

  const lossyFormats: DownloadFormat[] = ['mp3', 'aac', 'opus'];

  async function load(): Promise<void> {
    try {
      const [cache, info, keep] = await Promise.all([
        getCacheSettings(),
        getDeveloperInfo(),
        getKeepLibraryOffline(),
      ]);
      cacheSettings = cache;
      keepOffline = keep;
      cacheSizeLimit = cache.maxSizeBytes;
      cacheDir = info.cacheDir;
    } catch (e) {
      console.error('Failed to load cache settings:', e);
    }
  }

  onMount(load);

  const usagePercent = $derived(
    cacheSettings && cacheSettings.maxSizeBytes > 0
      ? Math.min(100, (cacheSettings.currentSizeBytes / cacheSettings.maxSizeBytes) * 100)
      : 0
  );

  async function handleKeepOfflineChange(enabled: boolean): Promise<void> {
    try {
      await setKeepLibraryOffline(enabled);
    } catch (e) {
      toast.error('Could not keep the library offline', {
        description: e instanceof Error ? e.message : String(e),
      });
    }
    keepOffline = await getKeepLibraryOffline();
  }

  const keepOfflineDescription = $derived(
    keepOffline
      ? `Every track, on unmetered networks. ${formatBytes(keepOffline.neededBytes)} to download, ${formatBytes(keepOffline.freeBytes)} free.`
      : 'Loading...'
  );

  function handleCacheSizeLimitChange(value: string): void {
    const newLimit = parseInt(value, 10);
    cacheSizeLimit = newLimit;
    setCacheSettings(newLimit).catch((e) => {
      console.error('Failed to save cache size limit:', e);
      toast.error('Could not save the cache size limit', {
        description: e instanceof Error ? e.message : String(e),
      });
    });
  }

  async function handleClearCache(): Promise<void> {
    isClearingCache = true;
    try {
      await clearCache();
      const cache = await getCacheSettings();
      cacheSettings = cache;
      showClearConfirm = false;
    } catch (e) {
      console.error('Failed to clear cache:', e);
      toast.error('Could not clear the download cache', {
        description: e instanceof Error ? e.message : String(e),
      });
    } finally {
      isClearingCache = false;
    }
  }
</script>

<svelte:window onfocus={load} />

<SettingsGroup title="Downloads">
  <SettingsRow
    label="Cache usage"
    description={cacheSettings ? `${cacheSettings.cachedTrackCount} tracks downloaded` : 'Loading...'}
  >
    <span class="text-muted-foreground text-xs tabular-nums">
      {cacheSettings ? formatBytes(cacheSettings.currentSizeBytes) : '…'}
      {#if cacheSettings && cacheSettings.maxSizeBytes > 0}
        / {formatBytes(cacheSettings.maxSizeBytes)}
      {/if}
    </span>
    {#if cacheSettings && cacheSettings.maxSizeBytes > 0}
      <Progress class="w-40" value={usagePercent} aria-label="Cache usage" />
    {/if}
  </SettingsRow>

  <SettingsRow label="Keep whole library offline" description={keepOfflineDescription} controlId="keep-library-offline">
    <Switch
      id="keep-library-offline"
      checked={keepOffline?.enabled ?? false}
      disabled={!keepOffline}
      onCheckedChange={handleKeepOfflineChange}
    />
  </SettingsRow>

  <SettingsRow label="Maximum cache size" description="New downloads stop here, unless keeping the whole library" controlId="cache-limit">
    <CompactSelect
      id="cache-limit"
      value={String(cacheSizeLimit)}
      options={cacheSizeLimitOptions}
      placeholder="5 GB"
      onchange={handleCacheSizeLimitChange}
    />
  </SettingsRow>

  <SettingsRow label="Download format" description="The server transcodes all but Original; new downloads only" controlId="download-format">
    <CompactSelect
      id="download-format"
      value={downloadFormat}
      options={downloadFormatOptions}
      onchange={(value) => setDownloadFormat(value as DownloadFormat)}
    />
  </SettingsRow>

  {#if lossyFormats.includes(downloadFormat)}
    <SettingsRow label="Download bitrate" controlId="download-bitrate">
      <CompactSelect
        id="download-bitrate"
        value={String(downloadBitrate)}
        options={downloadBitrateOptions}
        placeholder="256 kbps"
        onchange={(value) => setDownloadBitrate(parseInt(value, 10))}
      />
    </SettingsRow>
  {/if}

  <SettingsRow label="Cache location">
    <span class="text-muted-foreground font-mono text-xs break-all">{cacheDir ?? '…'}</span>
  </SettingsRow>

  <SettingsRow label="Clear cache" description="Removes all downloaded tracks">
    {#if showClearConfirm}
      <Button variant="destructive" size="sm" onclick={handleClearCache} disabled={isClearingCache}>
        {#if isClearingCache}<Spinner size={14} />{/if}
        Confirm
      </Button>
      <Button variant="outline" size="sm" onclick={() => (showClearConfirm = false)} disabled={isClearingCache}>
        Cancel
      </Button>
    {:else}
      <Button
        variant="outline"
        size="sm"
        onclick={() => (showClearConfirm = true)}
        disabled={!cacheSettings || cacheSettings.currentSizeBytes === 0}
      >
        Clear
      </Button>
    {/if}
  </SettingsRow>
</SettingsGroup>
