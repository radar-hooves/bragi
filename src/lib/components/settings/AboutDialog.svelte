<script lang="ts">
  import * as Dialog from '@poodle64/ui/dialog';
  import { About } from '@poodle64/ui/about';
  import { getAppInfo, getCacheStats } from '#lib/services/tauri.js';
  import type { AppInfo, CacheStats } from '#lib/types/tauri.js';

  let { open = $bindable(false) }: { open?: boolean } = $props();

  let appInfo = $state<AppInfo | null>(null);
  let cacheStats = $state<CacheStats | null>(null);

  const links = [
    { label: 'GitHub', href: 'https://github.com/radar-hooves/bragi' },
    { label: 'MIT licence', href: 'https://github.com/radar-hooves/bragi/blob/main/LICENSE' },
    { label: 'Releases', href: 'https://github.com/radar-hooves/bragi/releases' },
  ];

  const diagnostics = $derived<Record<string, string>>({
    'Tauri version': appInfo?.tauriVersion ?? '…',
    Platform: appInfo ? `${appInfo.platform} ${appInfo.arch}` : '…',
    'Data directory': appInfo?.dataDir ?? '…',
    Tracks: cacheStats?.trackCount.toLocaleString() ?? '…',
    Albums: cacheStats?.albumCount.toLocaleString() ?? '…',
    Artists: cacheStats?.artistCount.toLocaleString() ?? '…',
  });

  async function load(): Promise<void> {
    try {
      [appInfo, cacheStats] = await Promise.all([getAppInfo(), getCacheStats()]);
    } catch (e) {
      console.error('Failed to load app info:', e);
    }
  }

  $effect(() => {
    if (open) void load();
  });
</script>

<svelte:window onfocus={() => open && load()} />

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[90vh] overflow-y-auto">
    <Dialog.Header>
      <Dialog.Title class="sr-only">About Bragi</Dialog.Title>
    </Dialog.Header>
    <About name="Bragi" version={appInfo?.version ?? '…'} description="Desktop music player" {links} {diagnostics}>
      {#snippet brand()}
        <div class="flex items-center gap-3">
          <img src="/icon.png" alt="The Tónlist rune" class="size-14 flex-none object-contain" />
          <p class="text-muted-foreground text-xs">
            The <strong>Tónlist</strong> rune, Icelandic for &ldquo;music&rdquo;, for Bragi, the Norse god of poetry and song.
          </p>
        </div>
      {/snippet}
    </About>
  </Dialog.Content>
</Dialog.Root>
