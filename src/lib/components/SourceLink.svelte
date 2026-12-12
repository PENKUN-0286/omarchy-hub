<script lang="ts">
  import { asCmdError, backend } from '../backend';
  // "Show me the file": opens the settings file this page edits in the user's editor.
  let { source, label = '設定ファイルを開く' }: { source: string; label?: string } = $props();
  let note = $state('');
  let failed = $state(false);
  async function open() {
    note = ''; failed = false;
    try { await backend.sourceOpen(source); note = 'エディタで開きました'; }
    catch (e) { failed = true; note = asCmdError(e).message; }
  }
</script>

<button onclick={open}>{label}</button>
{#if note}<span role="status" class="muted" style:color={failed ? 'var(--red)' : undefined}>{note}</span>{/if}
