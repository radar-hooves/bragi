<script lang="ts">
  // A slider with its value read-out, for a SettingsRow control. The package
  // ships no slider; this stays local until it does.
  interface Props {
    id?: string;
    min: number;
    max: number;
    step: number;
    value: number;
    display: string;
    onchange: (value: number) => void;
  }

  let { id, min, max, step, value, display, onchange }: Props = $props();
</script>

<input
  {id}
  type="range"
  {min}
  {max}
  {step}
  {value}
  oninput={(e) => onchange(parseFloat(e.currentTarget.value))}
  class="range-slider w-40"
  style:--progress="{((value - min) / (max - min)) * 100}%"
/>
<span class="text-muted-foreground min-w-14 text-right text-xs tabular-nums">{display}</span>
