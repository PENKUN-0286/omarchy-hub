<script lang="ts">
  import { backend, asCmdError, type CmdError, type DefaultApp } from '../backend';

  const LABELS: Record<string, string> = { browser: 'ブラウザ', editor: 'エディタ', terminal: 'ターミナル' };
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
      announce = `${LABELS[app.kind] ?? app.kind} を ${value} にしました`;
    } catch (e) { error = asCmdError(e); }
    finally { busy = false; await load(); rev += 1; }
  }
</script>

<h1>デフォルトアプリ</h1>
<p class="muted">選ぶとすぐ反映されます（<code>omarchy default</code> を呼び出します。XDG の既定アプリも同時に更新されます）。</p>

{#if error}
  <div role="alert" class="card"><p style="color: var(--red)">{error.message}</p><button onclick={() => (error = null)}>閉じる</button></div>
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

