<script lang="ts">
  import { t } from '../i18n.svelte';
  import { backend, asCmdError, type CmdError, type DefaultApp } from '../backend';

  const LABELS: Record<string, string> = { browser: t('ブラウザ'), editor: t('エディタ'), terminal: t('ターミナル') };
  let apps = $state<DefaultApp[]>([]);
  let error = $state<CmdError | null>(null);
  let announce = $state('');
  let busy = $state(false);
  let rev = $state(0);

  async function load() { apps = await backend.defaultsList().catch((e) => { error = asCmdError(e); return []; }); }
  $effect(() => { load(); });

  async function change(app: DefaultApp, value: string) {
    busy = true; error = null;
    try {
      await backend.defaultSet(app.kind, value);
      announce = t('{kind} を {value} にしました', { kind: LABELS[app.kind] ?? app.kind, value });
    } catch (e) { error = asCmdError(e); }
    finally { busy = false; await load(); rev += 1; }
  }
</script>

<h1>{t('デフォルトアプリ')}</h1>
<p class="muted">{t('選ぶとすぐ反映されます（omarchy default を呼び出します。XDG の既定アプリも同時に更新されます）。')}</p>

{#if error}
  <div role="alert" class="card"><p style="color: var(--red)">{error.message}</p><button onclick={() => (error = null)}>{t('閉じる')}</button></div>
{/if}

<div class="group">
{#each apps as app (app.kind + ':' + rev)}
  <div class="row">
    <label class="grow" for={`d-${app.kind}`}>{LABELS[app.kind] ?? app.kind}</label>
    <select id={`d-${app.kind}`} disabled={busy} value={app.current} onchange={(e) => change(app, (e.currentTarget as HTMLSelectElement).value)}>
      {#if !app.choices.includes(app.current)}<option value={app.current}>{app.current}</option>{/if}
      {#each app.choices as c}<option value={c}>{c}</option>{/each}
    </select>
  </div>
{/each}
</div>
<div class="sr-only" role="status" aria-live="polite">{announce}</div>

