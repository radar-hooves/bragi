<script lang="ts">
  import { onMount } from 'svelte';
  import { toast } from 'svelte-sonner';
  import { Switch } from '@poodle64/ui/switch';
  import { Button } from '@poodle64/ui/button';
  import { Segmented } from '@poodle64/ui/segmented';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import { getUpdaterState, checkForUpdate, downloadAndInstall } from '@poodle64/ui/updater';
  import AdvancedPage from './AdvancedPage.svelte';
  import CompactSelect from './CompactSelect.svelte';
  import {
    getUiState,
    setStatusBarVisible,
    setTitleBarVisible,
    setThemeMode,
    setAccentColour,
    setUiZoomLevel,
    ACCENT_COLOURS,
    UI_ZOOM_LEVELS,
    type AccentColour,
    type ThemeMode,
  } from '#lib/stores/ui.svelte.js';
  import {
    getPreferences,
    setSongNotificationsEnabled,
    setStartupLaunchOnLogin,
    setStartMinimised,
    setCloseToTray,
    setMinimiseToTray,
  } from '#lib/stores/preferences.svelte.js';
  import { getAppInfo, sendTestNotification } from '#lib/services/tauri.js';

  const isLinux = navigator.userAgent.toLowerCase().includes('linux');
  // On macOS the red close button always keeps the app in the tray (so the
  // tray's Show/Quit never dies); the "Close to tray" toggle has no effect
  // there, so it shows the fixed behaviour instead. Minimise-to-tray still
  // applies on macOS.
  const isMac = navigator.userAgent.toLowerCase().includes('mac');

  const themeModes: { value: ThemeMode; label: string }[] = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];
  const accentColours = Object.keys(ACCENT_COLOURS) as AccentColour[];
  const capitalise = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

  const updater = getUpdaterState();
  const updateBusy = $derived(updater.state === 'checking' || updater.state === 'downloading');
  const updateStatus = $derived.by(() => {
    switch (updater.state) {
      case 'checking':
        return 'Checking…';
      case 'available':
        return `${updater.updateVersion} available`;
      case 'downloading':
        return `Downloading ${updater.updateVersion}…`;
      case 'up-to-date':
        return 'Up to date';
      case 'error':
        return 'Check failed';
      default:
        return 'Not checked';
    }
  });

  let version = $state('');

  onMount(async () => {
    try {
      version = (await getAppInfo()).version;
    } catch (e) {
      console.error('Failed to load app info:', e);
    }
  });

  function handleLaunchOnLogin(checked: boolean): void {
    setStartupLaunchOnLogin(checked).catch((e) => {
      toast.error(checked ? 'Could not enable launch on login' : 'Could not disable launch on login', {
        description: e instanceof Error ? e.message : String(e),
      });
    });
  }

  async function handleTestNotification(): Promise<void> {
    try {
      await sendTestNotification();
    } catch (e) {
      console.error('Failed to send test notification:', e);
    }
  }
</script>

<SettingsGroup title="Appearance">
  <SettingsRow label="Appearance">
    <Segmented
      size="sm"
      label="Appearance"
      options={themeModes}
      bind:value={() => getUiState().themeMode, (mode) => setThemeMode(mode)}
    />
  </SettingsRow>

  <SettingsRow label="Accent colour">
    {#each accentColours as colour (colour)}
      <button
        type="button"
        class="size-5 cursor-pointer rounded-full bg-(--swatch-colour) {getUiState().accentColour === colour
          ? 'ring-foreground ring-offset-card ring-2 ring-offset-2'
          : ''}"
        style:--swatch-colour={ACCENT_COLOURS[colour].primary}
        onclick={() => setAccentColour(colour)}
        aria-label={capitalise(colour)}
        aria-pressed={getUiState().accentColour === colour}
        title={capitalise(colour)}
      ></button>
    {/each}
  </SettingsRow>

  <SettingsRow label="UI scale" description="Applies to the player" controlId="ui-scale">
    <CompactSelect
      id="ui-scale"
      value={String(getUiState().uiZoomLevel)}
      options={UI_ZOOM_LEVELS.map((level) => ({ value: String(level), label: `${level}%` }))}
      onchange={(value) => setUiZoomLevel(parseInt(value, 10))}
    />
  </SettingsRow>

  <SettingsRow label="Show status bar" description="Under library views" controlId="status-bar">
    <Switch id="status-bar" checked={getUiState().statusBarVisible} onCheckedChange={setStatusBarVisible} />
  </SettingsRow>

  {#if isLinux}
    <SettingsRow label="Window decorations" description="Turn off for tiling window managers" controlId="window-decorations">
      <Switch id="window-decorations" checked={getUiState().titleBarVisible} onCheckedChange={setTitleBarVisible} />
    </SettingsRow>
  {/if}
</SettingsGroup>

<SettingsGroup title="Startup">
  <SettingsRow label="Launch at login" controlId="launch-on-login">
    <Switch id="launch-on-login" checked={getPreferences().startupLaunchOnLogin} onCheckedChange={handleLaunchOnLogin} />
  </SettingsRow>

  <SettingsRow label="Start minimised" description="Opens hidden in the tray" controlId="start-minimised">
    <Switch id="start-minimised" checked={getPreferences().startMinimised} onCheckedChange={setStartMinimised} />
  </SettingsRow>

  {#if isMac}
    <SettingsRow label="Close to tray" description="⌘Q or the tray's Quit exits">
      <span class="text-muted-foreground text-xs">Always</span>
    </SettingsRow>
  {:else}
    <SettingsRow label="Close to tray" description="Closing the window keeps Bragi running" controlId="close-to-tray">
      <Switch id="close-to-tray" checked={getPreferences().closeToTray} onCheckedChange={setCloseToTray} />
    </SettingsRow>
  {/if}

  <SettingsRow label="Minimise to tray" controlId="minimise-to-tray">
    <Switch id="minimise-to-tray" checked={getPreferences().minimiseToTray} onCheckedChange={setMinimiseToTray} />
  </SettingsRow>
</SettingsGroup>

<SettingsGroup title="Notifications">
  <SettingsRow label="Song changes" description="While Bragi is in the background" controlId="song-notifications">
    <Switch
      id="song-notifications"
      checked={getPreferences().songNotificationsEnabled}
      onCheckedChange={setSongNotificationsEnabled}
    />
  </SettingsRow>

  <SettingsRow label="Test notifications">
    <Button variant="outline" size="sm" onclick={handleTestNotification}>Test</Button>
  </SettingsRow>
</SettingsGroup>

<SettingsGroup title="Updates">
  <SettingsRow
    label="Bragi {version}"
    description={updater.state === 'error' && updater.error ? updater.error : 'Checks at start and every six hours'}
    class="[&_p]:break-words"
  >
    <span class="text-muted-foreground text-xs" role="status">{updateStatus}</span>
    <Button
      variant="outline"
      size="sm"
      href="https://github.com/radar-hooves/bragi/releases"
      target="_blank"
      rel="noopener noreferrer"
    >
      Release notes
    </Button>
    {#if updater.state === 'available'}
      <Button size="sm" onclick={() => void downloadAndInstall()}>Install and restart</Button>
    {:else}
      <Button variant="outline" size="sm" onclick={() => void checkForUpdate()} disabled={updateBusy}>
        Check now
      </Button>
    {/if}
  </SettingsRow>
</SettingsGroup>

<AdvancedPage />
