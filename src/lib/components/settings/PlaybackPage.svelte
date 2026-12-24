<script lang="ts">
  import { toast } from 'svelte-sonner';
  import { Switch } from '@poodle64/ui/switch';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import RangeControl from './RangeControl.svelte';
  import EqualizerSection from './EqualizerSection.svelte';
  import { getPreferences, setFadeSettings } from '#lib/stores/preferences.svelte.js';

  const MIN_FADE_MS = 100;
  const MAX_FADE_MS = 1000;
  const FADE_STEP = 50;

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
</script>

<SettingsGroup title="Fading">
  <SettingsRow label="Fade on pause" description="Also on resume" controlId="fade">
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

<EqualizerSection />
