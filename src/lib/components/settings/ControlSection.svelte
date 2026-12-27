<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { Switch } from '@poodle64/ui/switch';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import Notice from './Notice.svelte';

  // The MCP server and its switch are tauri-plugin-mcp-server's: it keeps the
  // setting, and a change that fails answers with `error` rather than rejecting.
  interface ServerStatus {
    enabled: boolean;
    clientFile: string | null;
    error: string | null;
  }

  let status = $state<ServerStatus | null>(null);
  let failed = $state<string | null>(null);

  async function ask(command: string, args?: Record<string, unknown>): Promise<void> {
    failed = null;
    try {
      status = await invoke<ServerStatus>(`plugin:mcp-server|${command}`, args);
    } catch (e) {
      failed = String(e);
    }
  }

  onMount(() => void ask('status'));
</script>

<SettingsGroup title="Agent control">
  <SettingsRow label="MCP server" description="An agent on this computer can play, search and edit playlists" controlId="mcp-server">
    <Switch id="mcp-server" checked={status?.enabled ?? false} onCheckedChange={(enabled: boolean) => ask('set_enabled', { enabled })} />
  </SettingsRow>

  {#if status?.enabled && status.clientFile}
    <SettingsRow label="Connection file" description="Your agent reads the address and token from it">
      <span class="text-muted-foreground min-w-0 text-xs break-all select-text">{status.clientFile}</span>
    </SettingsRow>
  {/if}

  {#if failed ?? status?.error}
    <Notice variant="destructive">{failed ?? status?.error}</Notice>
  {/if}
</SettingsGroup>
