<script lang="ts">
  import { t } from '../i18n.svelte';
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
  const save = () => run(async () => { await backend.profileSave(newName.trim()); note = t('「{name}」として保存しました', { name: newName.trim() }); newName = ''; await load(); });
  const exportCurrent = () => run(async () => { text = await backend.profileExport(newName.trim() || 'current'); });
  const open = (n: string) => run(async () => { text = await backend.profileRead(n); });
  const remove = (n: string) => run(async () => { await backend.profileDelete(n); note = t('「{name}」を削除しました', { name: n }); await load(); });
</script>

<h1>{t('プロファイル')}</h1>
<p class="muted">{t('メニューバー・アイドル（shell.json）、外観（shell.toml）、キーバインド（omarchy-hub.lua）を1つの TOML にまとめて保存し、あとで（または別の PC で）取り込めます。テーマやデフォルトアプリは含みません。')}</p>

{#if error}<div role="alert" class="card"><p style="color: var(--red)">{error.message}</p></div>{/if}
{#if note}<p role="status" class="muted">{note}</p>{/if}

<div class="card">
  <label>{t('名前')} <input bind:value={newName} placeholder="laptop" /></label>
  <button onclick={save} disabled={!newName.trim()}>{t('今の設定を保存')}</button>
  <button onclick={exportCurrent}>{t('今の設定を表示')}</button>
</div>

<h2>{t('保存済み')}</h2>
<ul class="list">
  {#each names as n (n)}
    <li class="card row"><strong>{n}</strong>
      <button onclick={() => open(n)}>{t('開く')}</button>
      <button onclick={() => remove(n)}>{t('削除')}</button>
    </li>
  {:else}<li class="muted">{t('まだありません。')}</li>{/each}
</ul>

<h2>{t('取り込み / 書き出し')}</h2>
<p class="muted">{t('保存済みの「開く」か、他で作った内容の貼り付けで、下の欄に入ります。「変更を確認」で差分を見てから適用します。')}</p>
<textarea bind:value={text} rows="10" aria-label={t('プロファイルの内容')} spellcheck="false"></textarea>
<ChangePanel
  plan={() => backend.profilePlan(text)}
  apply={(o) => backend.profileApply(text, o)}
  adopt={() => backend.profileAdopt(text)}
  onapplied={() => { note = t('取り込みました'); }}
/>

<style>
  h2 { font-size: 14px; margin: 18px 0 6px; }
  textarea { width: 100%; font-family: monospace; font-size: 12px; box-sizing: border-box; }
  .list { list-style: none; padding: 0; margin: 0; }
  .row { display: flex; gap: 10px; align-items: center; margin: 6px 0; padding: 8px 14px; }
  .row strong { flex: 1; }
</style>
