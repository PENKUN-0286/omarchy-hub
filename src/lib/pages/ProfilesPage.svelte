<script lang="ts">
  import { backend, asCmdError, type CmdError } from '../backend';
  import ChangePanel from '../components/ChangePanel.svelte';

  let names = $state<string[]>([]);
  let newName = $state('');
  let text = $state('');
  let error = $state<CmdError | null>(null);
  let note = $state('');

  async function load() { names = (await backend.profilesList().catch(() => [])).map((p) => p.name); }
  $effect(() => { load(); });

  async function run(fn: () => Promise<void>) {
    error = null; note = '';
    try { await fn(); } catch (e) { error = asCmdError(e); }
  }
  const save = () => run(async () => { await backend.profileSave(newName.trim()); note = `「${newName.trim()}」として保存しました`; newName = ''; await load(); });
  const exportCurrent = () => run(async () => { text = await backend.profileExport(newName.trim() || 'current'); });
  const open = (n: string) => run(async () => { text = await backend.profileRead(n); });
  const remove = (n: string) => run(async () => { await backend.profileDelete(n); note = `「${n}」を削除しました`; await load(); });
</script>

<h1>プロファイル</h1>
<p class="muted">メニューバー・アイドル（<code>shell.json</code>）、外観（<code>shell.toml</code>）、キーバインド（<code>omarchy-hub.lua</code>）を1つの TOML にまとめて保存し、あとで（または別の PC で）取り込めます。テーマやデフォルトアプリは含みません。</p>

{#if error}<div role="alert" class="card"><p style="color: var(--red)">{error.message}</p></div>{/if}
{#if note}<p role="status" class="muted">{note}</p>{/if}

<div class="card">
  <label>名前 <input bind:value={newName} placeholder="laptop" /></label>
  <button onclick={save} disabled={!newName.trim()}>今の設定を保存</button>
  <button onclick={exportCurrent}>今の設定を表示</button>
</div>

<h2>保存済み</h2>
<ul class="list">
  {#each names as n (n)}
    <li class="card row"><strong>{n}</strong>
      <button onclick={() => open(n)}>開く</button>
      <button onclick={() => remove(n)}>削除</button>
    </li>
  {:else}<li class="muted">まだありません。</li>{/each}
</ul>

<h2>取り込み / 書き出し</h2>
<p class="muted">保存済みの「開く」か、他で作った内容の貼り付けで、下の欄に入ります。「変更を確認」で差分を見てから適用します。</p>
<textarea bind:value={text} rows="10" aria-label="プロファイルの内容" spellcheck="false"></textarea>
<ChangePanel
  plan={() => backend.profilePlan(text)}
  apply={(o) => backend.profileApply(text, o)}
  adopt={() => backend.profileAdopt(text)}
  onapplied={() => { note = '取り込みました'; }}
/>

<style>
  h2 { font-size: 14px; margin: 18px 0 6px; }
  textarea { width: 100%; font-family: monospace; font-size: 12px; box-sizing: border-box; }
  .list { list-style: none; padding: 0; margin: 0; }
  .row { display: flex; gap: 10px; align-items: center; margin: 6px 0; padding: 8px 14px; }
  .row strong { flex: 1; }
</style>
