<script lang="ts">
  import { backend, asCmdError, type UpdateStatus } from '../backend';

  const CHANNELS = [
    { id: 'stable', note: '安定版（通常はこれ）' },
    { id: 'rc', note: 'リリース候補。新機能を先に試せます' },
    { id: 'edge', note: '開発の最新。不安定なことがあります' }
  ];
  let status = $state<UpdateStatus | null>(null);
  let version = $state('');
  let log = $state('');
  let channel = $state('stable');
  let note = $state('');
  let failed = $state(false);
  let busy = $state(false);

  async function check() {
    busy = true;
    try { status = await backend.updateStatus(); channel = status.channel || 'stable'; } finally { busy = false; }
  }
  async function refreshLog() { log = await backend.updateLog(); }
  $effect(() => { check(); refreshLog(); backend.appStatus().then((s) => (version = s.detail)); });

  async function run(fn: () => Promise<void>, ok: string) {
    note = ''; failed = false;
    try { await fn(); note = ok; } catch (e) { failed = true; note = asCmdError(e).message; }
  }
  const start = () => run(() => backend.updateLaunch(), 'ターミナルを開きました。パスワードの入力など、続きはそちらで行います');
  const switchChannel = () => run(() => backend.updateChannel(channel), 'ターミナルを開きました。切り替えの確認はそちらで行います');
</script>

<h1>アップデート</h1>
<p class="muted">更新には管理者パスワードが必要なため、実行は Omarchy のターミナルで行います。ここでは状態の確認とログの表示をします。</p>

<div class="card">
  <p>インストール済み: <strong>Omarchy {version}</strong>　チャンネル: <strong>{status?.channel ?? '…'}</strong></p>
  {#if status}
    {#if status.upToDate}
      <p>最新です。</p>
    {:else}
      <p>更新があります（{status.pending.length} 件）:</p>
      <ul class="pending">{#each status.pending.slice(0, 30) as l}<li><code>{l}</code></li>{/each}</ul>
      {#if status.pending.length > 30}<p class="muted">ほか {status.pending.length - 30} 件</p>{/if}
    {/if}
  {/if}
  <button onclick={check} disabled={busy}>更新を確認</button>
  <button class="primary" onclick={start}>ターミナルで更新を実行</button>
</div>

<h2>チャンネル</h2>
<div class="card">
  <label>チャンネル
    <select bind:value={channel}>{#each CHANNELS as c}<option value={c.id}>{c.id} — {c.note}</option>{/each}</select>
  </label>
  <button onclick={switchChannel} disabled={!status || channel === status.channel}>ターミナルで切り替える</button>
  <p class="muted">切り替えるとパッケージの入れ替えが起こります。<code>dev</code> は Omarchy の開発者向けなので、ここには出しません。</p>
</div>

{#if note}<p role="status" style:color={failed ? 'var(--red)' : undefined}>{note}</p>{/if}

<h2>前回の更新ログ</h2>
<button onclick={refreshLog}>ログを読み直す</button>
{#if log}<pre class="log" aria-label="更新ログ">{log}</pre>{:else}<p class="muted">ログはまだありません（<code>/tmp/omarchy-update.log</code>）。</p>{/if}

<style>
  h2 { font-size: 14px; margin: 18px 0 6px; }
  .pending { margin: 4px 0 10px; padding-left: 18px; }
  .log { background: var(--bg-dark); padding: 12px; border-radius: 6px; overflow: auto; max-height: 360px; font-size: 12px; margin-top: 8px; }
</style>
