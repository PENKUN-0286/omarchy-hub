<script lang="ts">
  import { t } from '../i18n.svelte';
  const lineKind = (l: string) => (l.startsWith('+++') || l.startsWith('---') ? 'meta' : l.startsWith('@@') ? 'hunk' : l.startsWith('+') ? 'add' : l.startsWith('-') ? 'del' : '');
  // Shared "review the diff, then apply" flow. Nothing is written until Apply is pressed.
  import { tick } from 'svelte';
  import { asCmdError, backend, type CmdError, type Edits } from '../backend';

  interface Props {
    edits?: Edits;
    onapplied: () => void;
    /** Defaults target shell.json; other pages (themes) pass their own. */
    plan?: () => Promise<{ diff: string; noop: boolean }>;
    apply?: (overwrite: boolean) => Promise<string | null>;
    adopt?: () => Promise<void>;
  }
  let { edits = {}, onapplied, plan: planFn, apply: applyFn, adopt: adoptFn }: Props = $props();

  let diff = $state<string | null>(null);
  let noop = $state(false);
  let error = $state<CmdError | null>(null);
  let done = $state<string | null>(null);
  let applyBtn = $state<HTMLButtonElement>();
  let reviewBtn = $state<HTMLButtonElement>();

  async function review() {
    error = null; done = null;
    try {
      const plan = await (planFn ? planFn() : backend.shellPlan(edits));
      diff = plan.diff; noop = plan.noop;
      // The button that was just pressed may have been removed; keep keyboard focus useful.
      await tick();
      (noop ? reviewBtn : applyBtn)?.focus();
    } catch (e) { error = asCmdError(e); }
  }

  async function apply(overwrite = false) {
    error = null;
    try {
      const id = await (applyFn ? applyFn(overwrite) : backend.shellApply(edits, overwrite));
      done = id ? t('適用しました（履歴: {id}）', { id }) : t('変更はありません');
      diff = null;
      onapplied();
      await tick();
      reviewBtn?.focus();
    } catch (e) { error = asCmdError(e); }
  }

  async function adoptAndReview() {
    await (adoptFn ? adoptFn() : backend.adoptExternal());
    await review();
  }
</script>

<div class="card">
  <button bind:this={reviewBtn} onclick={review}>{t('変更を確認')}</button>

  {#if diff !== null}
    {#if noop}
      <p class="muted">{t('変更はありません。')}</p>
    {:else}
      <pre aria-label={t('差分')}>{#each diff.replace(/\n$/, '').split('\n') as line}<span class="ln {lineKind(line)}">{line}
</span>{/each}</pre>
      <button bind:this={applyBtn} class="primary" onclick={() => apply(false)}>{t('適用')}</button>
      <button onclick={async () => { diff = null; await tick(); reviewBtn?.focus(); }}>{t('キャンセル')}</button>
    {/if}
  {/if}

  {#if error?.code === 'drift'}
    <div role="alert">
      <p>{t('設定ファイルが本アプリの外で編集されています。')}</p>
      <button onclick={adoptAndReview}>{t('外部の変更を取り込む')}</button>
      <button class="danger" onclick={() => apply(true)}>{t('上書き')}</button>
      <button onclick={() => (error = null)}>{t('キャンセル')}</button>
    </div>
  {:else if error}
    <p role="alert" style="color: var(--red)">{error.message}</p>
  {/if}

  {#if done}<p style="color: var(--green)">{done}</p>{/if}
</div>

<style>
  .ln.add { color: color-mix(in srgb, var(--green) 60%, var(--fg)); }
  .ln.del { color: color-mix(in srgb, var(--red) 70%, var(--fg)); }
  .ln.hunk, .ln.meta { color: var(--text-muted); }
</style>
