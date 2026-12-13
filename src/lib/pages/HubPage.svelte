<script lang="ts">
  import { t } from '../i18n.svelte';
  // Hub card: a status summary plus a button that opens Omarchy's native panel.
  import { asCmdError, backend, type SummaryLine } from '../backend';

  const LABELS: Record<string, string> = {
    connection: t('接続'), signal: t('電波強度'), band: t('周波数帯'), power: t('電源'), connected: t('接続中の機器'),
    volume: t('音量'), muted: t('ミュート'), monitor: t('ディスプレイ'), profile: t('電源プロファイル'), raw: t('出力')
  };
  const VALUES: Record<string, string> = { none: t('なし'), yes: t('はい'), on: t('オン'), off: t('オフ') };

  let { panelKey, title }: { panelKey: string; title: string } = $props();

  let lines = $state<SummaryLine[]>([]);
  let loading = $state(true);
  let error = $state('');

  async function refresh() {
    loading = true;
    try { lines = await backend.panelStatus(panelKey); error = ''; }
    catch (e) { lines = []; error = asCmdError(e).message; }
    loading = false;
  }
  async function open() {
    try { await backend.panelOpen(panelKey); error = ''; }
    catch (e) { error = asCmdError(e).message; }
  }
  $effect(() => { panelKey; refresh(); });
</script>

<h1>{title}</h1>
<p class="muted">{t('この設定は Omarchy のネイティブパネルで変更します。')}</p>
<p><button class="primary" onclick={open}>{t('{title}パネルを開く', { title })}</button> <button onclick={refresh}>{t('状態を更新')}</button></p>
{#if loading}<p class="muted">{t('読み込み中…')}</p>{/if}
{#if lines.length}
  <div class="group" role="list" aria-label={t('現在の状態')}>
    {#each lines as l}
      <div class="row" role="listitem"><span class="grow">{LABELS[l.key] ?? l.key}</span><span class="muted">{VALUES[l.value] ?? l.value}</span></div>
    {/each}
  </div>
{/if}
{#if error}<p role="alert" style="color: var(--red)">{error}</p>{/if}

