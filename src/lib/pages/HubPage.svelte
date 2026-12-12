<script lang="ts">
  // Hub card: a status summary plus a button that opens Omarchy's native panel.
  import { asCmdError, backend, type SummaryLine } from '../backend';

  const LABELS: Record<string, string> = {
    connection: '接続', signal: '電波強度', band: '周波数帯', power: '電源', connected: '接続中の機器',
    volume: '音量', muted: 'ミュート', monitor: 'ディスプレイ', profile: '電源プロファイル', raw: '出力'
  };
  const VALUES: Record<string, string> = { none: 'なし', yes: 'はい', on: 'オン', off: 'オフ' };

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
<p class="muted">この設定は Omarchy のネイティブパネルで変更します。</p>
<p><button class="primary" onclick={open}>{title}パネルを開く</button> <button onclick={refresh}>状態を更新</button></p>
{#if loading}<p class="muted">読み込み中…</p>{/if}
{#if lines.length}
  <div class="group" role="list" aria-label="現在の状態">
    {#each lines as l}
      <div class="row" role="listitem"><span class="grow">{LABELS[l.key] ?? l.key}</span><span class="muted">{VALUES[l.value] ?? l.value}</span></div>
    {/each}
  </div>
{/if}
{#if error}<p role="alert" style="color: var(--red)">{error}</p>{/if}

