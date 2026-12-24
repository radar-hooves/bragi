<script lang="ts">
  import { onMount } from 'svelte';
  import { toast } from 'svelte-sonner';
  import { Switch } from '@poodle64/ui/switch';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import CompactSelect from './CompactSelect.svelte';
  import RangeControl from './RangeControl.svelte';
  import EqualizerSection from './EqualizerSection.svelte';
  import {
    getPreferences,
    setCrossfadeDuration,
    setGaplessPlayback,
    setReplayGainMode,
    setReplayGainPreamp,
    setFadeSettings,
  } from '#lib/stores/preferences.svelte.js';

  const MIN_CROSSFADE = 0;
  const MAX_CROSSFADE = 12;
  const DEFAULT_CROSSFADE = 3;
  const MIN_FADE_MS = 100;
  const MAX_FADE_MS = 1000;
  const FADE_STEP = 50;
  const MIN_PREAMP = -12;
  const MAX_PREAMP = 12;

  // crossfadeDuration is stored as ms; the UI shows an on/off switch plus a
  // seconds slider that only appears once enabled. Toggling on picks the last
  // duration used (or the 3s default), toggling off stores 0.
  let lastCrossfadeSeconds = $state(DEFAULT_CROSSFADE);
  const crossfadeEnabled = $derived(getPreferences().crossfadeDuration > 0);
  const crossfadeDurationSeconds = $derived(
    crossfadeEnabled ? Math.round(getPreferences().crossfadeDuration / 1000) : lastCrossfadeSeconds
  );

  onMount(() => {
    if (getPreferences().crossfadeDuration > 0) {
      lastCrossfadeSeconds = Math.round(getPreferences().crossfadeDuration / 1000);
    }
  });

  function handleCrossfadeToggle(enabled: boolean): void {
    setCrossfadeDuration(enabled ? lastCrossfadeSeconds * 1000 : 0);
  }

  function handleCrossfadeDurationChange(seconds: number): void {
    lastCrossfadeSeconds = seconds;
    setCrossfadeDuration(seconds * 1000);
  }

  function handleFadeToggle(enabled: boolean): void {
    setFadeSettings(enabled, getPreferences().fadeDurationMs).catch((e) => {
      toast.error('Could not update fade on pause', {
        description: e instanceof Error ? e.message : String(e),
      });
    });
  }

  function handleFadeDurationChange(durationMs: number): void {
    setFadeSettings(getPreferences().fadeEnabled, durationMs).catch((e) => {
      toast.error('Could not update fade duration', {
        description: e instanceof Error ? e.message : String(e),
      });
    });
  }

  function handleReplayGainModeChange(value: string): void {
    setReplayGainMode(value as 'off' | 'track' | 'album');
  }

  const normalisationModes = [
    { value: 'off', label: 'Off' },
    { value: 'track', label: 'Track' },
    { value: 'album', label: 'Album' },
  ];
</script>

<SettingsGroup title="Transitions">
  <SettingsRow label="Crossfade" controlId="crossfade">
    <Switch id="crossfade" checked={crossfadeEnabled} onCheckedChange={handleCrossfadeToggle} />
  </SettingsRow>

  {#if crossfadeEnabled}
    <SettingsRow label="Crossfade duration" controlId="crossfade-duration">
      <RangeControl
        id="crossfade-duration"
        min={MIN_CROSSFADE}
        max={MAX_CROSSFADE}
        step={1}
        value={crossfadeDurationSeconds}
        display="{crossfadeDurationSeconds}s"
        onchange={handleCrossfadeDurationChange}
      />
    </SettingsRow>
  {/if}

  <SettingsRow label="Gapless playback" description="No silence between tracks" controlId="gapless">
    <Switch id="gapless" checked={getPreferences().gaplessPlayback} onCheckedChange={setGaplessPlayback} />
  </SettingsRow>

  <SettingsRow label="Fade on pause" description="Also on stop and resume" controlId="fade">
    <Switch id="fade" checked={getPreferences().fadeEnabled} onCheckedChange={handleFadeToggle} />
  </SettingsRow>

  {#if getPreferences().fadeEnabled}
    <SettingsRow label="Fade duration" controlId="fade-duration">
      <RangeControl
        id="fade-duration"
        min={MIN_FADE_MS}
        max={MAX_FADE_MS}
        step={FADE_STEP}
        value={getPreferences().fadeDurationMs}
        display="{getPreferences().fadeDurationMs} ms"
        onchange={handleFadeDurationChange}
      />
    </SettingsRow>
  {/if}
</SettingsGroup>

<SettingsGroup title="Volume">
  <SettingsRow
    label="Volume normalisation"
    description={getPreferences().replayGainMode === 'track'
      ? 'Every track at the same loudness'
      : getPreferences().replayGainMode === 'album'
        ? 'Tracks keep their loudness within an album'
        : undefined}
    controlId="normalisation-mode"
  >
    <CompactSelect
      id="normalisation-mode"
      value={getPreferences().replayGainMode}
      options={normalisationModes}
      onchange={handleReplayGainModeChange}
    />
  </SettingsRow>

  {#if getPreferences().replayGainMode !== 'off'}
    <SettingsRow label="Preamp" controlId="preamp">
      <RangeControl
        id="preamp"
        min={MIN_PREAMP}
        max={MAX_PREAMP}
        step={1}
        value={getPreferences().replayGainPreamp}
        display="{getPreferences().replayGainPreamp > 0 ? '+' : ''}{getPreferences().replayGainPreamp} dB"
        onchange={setReplayGainPreamp}
      />
    </SettingsRow>
  {/if}
</SettingsGroup>

<EqualizerSection />
