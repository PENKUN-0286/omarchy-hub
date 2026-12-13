<script lang="ts">
  import { t } from '../i18n.svelte';
  import { tick } from 'svelte';
  import { backend, asCmdError, type CmdError, type KeybindsManaged, type KeybindsView } from '../backend';
  import ChangePanel from '../components/ChangePanel.svelte';

  let view = $state<KeybindsView | null>(null);
  let managed = $state<KeybindsManaged>({ binds: [], unbinds: [] });
  let filter = $state('');
  let newUnbind = $state('');
  let conflicts = $state<string[]>([]);
  let error = $state<CmdError | null>(null);

  async function load() {
    error = null;
    try {
      view = await backend.keybindsGet();
      managed = $state.snapshot(view.managed) as KeybindsManaged;
      conflicts = [];
    } catch (e) { error = asCmdError(e); }
  }
  $effect(() => { load(); });

  const plain = () => $state.snapshot(managed) as KeybindsManaged;
  const shown = $derived((view?.listing ?? []).filter((l) => !filter.trim() || `${l.keys} ${l.description}`.toLowerCase().includes(filter.trim().toLowerCase())));
  const firstKeys = (keys: string) => keys.split(' / ')[0];

  async function addBind(keys = '', description = '') {
    managed.binds.push({ keys, description, command: '' });
    await tick();
    // Keep keyboard focus on the row that was just added.
    document.getElementById(`kb-keys-${managed.binds.length - 1}`)?.focus();
  }
  function removeBind(i: number) { managed.binds.splice(i, 1); }
  function addUnbind(keys: string) {
    const k = keys.trim();
    if (k && !managed.unbinds.includes(k)) managed.unbinds.push(k);
    newUnbind = '';
  }
</script>

<h1>{t('キーバインド')}</h1>
<p class="muted">{t('自分用のキーバインドは専用ファイル ~/.config/hypr/omarchy-hub.lua に書き出し、hyprland.lua には読み込む1行だけを足します。手書きの設定は読み取り専用です。')}</p>

{#if error}<div role="alert" class="card"><p style="color: var(--red)">{error.message}</p></div>{/if}
{#if view?.managed_error}
  <div role="alert" class="card"><p style="color: var(--red)">{t('omarchy-hub.lua に本アプリが書いたものではない行があるため、編集できません。')}{view.managed_error}</p></div>
{:else if view}
  <h2>{t('自分のキーバインド')}</h2>
  <div class="card">
    {#each managed.binds as b, i (i)}
      <div class="bind">
        <input id={`kb-keys-${i}`} aria-label={t('キー')} placeholder="SUPER + SHIFT + W" bind:value={b.keys} />
        <input aria-label={t('説明')} placeholder={t('説明')} bind:value={b.description} />
        <input aria-label={t('コマンド')} placeholder={t('コマンド（例: omawrite）')} bind:value={b.command} />
        <button onclick={() => removeBind(i)}>{t('削除')}</button>
      </div>
    {:else}<p class="muted">{t('まだありません。同じキーの既定は置き換えられます。')}</p>{/each}
    <button onclick={() => addBind()}>{t('追加')}</button>
  </div>

  <h2>{t('無効にする既定のキー')}</h2>
  <div class="card">
    {#each managed.unbinds as k, i (k)}
      <div class="bind"><code>{k}</code><button onclick={() => managed.unbinds.splice(i, 1)}>{t('戻す')}</button></div>
    {/each}
    <div class="bind">
      <input aria-label={t('無効にするキー')} placeholder="SUPER + SHIFT + B" bind:value={newUnbind} onkeydown={(e) => e.key === 'Enter' && addUnbind(newUnbind)} />
      <button onclick={() => addUnbind(newUnbind)}>{t('無効にする')}</button>
    </div>
  </div>

  {#if conflicts.length}
    <div class="card" role="status">{#each conflicts as c}<p style="color: var(--yellow)">⚠ {c}</p>{/each}</div>
  {/if}
  <ChangePanel
    plan={async () => { const p = await backend.keybindsPlan(plain()); conflicts = p.conflicts; return p; }}
    apply={(o) => backend.keybindsApply(plain(), o)}
    adopt={() => backend.keybindsAdopt()}
    onapplied={load}
  />

  <h2>{t('現在のキーバインド')}</h2>
  <label>{t('絞り込み')} <input type="search" bind:value={filter} placeholder={t('キーまたは説明')} /></label>
  <span class="muted">{shown.length} / {view.listing.length}</span>
  <ul class="list">
    {#each shown as l}
      <li class="row">
        <code class="k">{l.keys}</code><span class="d">{l.description}</span>
        <button onclick={() => addBind(firstKeys(l.keys), l.description)}>{t('置き換え')}</button>
        <button onclick={() => addUnbind(firstKeys(l.keys))}>{t('無効化')}</button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  h2 { font-size: 14px; margin: 18px 0 6px; }
  .bind { display: flex; gap: 8px; margin: 6px 0; align-items: center; flex-wrap: wrap; }
  .bind button { white-space: nowrap; }
  .bind input:nth-child(1) { width: 220px; }
  .bind input:nth-child(2) { width: 180px; }
  .bind input:nth-child(3) { flex: 1; min-width: 160px; }
  .list { list-style: none; padding: 0; margin: 8px 0; }
  .row { display: flex; gap: 10px; align-items: center; padding: 3px 0; }
  .k { width: 260px; flex: none; }
  .d { flex: 1; }
</style>
