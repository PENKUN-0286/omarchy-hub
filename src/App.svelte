<script lang="ts">
  import { t } from './lib/i18n.svelte';
  import { tick } from 'svelte';
  import { backend, type AppStatus } from './lib/backend';
  import { i18n } from './lib/i18n.svelte';
  import { PAGES, ICONS, type PageId } from './lib/pages';
  import { applyTheme } from './lib/theme';
  import SearchPalette from './lib/components/SearchPalette.svelte';
  import HubPage from './lib/pages/HubPage.svelte';
  import IdlePage from './lib/pages/IdlePage.svelte';
  import KeybindsPage from './lib/pages/KeybindsPage.svelte';
  import HyprlandPage from './lib/pages/HyprlandPage.svelte';
  import MenuExtPage from './lib/pages/MenuExtPage.svelte';
  import UpdatePage from './lib/pages/UpdatePage.svelte';
  import ProfilesPage from './lib/pages/ProfilesPage.svelte';
  import AppearancePage from './lib/pages/AppearancePage.svelte';
  import DefaultsPage from './lib/pages/DefaultsPage.svelte';
  import BarPage from './lib/pages/BarPage.svelte';
  import PluginsPage from './lib/pages/PluginsPage.svelte';
  import ThemesPage from './lib/pages/ThemesPage.svelte';
  import HistoryPage from './lib/pages/HistoryPage.svelte';

  let page = $state<PageId>('home');
  let searching = $state(false);
  let status = $state<AppStatus | null>(null);

  $effect(() => { backend.setLang(i18n.lang).catch(() => {}); });

  $effect(() => {
    backend.appStatus().then((s) => (status = s));
    backend.themeColors().then(applyTheme);
  });

  function onkeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); searching = !searching; }
  }
  let mainEl = $state<HTMLElement>();
  // After navigating, put focus on the page so Tab starts at its first control, not in the sidebar.
  function go(id: PageId) { page = id; searching = false; tick().then(() => mainEl?.focus()); }

  const groups = [
    { key: 'hub', label: t('Omarchy パネル') },
    { key: 'editor', label: t('設定の編集') },
    { key: 'app', label: t('アプリ') }
  ] as const;
  const hubTitle = (id: string) => t(PAGES.find((p) => p.id === id)?.title ?? id);
</script>

<svelte:window {onkeydown} />

<div class="layout">
  <nav aria-label={t('設定カテゴリ')}>
    <button class="search" onclick={() => (searching = true)}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M11 18a7 7 0 100-14 7 7 0 000 14zM20 20l-4-4" /></svg>
      <span>{t('検索')}</span><kbd>Ctrl+K</kbd>
    </button>
    {#each groups as g}
      <h2>{g.label}</h2>
      <div class="sect">
      {#each PAGES.filter((p) => p.group === g.key) as p}
        <button class="nav" class:active={page === p.id} aria-current={page === p.id ? 'page' : undefined} onclick={() => go(p.id)}>
          <span class="ico" style:--c={`var(--${ICONS[p.id].color === 'muted' ? 'text-muted' : ICONS[p.id].color})`}><svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[p.id].d} /></svg></span>
          {t(p.title)}
        </button>
      {/each}
      </div>
    {/each}
    <label class="lang">
      <span>{t('言語')}</span>
      <select value={i18n.lang} onchange={(e) => i18n.set((e.currentTarget as HTMLSelectElement).value as 'ja' | 'en')}>
        <option value="ja">日本語</option>
        <option value="en">English</option>
      </select>
    </label>
  </nav>

  <main bind:this={mainEl} tabindex="-1"><div class="content">
    {#if status && !status.supported}
      <div role="alert" class="card" style="border: 1px solid var(--red)">
        <strong>{t('未対応の Omarchy です。')}</strong> {t('書き込み機能は無効です。')}<br />
        <span class="muted">{status.detail}</span>
      </div>
    {/if}

    {#if page === 'home'}
      <h1>Omarchy Hub</h1>
      <p class="muted">{t('Omarchy 4 の設定を1か所にまとめます。')}{#if status?.supported}{' '}(Omarchy {status.detail}){/if}</p>
      {#each groups as g}
        <h2>{g.label}</h2>
        <div class="group">
          {#each PAGES.filter((p) => p.group === g.key && p.id !== 'home') as p}
            <button class="row homerow" onclick={() => go(p.id)}>
              <span class="ico" style:--c={`var(--${ICONS[p.id].color === 'muted' ? 'text-muted' : ICONS[p.id].color})`}><svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[p.id].d} /></svg></span>
              <span class="grow">{t(p.title)}</span><span class="muted">›</span>
            </button>
          {/each}
        </div>
      {/each}
    {:else if page === 'network' || page === 'bluetooth' || page === 'audio' || page === 'display' || page === 'power'}
      <HubPage panelKey={page} title={hubTitle(page)} />
    {:else if page === 'idle'}
      <IdlePage />
    {:else if page === 'bar'}
      <BarPage />
    {:else if page === 'plugins'}
      <PluginsPage />
    {:else if page === 'themes'}
      <ThemesPage />
    {:else if page === 'keybinds'}
      <KeybindsPage />
    {:else if page === 'hyprland'}
      <HyprlandPage />
    {:else if page === 'appearance'}
      <AppearancePage />
    {:else if page === 'defaults'}
      <DefaultsPage />
    {:else if page === 'menuext'}
      <MenuExtPage />
    {:else if page === 'update'}
      <UpdatePage />
    {:else if page === 'profiles'}
      <ProfilesPage />
    {:else if page === 'history'}
      <HistoryPage />
    {/if}
  </div></main>
</div>

{#if searching}
  <SearchPalette onselect={go} onclose={() => (searching = false)} />
{/if}

<style>
  .layout { display: grid; grid-template-columns: 250px 1fr; height: 100%; }
  nav { background: var(--bg-dark); padding: 14px 10px; overflow: auto; border-right: 1px solid color-mix(in srgb, var(--muted) 35%, transparent); }
  nav h2 { font-size: 11px; font-weight: 600; color: var(--text-muted); margin: 16px 10px 5px; letter-spacing: 0.02em; }
  .sect { display: flex; flex-direction: column; gap: 1px; }
  nav button { text-align: left; border: 0; background: transparent; width: 100%; border-radius: 8px; }
  nav button.nav { display: flex; align-items: center; gap: 10px; padding: 5px 8px; }
  nav button.nav:hover { background: color-mix(in srgb, var(--fg) 7%, transparent); }
  nav button.nav.active { background: var(--accent); color: var(--bg-dark); }
  .ico { width: 24px; height: 24px; border-radius: 6px; display: grid; place-items: center; flex: none; background: var(--c); color: var(--bg-dark); }
  .ico svg { width: 15px; height: 15px; }
  svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  nav button.search { display: flex; align-items: center; gap: 8px; padding: 6px 10px; background: color-mix(in srgb, var(--fg) 8%, transparent); color: var(--text-muted); margin-bottom: 4px; }
  nav button.search svg { width: 14px; height: 14px; }
  nav button.search span { flex: 1; }
  main { overflow: auto; outline: none; }
  .content { max-width: 720px; margin: 0 auto; padding: 28px 32px 48px; }
  .homerow { width: 100%; text-align: left; border-radius: 0; background: transparent; }
  .homerow:hover { background: var(--fill); }
  kbd { color: var(--text-muted); font-size: 11px; }
  .lang { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin: 18px 4px 0; color: var(--text-muted); font-size: 12px; }
  .lang select { flex: 1; max-width: 140px; }
</style>
