<script lang="ts">
  /**
   * The Settings window: its own webview with its own copy of every store. It
   * boots only what its tabs read; the player's listeners and side effects
   * stay in the main window.
   */
  import { onMount } from 'svelte';
  import SettingsIcon from '@lucide/svelte/icons/settings';
  import Play from '@lucide/svelte/icons/play';
  import Library from '@lucide/svelte/icons/library';
  import Download from '@lucide/svelte/icons/download';
  import Plug from '@lucide/svelte/icons/plug';
  import Info from '@lucide/svelte/icons/info';
  import { Button } from '@poodle64/ui/button';
  import { SettingsWindow, type SettingsTab } from '@poodle64/ui/settings-window';
  import WindowControls from '#lib/components/layout/WindowControls.svelte';
  import { setupSettingsListeners, cleanupEventListeners } from '#lib/services/events.js';
  import { getUiState, loadUIState } from '#lib/stores/ui.svelte.js';
  import { loadPreferences } from '#lib/stores/preferences.svelte.js';
  import { initJellyfinState, refreshJellyfinStatus } from '#lib/stores/jellyfin.svelte.js';
  import { initScrobbleState, refreshServiceStatus, refreshSyncStatus } from '#lib/stores/scrobble.svelte.js';
  import AboutDialog from './AboutDialog.svelte';
  import GeneralPage from './GeneralPage.svelte';
  import PlaybackPage from './PlaybackPage.svelte';
  import LibraryPage from './LibraryPage.svelte';
  import DownloadsPage from './DownloadsPage.svelte';
  import ServicesPage from './ServicesPage.svelte';

  const tabs: SettingsTab[] = [
    { id: 'general', label: 'General', icon: SettingsIcon, content: GeneralPage },
    { id: 'playback', label: 'Playback', icon: Play, content: PlaybackPage },
    { id: 'library', label: 'Library', icon: Library, content: LibraryPage },
    { id: 'downloads', label: 'Downloads', icon: Download, content: DownloadsPage },
    { id: 'services', label: 'Services', icon: Plug, content: ServicesPage },
  ];

  const isLinux = navigator.userAgent.toLowerCase().includes('linux');
  let ready = $state(false);
  let showAbout = $state(false);

  // The window is hidden, not destroyed, on close: mounts do not re-run.
  function refreshStatus(): void {
    void Promise.all([refreshJellyfinStatus(), refreshServiceStatus(), refreshSyncStatus()]);
  }

  onMount(() => {
    void (async () => {
      try {
        await setupSettingsListeners();
        // Not awaited: it asks the scrobble server whether it is reachable, and
        // the window must open offline.
        void initScrobbleState();
        await Promise.all([loadUIState(), loadPreferences(), initJellyfinState()]);
      } catch (error) {
        console.error('Settings failed to start:', error);
      }
      ready = true;
    })();
    window.addEventListener('focus', refreshStatus);
    return () => {
      window.removeEventListener('focus', refreshStatus);
      cleanupEventListeners();
    };
  });
</script>

{#snippet actions()}
  <Button variant="ghost" size="icon-sm" onclick={() => (showAbout = true)} aria-label="About Bragi" title="About Bragi">
    <Info />
  </Button>
  {#if isLinux && !getUiState().titleBarVisible}
    <WindowControls />
  {/if}
{/snippet}

{#if ready}
  <SettingsWindow {tabs} {actions} />
{/if}

<AboutDialog bind:open={showAbout} />

<style>
  /* The package's Settings window is sized in rem for a 16px root; the player's is 13px.
     Body too: menus, dialogs and toasts are portalled to it. */
  :global(html:has([data-slot='settings-window'])),
  :global(html:has([data-slot='settings-window']) body) {
    font-size: 100%;
    letter-spacing: normal;
  }
</style>
