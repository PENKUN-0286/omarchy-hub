<script lang="ts">
  import { t } from '../i18n.svelte';
  import { searchPages, type PageId } from '../pages';

  let { onselect, onclose }: { onselect: (id: PageId) => void; onclose: () => void } = $props();

  let query = $state('');
  let index = $state(0);
  const results = $derived(searchPages(query));

  function onkey(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose();
    else if (e.key === 'ArrowDown') { index = Math.min(index + 1, results.length - 1); e.preventDefault(); }
    else if (e.key === 'ArrowUp') { index = Math.max(index - 1, 0); e.preventDefault(); }
    else if (e.key === 'Enter' && results[index]) onselect(results[index].id);
  }

  function focus(node: HTMLInputElement) { node.focus(); }
</script>

<div class="backdrop" role="presentation" onclick={onclose}>
  <div class="palette" role="dialog" aria-label={t('設定を検索')} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={onkey}>
    <input use:focus bind:value={query} oninput={() => (index = 0)} placeholder={t('設定を検索…')} aria-label={t('検索')} />
    <ul role="listbox">
      {#each results as r, i}
        <li role="option" aria-selected={i === index}>
          <button class:active={i === index} onclick={() => onselect(r.id)}>{t(r.title)}</button>
        </li>
      {:else}
        <li class="muted" style="padding: 8px">{t('見つかりません')}</li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: #0008; display: flex; justify-content: center; padding-top: 12vh; }
  .palette { width: min(520px, 90vw); background: var(--bg); border: 1px solid var(--muted); border-radius: 10px; padding: 12px; align-self: flex-start; }
  input { width: 100%; }
  ul { list-style: none; margin: 8px 0 0; padding: 0; max-height: 50vh; overflow: auto; }
  li button { width: 100%; text-align: left; border: 0; background: transparent; }
  li button.active { background: var(--bg-light); }
</style>
