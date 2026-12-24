<script lang="ts">
  import { onMount } from 'svelte';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import CompactSelect from './CompactSelect.svelte';
  import JellyfinConnection from './JellyfinConnection.svelte';
  import SubsonicConnection from './SubsonicConnection.svelte';
  import LibrarySyncSection from './LibrarySyncSection.svelte';
  import {
    setActiveBackend,
    getActiveBackend,
    getIsJellyfinConfigured,
    getIsSubsonicConfigured,
    refreshJellyfinStatus,
  } from '#lib/stores/jellyfin.svelte.js';

  type ServerType = 'jellyfin' | 'opensubsonic';
  const SERVER_TYPES: { value: ServerType; label: string }[] = [
    { value: 'jellyfin', label: 'Jellyfin' },
    { value: 'opensubsonic', label: 'OpenSubsonic (Navidrome, Gonic, Airsonic)' },
  ];

  // Both backends can be connected at once. When both are, an active
  // toggle switches which library is shown & played; the switch is instant and
  // re-sync-free (both libraries are cached). When only one is connected it is
  // active automatically, so the toggle is hidden.
  const bothConnected = $derived(getIsJellyfinConfigured() && getIsSubsonicConfigured());
  const activeValue = $derived<ServerType>(getActiveBackend() ?? 'jellyfin');

  // Refresh per-backend status when opening Settings so the cards/toggle are
  // current (the window already inits at boot; this is a cheap resync).
  onMount(() => {
    void refreshJellyfinStatus();
  });

  async function handleActiveBackendChange(value: string): Promise<void> {
    if (value !== 'jellyfin' && value !== 'opensubsonic') return;
    if (value === getActiveBackend()) return; // no-op
    const configured = value === 'jellyfin' ? getIsJellyfinConfigured() : getIsSubsonicConfigured();
    if (!configured) return; // can't activate a backend with no stored creds
    try {
      await setActiveBackend(value);
    } catch (e) {
      console.error('Failed to switch backend:', e);
    }
  }
</script>

{#if bothConnected}
  <SettingsGroup title="Servers">
    <SettingsRow label="Active server" description="The library shown and played; switching does not re-sync" controlId="active-backend">
      <CompactSelect id="active-backend" value={activeValue} options={SERVER_TYPES} onchange={handleActiveBackendChange} />
    </SettingsRow>
  </SettingsGroup>
{/if}

<JellyfinConnection />
<SubsonicConnection />
<LibrarySyncSection />
