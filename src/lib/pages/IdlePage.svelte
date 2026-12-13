<script lang="ts">
  import { t } from '../i18n.svelte';
  import SourceLink from '../components/SourceLink.svelte';
  import { backend, type ShellState } from '../backend';
  import ChangePanel from '../components/ChangePanel.svelte';

  let shell = $state<ShellState | null>(null);
  let screensaver = $state(0);
  let lock = $state(0);

  async function load() {
    shell = await backend.shellGet();
    screensaver = shell.idleScreensaver;
    lock = shell.idleLock;
  }
  $effect(() => { load(); });
</script>

<h1>{t('アイドル / ロック')}</h1>
<SourceLink source="shell" />
<p class="muted">{t('放置してからスクリーンセーバー・ロックが働くまでの秒数です（0 で無効）。')}</p>

{#if shell}
  {#if shell.customized}<p class="muted">{t('このファイルはカスタマイズ済みです。Omarchy の更新で追加された新しい既定値は自動では反映されません。')}</p>{/if}
  <div class="group">
    <div class="row"><label class="grow" for="idle-ss">{t('スクリーンセーバー（秒）')}</label><input id="idle-ss" type="number" min="0" bind:value={screensaver} /></div>
    <div class="row"><label class="grow" for="idle-lock">{t('ロック（秒）')}</label><input id="idle-lock" type="number" min="0" bind:value={lock} /></div>
  </div>
  <ChangePanel edits={{ idleScreensaver: screensaver, idleLock: lock }} onapplied={load} />
{/if}
