<script lang="ts">
  import { onMount } from 'svelte';
  import { Switch } from '@poodle64/ui/switch';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import RangeControl from './RangeControl.svelte';
  import ScrobbleConnection from './ScrobbleConnection.svelte';
  import AiPlaylistsSection from './AiPlaylistsSection.svelte';
  import ControlSection from './ControlSection.svelte';
  import {
    getPreferences,
    setScrobbleEnabled,
    setScrobbleThreshold,
  } from '#lib/stores/preferences.svelte.js';
  import { getScrobbleState, refreshSyncStatus } from '#lib/stores/scrobble.svelte.js';

  const MIN_SCROBBLE_THRESHOLD = 25;
  const MAX_SCROBBLE_THRESHOLD = 90;

  onMount(() => {
    void refreshSyncStatus();
  });
</script>

<SettingsGroup title="Scrobbling">
  <SettingsRow label="Enable scrobbling" description="Submits your listening history to connected services" controlId="scrobble-enabled">
    <Switch id="scrobble-enabled" checked={getPreferences().scrobbleEnabled} onCheckedChange={setScrobbleEnabled} />
  </SettingsRow>

  {#if getPreferences().scrobbleEnabled}
    <SettingsRow label="Scrobble threshold" description="Or 4 minutes played, whichever comes first" controlId="scrobble-threshold">
      <RangeControl
        id="scrobble-threshold"
        min={MIN_SCROBBLE_THRESHOLD}
        max={MAX_SCROBBLE_THRESHOLD}
        step={5}
        value={getPreferences().scrobbleThreshold}
        display="{getPreferences().scrobbleThreshold}%"
        onchange={setScrobbleThreshold}
      />
    </SettingsRow>

    <SettingsRow label="Offline queue" description="Held on this device until it can sync">
      <span class="text-muted-foreground text-xs tabular-nums">
        {#if getScrobbleState().syncStatus.pendingCount > 0}
          {getScrobbleState().syncStatus.pendingCount} pending
        {:else}
          No pending scrobbles
        {/if}
      </span>
    </SettingsRow>
  {/if}
</SettingsGroup>

<ScrobbleConnection />

<AiPlaylistsSection />

<ControlSection />
