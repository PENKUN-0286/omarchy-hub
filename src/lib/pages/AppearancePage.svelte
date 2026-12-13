<script lang="ts">
  import { t } from '../i18n.svelte';
  import { backend, type AppearanceEdits, type AppearanceField } from '../backend';
  import ChangePanel from '../components/ChangePanel.svelte';

  let fields = $state<AppearanceField[]>([]);
  // Current form value per field, and whether the user asked to drop the override.
  let values = $state<Record<string, string>>({});
  let reset = $state<Record<string, boolean>>({});

  async function load() {
    fields = await backend.appearanceGet();
    values = Object.fromEntries(fields.map((f) => [f.id, f.value]));
    reset = {};
  }
  $effect(() => { load(); });

  const edits = $derived.by(() => {
    const e: AppearanceEdits = {};
    for (const f of fields) {
      if (reset[f.id]) { if (f.overridden) e[f.id] = null; }
      else if (String(values[f.id]) !== f.value) e[f.id] = String(values[f.id]);
    }
    return e;
  });
</script>

<h1>{t('外観')}</h1>
<p class="muted">{t('テーマの上に重ねる上書きです（~/.config/omarchy/shell.toml）。変えた項目だけが書き込まれ、すぐ反映されます。テーマを切り替えても残ります。')}</p>

<div class="group">
  {#each fields as f (f.id)}
    <div class="row">
      <label class="grow" for={`a-${f.id}`}>{t(f.label)}{#if f.overridden}<span class="tag">{t('上書き中')}</span>{/if}</label>
      {#if f.overridden}
        <label class="muted reset"><input type="checkbox" bind:checked={reset[f.id]} /> {t('既定に戻す')}</label>
      {/if}
      {#if f.kind === 'bool'}
        <input id={`a-${f.id}`} type="checkbox" disabled={reset[f.id]} checked={values[f.id] === 'true'} onchange={(e) => (values[f.id] = (e.currentTarget as HTMLInputElement).checked ? 'true' : 'false')} />
      {:else}
        <input id={`a-${f.id}`} type="number" min={f.min} max={f.max} step={f.step} disabled={reset[f.id]} bind:value={values[f.id]} />
      {/if}
    </div>
  {/each}
</div>

<ChangePanel
  plan={() => backend.appearancePlan(edits)}
  apply={(o) => backend.appearanceApply(edits, o)}
  adopt={() => backend.appearanceAdopt()}
  onapplied={load}
/>

<style>
  input[type='number'] { width: 90px; text-align: right; }
  .reset { display: inline-flex; align-items: center; gap: 8px; font-size: 12px; }
  .tag { margin-left: 8px; font-size: 11px; padding: 1px 7px; background: var(--fill); border-radius: 999px; color: var(--text-muted); }
</style>
