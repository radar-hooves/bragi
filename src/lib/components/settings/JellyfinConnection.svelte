<script lang="ts">
  import { untrack } from 'svelte';
  import {
    getJellyfinState,
    loginJellyfin,
    disconnectJellyfin,
    testJellyfinConnection,
    getIsJellyfinActive,
    getIsJellyfinConfigured,
    getJellyfinBackend,
    checkQuickConnect,
    startQuickConnect,
    pollQuickConnect,
    completeQuickConnect,
    cancelQuickConnect,
    updateJellyfinForm,
    resetJellyfinForm,
    isCleartextServerUrl,
  } from '#lib/stores/jellyfin.svelte.js';
  import { Spinner } from '#lib/components/common/index.js';
  import { Input } from '@poodle64/ui/input';
  import { Button } from '@poodle64/ui/button';
  import * as Tabs from '@poodle64/ui/tabs';
  import { SettingsGroup } from '@poodle64/ui/settings-window';
  import { SettingsRow } from '@poodle64/ui/settings-row';
  import Notice from './Notice.svelte';
  import ConnectionStatusRows from './ConnectionStatusRows.svelte';

  // Non-blocking cleartext warning: the entered URL is http:// to a non-loopback
  // host. Login stays enabled (LAN parity with Subsonic).
  const showCleartextWarning = $derived(isCleartextServerUrl(getJellyfinState().form.url));
  // Persistent "unencrypted" badge for an already-connected cleartext server.
  const connectedInsecure = $derived(
    isCleartextServerUrl(getJellyfinBackend().serverUrl ?? '')
  );

  const expired = $derived(getJellyfinBackend().authExpired === true);

  // UI-only state
  let isConnectingJellyfin = $state(false);
  let isTestingJellyfin = $state(false);
  let isCheckingQuickConnect = $state(false);
  let quickConnectPolling = $state(false);
  let quickConnectPollTimer = $state<ReturnType<typeof setInterval> | null>(null);

  // Clean up polling on unmount
  $effect(() => {
    return () => {
      if (quickConnectPollTimer) {
        clearInterval(quickConnectPollTimer);
        quickConnectPollTimer = null;
      }
    };
  });

  // The prefilled address gets the same Quick Connect hint as a typed one.
  $effect(() => {
    if (expired) untrack(() => void checkQuickConnectAvailability());
  });

  // Restore polling state on mount if Quick Connect is active
  $effect(() => {
    if (getJellyfinState().quickConnectSecret && !quickConnectPolling && !quickConnectPollTimer) {
      startQuickConnectPolling();
    }
  });

  async function checkQuickConnectAvailability(): Promise<void> {
    const url = getJellyfinState().form.url.trim();
    if (!url) {
      updateJellyfinForm({ isQuickConnectAvailable: null });
      return;
    }
    isCheckingQuickConnect = true;
    updateJellyfinForm({ error: null });
    try {
      const available = await checkQuickConnect(url);
      updateJellyfinForm({ isQuickConnectAvailable: available });
    } catch (e) {
      updateJellyfinForm({
        isQuickConnectAvailable: false,
        error: e instanceof Error ? e.message : String(e),
      });
    } finally {
      isCheckingQuickConnect = false;
    }
  }

  async function handleLoginJellyfin(): Promise<void> {
    const { url, username, password } = getJellyfinState().form;
    if (!url.trim() || !username.trim() || !password.trim()) {
      updateJellyfinForm({ error: 'Please enter server URL, username, and password' });
      return;
    }
    isConnectingJellyfin = true;
    updateJellyfinForm({ error: null });
    try {
      await loginJellyfin(url.trim(), username.trim(), password.trim());
      resetJellyfinForm();
    } catch (e) {
      updateJellyfinForm({ error: e instanceof Error ? e.message : String(e) });
    } finally {
      isConnectingJellyfin = false;
    }
  }

  async function handleStartQuickConnect(): Promise<void> {
    const url = getJellyfinState().form.url.trim();
    if (!url) {
      updateJellyfinForm({ error: 'Please enter a server URL first' });
      return;
    }
    updateJellyfinForm({ error: null });
    try {
      await startQuickConnect(url);
      startQuickConnectPolling();
    } catch (e) {
      updateJellyfinForm({ error: e instanceof Error ? e.message : String(e) });
    }
  }

  function startQuickConnectPolling(): void {
    quickConnectPolling = true;
    const serverUrl = getJellyfinState().form.url.trim();

    quickConnectPollTimer = setInterval(async () => {
      const secret = getJellyfinState().quickConnectSecret;
      if (!secret) {
        stopQuickConnectPolling();
        return;
      }
      try {
        const authorised = await pollQuickConnect(serverUrl, secret);
        if (authorised) {
          stopQuickConnectPolling();
          await completeQuickConnect(serverUrl, secret);
          resetJellyfinForm();
        }
      } catch (e) {
        updateJellyfinForm({ error: e instanceof Error ? e.message : String(e) });
        stopQuickConnectPolling();
      }
    }, 2000);

    // Timeout after 5 minutes
    setTimeout(
      () => {
        if (quickConnectPolling) {
          stopQuickConnectPolling();
          updateJellyfinForm({ error: 'Quick Connect timed out. Please try again.' });
        }
      },
      5 * 60 * 1000
    );
  }

  function stopQuickConnectPolling(): void {
    quickConnectPolling = false;
    if (quickConnectPollTimer) {
      clearInterval(quickConnectPollTimer);
      quickConnectPollTimer = null;
    }
  }

  function handleCancelQuickConnect(): void {
    stopQuickConnectPolling();
    cancelQuickConnect();
    updateJellyfinForm({ error: null });
  }

  async function handleDisconnectJellyfin(): Promise<void> {
    try {
      await disconnectJellyfin();
    } catch (e) {
      updateJellyfinForm({ error: e instanceof Error ? e.message : String(e) });
    }
  }

  async function handleTestJellyfin(): Promise<void> {
    isTestingJellyfin = true;
    updateJellyfinForm({ testResult: null });
    try {
      const result = await testJellyfinConnection();
      updateJellyfinForm({ testResult: result });
    } finally {
      isTestingJellyfin = false;
    }
  }
