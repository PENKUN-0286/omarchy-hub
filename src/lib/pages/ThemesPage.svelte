<script lang="ts">
  import { t } from '../i18n.svelte';
  import ThemeFromImage from '../components/ThemeFromImage.svelte';
  import SourceLink from '../components/SourceLink.svelte';
  import { tick } from 'svelte';
  import { asCmdError, backend, type CmdError, type ThemeInfo, type ThemeView } from '../backend';
  import ChangePanel from '../components/ChangePanel.svelte';

  let themes = $state<ThemeInfo[]>([]);
  let current = $state<string | null>(null);
  let selected = $state('');
  let view = $state<ThemeView | null>(null);
  let colors = $state<Record<string, string>>({});
  let mode = $state('dark');
  let cloneName = $state('');
  let message = $state('');
  let error = $state<CmdError | null>(null);
  let busy = $state(false);

  async function loadList(pick?: string) {
    const r = await backend.themesList();
    themes = r.themes; current = r.current;
    const want = pick ?? (selected || r.current || r.themes[0]?.name || '');
    await select(want);
  }
  async function select(name: string) {
    selected = name; error = null;
    if (!name) { view = null; return; }
    try {
      view = await backend.themeGet(name);
      colors = Object.fromEntries(view.colors);
      mode = view.mode;
      cloneName = `${name}-custom`;
    } catch (e) { error = asCmdError(e); view = null; }
  }
  $effect(() => { loadList(); });

  const isUser = $derived(view?.source === 'user');
  const edits = $derived.by(() => {
    if (!view) return {};
    const changed = Object.fromEntries(view.colors.filter(([k, v]) => colors[k] !== v).map(([k]) => [k, colors[k]]));
    return { ...(mode !== view.mode ? { mode } : {}), ...(Object.keys(changed).length ? { colors: changed } : {}) };
  });
  const isHex = (v: string) => /^#[0-9a-fA-F]{6}$/.test(v);
  const invalid = $derived(view ? view.colors.filter(([k]) => !isHex(colors[k] ?? '')).map(([k]) => k) : []);

  function setColor(key: string, v: string) { colors[key] = v; }

  async function doClone() {
    error = null; message = ''; busy = true;
    try {
      await backend.themeClone(selected, cloneName.trim());
      message = t('{name} を作成しました（壁紙は複製されません）', { name: cloneName.trim() });
      await loadList(cloneName.trim());
    } catch (e) { error = asCmdError(e); } finally { busy = false; }
  }
  async function activate() {
    error = null; message = ''; busy = true;
    try {
      await backend.themeActivate(selected);
      message = t('{name} を適用しました', { name: selected });
      await loadList(selected);
    } catch (e) { error = asCmdError(e); } finally { busy = false; }
  }
  async function refresh() {
    error = null; message = ''; busy = true;
    try { await backend.themeRefresh(); message = t('現在のテーマを再生成しました'); }
    catch (e) { error = asCmdError(e); } finally { busy = false; }
  }
  async function applied() { await loadList(selected); await tick(); }
</script>

<h1>{t('テーマ')}</h1>
<p class="muted">{t('組み込みテーマは読み取り専用です。色を変えるには、まず複製（~/.config/omarchy/themes/）してから編集します。')}</p>

<div class="card tools">
  <label>{t('テーマ')}
    <select value={selected} onchange={(e) => select((e.currentTarget as HTMLSelectElement).value)}>
      {#each themes as th}
        <option value={th.name}>{th.name}{th.source === 'user' ? t('（ユーザー）') : ''}{th.name === current ? ' ★' : ''}</option>
      {/each}
    </select>
  </label>
  {#if view}
    <span class="muted">{view.mode === 'light' ? t('ライト') : t('ダーク')} / {view.source === 'user' ? t('ユーザー') : t('組み込み')}{selected === current ? ' / ' + t('使用中') : ''}</span>
    <button onclick={activate} disabled={busy || selected === current}>{t('このテーマを適用')}</button>
    <SourceLink source={`theme:${selected}`} label={t('colors.toml を開く')} />
  {/if}
</div>

{#if message}<p role="status" style="color: var(--green)">{message}</p>{/if}
{#if error && error.code !== 'drift'}<p role="alert" style="color: var(--red)">{error.message}</p>{/if}

{#if view}
  {#if !isUser}
    <div class="card">
      <label>{t('複製して編集する名前')}
        <input bind:value={cloneName} placeholder="my-theme" />
      </label>
      <button class="primary" onclick={doClone} disabled={busy || !cloneName.trim()}>{t('複製')}</button>
      <span class="muted">{t('小文字・数字・ハイフンのみ')}</span>
    </div>
  {/if}

  <div class="card">
    <label>{t('モード')}
      <select bind:value={mode} disabled={!isUser}>
        <option value="dark">{t('ダーク')}</option>
        <option value="light">{t('ライト')}</option>
      </select>
    </label>
    <div class="grid">
      {#each view.colors as [key] (key)}
        <div class="swatch" class:bad={invalid.includes(key)}>
          <input
            type="color"
            aria-label={t('{key} の色', { key })}
            value={isHex(colors[key] ?? '') ? colors[key] : '#000000'}
            disabled={!isUser}
            oninput={(e) => setColor(key, (e.currentTarget as HTMLInputElement).value)}
          />
          <span class="key">{key}</span>
          <input class="hex" aria-label={t('{key} の16進値', { key })} value={colors[key]} readonly={!isUser} oninput={(e) => setColor(key, (e.currentTarget as HTMLInputElement).value)} />
        </div>
      {/each}
    </div>
  </div>

  {#if isUser}
    {#if invalid.length}<p role="alert" style="color: var(--red)">{t('#rrggbb の形式で入力してください')}: {invalid.join(', ')}</p>{/if}
    {#key selected + ':' + (view?.colors.length ?? 0)}
      <ChangePanel
        onapplied={applied}
        plan={() => backend.themePlan(selected, edits)}
        apply={(o) => backend.themeApply(selected, edits, o)}
        adopt={() => backend.themeAdopt(selected)}
      />
    {/key}
    {#if selected === current}
      <div class="card">
        <p class="muted">{t('使用中のテーマを保存したあとは、再生成すると各アプリに反映されます。')}</p>
        <button onclick={refresh} disabled={busy}>{t('現在のテーマを再生成')}</button>
      </div>
    {/if}
  {/if}
{/if}

<ThemeFromImage oncreated={(n) => { message = t('{name} を作成しました。上の一覧から選んで適用できます', { name: n }); loadList(n); }} />

<style>
  .tools { display: flex; gap: 16px; align-items: center; flex-wrap: wrap; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 8px; margin-top: 12px; }
  .swatch { display: flex; align-items: center; gap: 8px; padding: 6px 8px; border: 1px solid var(--muted); border-radius: 8px; }
  .swatch.bad { border-color: var(--red); }
  .swatch input[type='color'] { width: 34px; height: 28px; padding: 0; border: 0; background: none; cursor: pointer; }
  .key { flex: 1; font-size: 12px; color: var(--text-muted); overflow: hidden; text-overflow: ellipsis; }
  .hex { width: 88px; padding: 3px 6px; font-family: ui-monospace, monospace; font-size: 12px; }
</style>
