<script lang="ts">
  import '../app.css';
  import '#lib/styles/tokens.css';
  import { ModeWatcher, setMode } from 'mode-watcher';
  import { Toaster } from '@poodle64/ui/sonner';
  import { onMount, type Snippet } from 'svelte';

  let { children }: { children: Snippet } = $props();

  onMount(() => {
    const isLinux = navigator.userAgent.toLowerCase().includes('linux');
    document.documentElement.setAttribute('data-platform', isLinux ? 'linux' : 'macos');
    // The window's own theme decides light or dark; Rust and the Settings window set it.
    setMode('system');
  });
</script>

<ModeWatcher defaultMode="system" />
{@render children()}
<Toaster />
