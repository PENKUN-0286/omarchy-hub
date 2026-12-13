<script lang="ts">
  import { t, i18n } from '../i18n.svelte';
  import { asCmdError, backend, type CmdError, type HistoryEntry } from '../backend';

  let entries = $state<HistoryEntry[]>([]);
  let error = $state<CmdError | null>(null);
  let pending = $state<string | null>(null);
  let message = $state('');
  let scope = $state('all');

  // Which page an entry belongs to, from the files it touches.
  const SCOPES: Record<string, { label: string; match: (p: string) => boolean }> = {
    all: { label: t('すべて'), match: () => true },
    shell: { label: t('メニューバー・アイドル・プラグイン（shell.json）'), match: (p) => p.endsWith('/shell.json') },
    themes: { label: t('テーマ'), match: (p) => p.includes('/omarchy/themes/') }
  };
  const shown = $derived(entries.filter((e) => e.paths.some((p) => SCOPES[scope].match(p))));

  async function load() { entries = await backend.historyList(); }
  $effect(() => { load(); });

  async function restore(id: string, overwrite = false) {
    error = null; message = '';
    try {
      await backend.historyRestore(id, overwrite);
      message = t('{id} の時点に戻しました', { id });
      pending = null;
      await load();
    } catch (e) { error = asCmdError(e); pending = id; }
  }
  const fmt = (ms: number) => new Date(ms).toLocaleString(i18n.lang === 'en' ? 'en-US' : 'ja-JP');
</script>

<h1>{t('履歴と復元')}</h1>
<p class="muted">{t('変更の直前の内容が保存されています。戻す操作自体も履歴に残り、取り消せます。')}</p>

<div class="card">
  <label>{t('表示するページ')}
    <select bind:value={scope}>
      {#each Object.entries(SCOPES) as [key, s]}<option value={key}>{s.label}</option>{/each}
    </select>
  </label>
  <span class="muted">{t('{n} 件', { n: shown.length })}</span>
</div>

{#if message}<p style="color: var(--green)">{message}</p>{/if}
{#if error}
  <div role="alert" class="card">
    <p>{error.code === 'drift' ? t('設定ファイルが本アプリの外で編集されています。') : error.message}</p>
    {#if error.code === 'drift' && pending}
      <button class="danger" onclick={() => restore(pending!, true)}>{t('上書きして戻す')}</button>
    {/if}
    <button onclick={() => (error = null)}>{t('キャンセル')}</button>
  </div>
{/if}

<div class="group">
{#each shown as e (e.id)}
  <div class="row">
    <div class="grow">
      <strong>{e.label}</strong> <span class="muted">{fmt(e.created_unix_ms)}</span>
      <span class="sub">{e.paths.map((p) => p.replace(/^.*\/\.(config|local)\//, '~/.$1/')).join(', ')}</span>
    </div>
    <button onclick={() => restore(e.id)}>{t('この時点に戻す')}</button>
  </div>
{:else}
  <div class="row muted">{t('まだ履歴はありません。')}</div>
{/each}
</div>
