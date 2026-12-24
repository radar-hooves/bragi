<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Alert, AlertDescription } from '@poodle64/ui/alert';

  // A full-width message between rows: a form error or a warning about what
  // the user typed.
  let {
    variant = 'default',
    children,
  }: { variant?: 'default' | 'destructive' | 'warning'; children: Snippet } = $props();
</script>

<div class="border-border/60 border-b px-3.5 py-2 last:border-b-0">
  <Alert {variant}>
    <AlertDescription class="text-[0.8125rem]"><span>{@render children()}</span></AlertDescription>
  </Alert>
</div>
