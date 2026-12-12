<script lang="ts">
  import { backend, asCmdError, type CmdError, type PluginInfo } from '../backend';

  let plugins = $state<PluginInfo[]>([]);
  let query = $state('');
  let kind = $state('all');
  let busy = $state<string | null>(null);
  let error = $state<CmdError | null>(null);
  let retry = $state<{ id: string; enabled: boolean } | null>(null);
  let announce = $state('');
  // Bumped after every reload so a checkbox the user flipped but the CLI refused snaps back.
  let rev = $state(0);

  async function load() { plugins = await backend.pluginsList().catch((e) => { error = asCmdError(e); return []; }); }
  $effect(() => { load(); });

  const kinds = $derived(['all', ...new Set(plugins.flatMap((p) => p.kinds))]);
  const shown = $derived(
    plugins
      .filter((p) => kind === 'all' || p.kinds.includes(kind))
      .filter((p) => !query.trim() || `${p.name} ${p.id}`.toLowerCase().includes(query.trim().toLowerCase()))
  );

  async function toggle(p: PluginInfo, enabled: boolean) {
    busy = p.id; error = null; retry = null;
    try {
      await backend.pluginSetEnabled(p.id, enabled);
      announce = `${p.name} を${enabled ? '有効' : '無効'}にしました`;
    } catch (e) {
      error = asCmdError(e);
      if (error.code === 'drift') retry = { id: p.id, enabled };
    } finally {
      busy = null;
      await load();
      rev += 1;
    }
  }
  async function adoptAndRetry() {
    if (!retry) return;
    const r = retry;
    await backend.adoptExternal();
    const p = plugins.find((x) => x.id === r.id);
    if (p) await toggle(p, r.enabled);
  }
</script>

<h1>プラグイン</h1>
<p class="muted">有効/無効の切り替えは Omarchy の <code>omarchy plugin</code> で行い、変更前の設定は履歴に保存されます。追加・削除・更新は <code>omarchy plugin add / remove / update</code> を使ってください。</p>

<div class="card tools">
  <label>検索 <input type="search" bind:value={query} placeholder="名前または ID" /></label>
  <label>種類
    <select bind:value={kind}>{#each kinds as k}<option value={k}>{k === 'all' ? 'すべて' : k}</option>{/each}</select>
  </label>
  <span class="muted">{shown.length} / {plugins.length}</span>
</div>

{#if error}
  <div role="alert" class="card">
    <p style="color: var(--red)">{error.code === 'drift' ? '設定ファイルが本アプリの外で編集されています。' : error.message}</p>
    {#if retry}<button onclick={adoptAndRetry}>外部の変更を取り込んで続ける</button>{/if}
    <button onclick={() => { error = null; retry = null; }}>閉じる</button>
  </div>
{/if}

<ul class="list group">
  {#each shown as p (p.id + ':' + rev)}
    <li class="row">
      <label class="switch">
        <input
          type="checkbox"
          checked={p.enabled}
          disabled={busy !== null || (p.enabled && !p.canDisable)}
          onchange={(e) => toggle(p, (e.currentTarget as HTMLInputElement).checked)}
          aria-label={`${p.name} を有効にする`}
        />
      </label>
      <div class="info">
        <strong>{p.name}</strong>
        <span class="muted id">{p.id}</span>
        <span class="tags">
          {#each p.kinds as k}<span class="tag">{k}</span>{/each}
          {#if !p.firstParty}<span class="tag">ユーザー</span>{/if}
          {#if p.clonedFrom}<span class="tag">複製: {p.clonedFrom}</span>{/if}
          {#if !p.canDisable}<span class="tag">無効化不可</span>{/if}
        </span>
      </div>
    </li>
  {:else}
    <li class="muted">該当するプラグインはありません。</li>
  {/each}
</ul>
<div class="sr-only" role="status" aria-live="polite">{announce}</div>

<style>
  .tools { display: flex; gap: 16px; align-items: center; flex-wrap: wrap; }
  .list { list-style: none; }
  .info { display: flex; flex: 1; flex-wrap: wrap; gap: 4px 10px; align-items: baseline; }
  .switch { order: 2; display: inline-flex; }
  .id { font-size: 12px; }
  .tags { display: inline-flex; gap: 4px; flex-wrap: wrap; }
  .tag { font-size: 11px; padding: 1px 7px; background: var(--fill); border-radius: 999px; color: var(--text-muted); }
</style>
