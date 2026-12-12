<script lang="ts">
  import { tick } from 'svelte';
  import { backend, asCmdError, type CmdError, type MenuEntry, type MenuView } from '../backend';
  import ChangePanel from '../components/ChangePanel.svelte';
  import SourceLink from '../components/SourceLink.svelte';

  let view = $state<MenuView | null>(null);
  let entries = $state<MenuEntry[]>([]);
  let error = $state<CmdError | null>(null);

  async function load() {
    error = null;
    try { view = await backend.menuGet(); entries = $state.snapshot(view.managed) as MenuEntry[]; }
    catch (e) { error = asCmdError(e); }
  }
  $effect(() => { load(); });

  const plain = () => $state.snapshot(entries) as MenuEntry[];
  async function add(e: MenuEntry = { id: '', icon: '', label: '', action: '', description: '' }) {
    entries.push(e);
    await tick();
    document.getElementById(`me-id-${entries.length - 1}`)?.focus();
  }
  async function addHub() { const e = await backend.menuHubEntry(); if (!entries.some((x) => x.id === e.id)) await add(e); }
</script>

<h1>メニュー拡張</h1>
<SourceLink source="menu" />
<p class="muted">Omarchy メニュー（<kbd>Super</kbd>+<kbd>Space</kbd>）に自分の項目を足します。ドット区切りの ID で階層を決めます（<code>personal.notes</code> は「personal」の中）。アクションを空にすると、サブメニューになります。</p>

{#if error}<div role="alert" class="card"><p style="color: var(--red)">{error.message}</p></div>{/if}
{#if view}
  <h2>本アプリが管理する項目</h2>
  <div class="card">
    {#each entries as e, i (i)}
      <div class="entry">
        <input id={`me-id-${i}`} aria-label="ID" placeholder="personal.notes" bind:value={e.id} />
        <input aria-label="アイコン" class="icon" placeholder="アイコン" bind:value={e.icon} />
        <input aria-label="表示名" placeholder="表示名" bind:value={e.label} />
        <input aria-label="アクション" class="wide" placeholder="実行するコマンド（空ならサブメニュー）" bind:value={e.action} />
        <input aria-label="説明" placeholder="説明（任意）" bind:value={e.description} />
        <button onclick={() => entries.splice(i, 1)}>削除</button>
      </div>
    {:else}<p class="muted">まだありません。</p>{/each}
    <button onclick={() => add()}>項目を追加</button>
    <button onclick={addHub}>このアプリを「セットアップ」に追加</button>
  </div>

  <ChangePanel
    plan={() => backend.menuPlan(plain())}
    apply={(o) => backend.menuApply(plain(), o)}
    adopt={() => backend.menuAdopt()}
    onapplied={load}
  />

  <h2>手書きの項目（読み取り専用）</h2>
  <ul class="list">
    {#each view.hand as h}<li><code>{h.id}</code> <span>{h.label}</span> <span class="muted">{h.action}</span></li>{:else}<li class="muted">なし</li>{/each}
  </ul>
{/if}

<style>
  h2 { font-size: 14px; margin: 18px 0 6px; }
  .entry { display: flex; flex-wrap: wrap; gap: 6px; margin: 8px 0; }
  .entry input { width: 150px; }
  .entry .icon { width: 70px; }
  .entry .wide { flex: 1; min-width: 220px; }
  .entry button { white-space: nowrap; }
  .list { list-style: none; padding: 0; }
  .list li { display: flex; gap: 12px; padding: 3px 0; }
</style>