</script>

<SettingsGroup title="Jellyfin">
  {#if getIsJellyfinConfigured() && !expired}
    <ConnectionStatusRows
      url={getJellyfinBackend().serverUrl}
      active={getIsJellyfinActive()}
      insecure={connectedInsecure}
      testing={isTestingJellyfin}
      testDisabled={!getIsJellyfinActive()}
      testResult={getJellyfinState().form.testResult}
      onTest={handleTestJellyfin}
      onDisconnect={handleDisconnectJellyfin}
    />
  {:else}
    {#if expired}
      <Notice variant="warning">Your session has expired. Sign in again.</Notice>
    {/if}
    <SettingsRow
      label="Server URL"
      description={isCheckingQuickConnect
        ? 'Checking server...'
        : getJellyfinState().form.isQuickConnectAvailable === true
          ? 'Quick Connect available'
          : getJellyfinState().form.isQuickConnectAvailable === false &&
              getJellyfinState().form.url.trim()
            ? 'Quick Connect not available: use username & password'
            : undefined}
      controlId="jellyfin-url"
    >
      <Input
        id="jellyfin-url"
        class="w-64"
        type="text"
        placeholder="jellyfin.example.com"
        value={getJellyfinState().form.url}
        oninput={(e) => updateJellyfinForm({ url: e.currentTarget.value })}
        disabled={isConnectingJellyfin || quickConnectPolling}
        onblur={checkQuickConnectAvailability}
        autocomplete="url"
        autocorrect="off"
        autocapitalize="off"
        spellcheck={false}
      />
    </SettingsRow>
    {#if showCleartextWarning}
      <Notice variant="warning">
        This server uses unencrypted <strong>http://</strong>. Your credentials and all audio would
        travel in the clear over the network. Use <strong>https://</strong> where possible.
      </Notice>
    {/if}

    <!-- The error sits outside the last row's parent, so the rule above it is ours. -->
    <Tabs.Root
      class="gap-0 {getJellyfinState().form.error ? 'border-border/60 border-b' : ''}"
      value={getJellyfinState().form.authTab}
      onValueChange={(v) => updateJellyfinForm({ authTab: v as 'quick-connect' | 'password', error: null })}
    >
      <SettingsRow label="Sign-in method">
        <Tabs.List>
          <Tabs.Trigger value="quick-connect" disabled={quickConnectPolling}>Quick Connect</Tabs.Trigger>
          <Tabs.Trigger value="password" disabled={quickConnectPolling}>Username & Password</Tabs.Trigger>
        </Tabs.List>
      </SettingsRow>

      <Tabs.Content value="quick-connect">
        {#if getJellyfinState().quickConnectCode}
          <SettingsRow label="Code" description="Enter it in your Jellyfin dashboard or another signed-in client">
            <span class="bg-muted text-primary rounded-md px-3 py-1 font-mono text-base font-semibold tracking-widest select-all">
              {getJellyfinState().quickConnectCode}
            </span>
            {#if quickConnectPolling}
              <span class="text-muted-foreground flex items-center gap-1.5 text-xs"><Spinner size={14} /> Waiting for authorisation...</span>
            {/if}
            <Button variant="outline" size="sm" onclick={handleCancelQuickConnect}>Cancel</Button>
          </SettingsRow>
        {:else if quickConnectPolling}
          <SettingsRow label="Quick Connect">
            <span class="text-muted-foreground flex items-center gap-1.5 text-xs"><Spinner size={14} /> Initiating Quick Connect...</span>
          </SettingsRow>
        {:else}
          <SettingsRow label="Quick Connect" description="Approve a code from a signed-in device; no password">
            <Button
              size="sm"
              onclick={handleStartQuickConnect}
              disabled={!getJellyfinState().form.url.trim() || getJellyfinState().form.isQuickConnectAvailable === false}
            >
              Start Quick Connect
            </Button>
          </SettingsRow>
        {/if}
      </Tabs.Content>

      <Tabs.Content value="password">
        <form
          onsubmit={(e) => {
            e.preventDefault();
            handleLoginJellyfin();
          }}
        >
          <SettingsRow label="Username" controlId="jellyfin-username">
            <Input
              id="jellyfin-username"
              class="w-64"
              type="text"
              placeholder="Your Jellyfin username"
              value={getJellyfinState().form.username}
              oninput={(e) => updateJellyfinForm({ username: e.currentTarget.value })}
              disabled={isConnectingJellyfin}
              autocomplete="username"
            />
          </SettingsRow>
          <SettingsRow label="Password" controlId="jellyfin-password">
            <Input
              id="jellyfin-password"
              class="w-64"
              type="password"
              placeholder="Your Jellyfin password"
              value={getJellyfinState().form.password}
              oninput={(e) => updateJellyfinForm({ password: e.currentTarget.value })}
              disabled={isConnectingJellyfin}
              autocomplete="current-password"
            />
          </SettingsRow>
          <SettingsRow label="Sign in">
            <Button type="submit" size="sm" disabled={isConnectingJellyfin}>
              {#if isConnectingJellyfin}<Spinner size={14} /> Logging in...{:else}Log In{/if}
            </Button>
          </SettingsRow>
        </form>
      </Tabs.Content>
    </Tabs.Root>

    {#if getJellyfinState().form.error}
      <Notice variant="destructive">{getJellyfinState().form.error}</Notice>
    {/if}
    {#if expired}
      <SettingsRow label="Connection">
        <Button variant="destructive" size="sm" onclick={handleDisconnectJellyfin}>Disconnect</Button>
      </SettingsRow>
    {/if}
  {/if}
</SettingsGroup>
