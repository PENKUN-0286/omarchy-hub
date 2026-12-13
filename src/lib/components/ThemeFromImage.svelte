<script lang="ts">
  import { t } from '../i18n.svelte';
  import { asCmdError, backend } from '../backend';
  import { paletteFromPixels, type Palette } from '../palette';

  let { oncreated }: { oncreated: (name: string) => void } = $props();
  let name = $state('');
  let mode = $state<'dark' | 'light'>('dark');
  let palette = $state<Palette | null>(null);
  let pixels: Uint8ClampedArray | null = null;
  let message = $state('');
  let failed = $state(false);

  async function pick(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    message = ''; failed = false; palette = null;
    try {
      const bmp = await createImageBitmap(file);
      const scale = Math.min(1, 160 / Math.max(bmp.width, bmp.height));
      const c = document.createElement('canvas');
      c.width = Math.max(1, Math.round(bmp.width * scale));
      c.height = Math.max(1, Math.round(bmp.height * scale));
      c.getContext('2d')!.drawImage(bmp, 0, 0, c.width, c.height);
      pixels = c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data;
      if (!name) name = file.name.replace(/\.[^.]+$/, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40);
      build();
    } catch (err) { failed = true; message = t('画像を読み込めませんでした: {e}', { e: err instanceof Error ? err.message : String(err) }); }
  }
  function build() {
    if (!pixels) return;
    try { palette = paletteFromPixels(pixels, mode); } catch (e) { failed = true; message = (e as Error).message; palette = null; }
  }
  async function create() {
    if (!palette) return;
    message = ''; failed = false;
    try { await backend.themeCreate(name.trim(), mode, palette); oncreated(name.trim()); message = t('{name} を作成しました', { name: name.trim() }); }
    catch (e) { failed = true; message = asCmdError(e).message; }
  }
</script>

<h2>{t('画像からテーマを作る')}</h2>
<div class="card">
  <p class="muted">{t('画像の主な色から配色を作ります（壁紙は含まれません）。作成後は一覧から選んで色を微調整し、適用できます。')}</p>
  <label>{t('画像')} <input type="file" accept="image/*" onchange={pick} /></label>
  <label>{t('モード')}
    <select bind:value={mode} onchange={build}><option value="dark">{t('ダーク')}</option><option value="light">{t('ライト')}</option></select>
  </label>
  <label>{t('名前')} <input bind:value={name} placeholder="my-photo-theme" /></label>
  {#if palette}
    <div class="sw" role="img" aria-label={t('作られた配色の見本')}>
      {#each Object.entries(palette) as [k, v]}<span title={`${k} ${v}`} style:background={v}></span>{/each}
    </div>
    <button class="primary" onclick={create} disabled={!name.trim()}>{t('テーマを作成')}</button>
  {/if}
  {#if message}<p role="status" style:color={failed ? 'var(--red)' : undefined}>{message}</p>{/if}
</div>

<style>
  h2 { font-size: 14px; margin: 24px 0 6px; }
  .card { display: flex; flex-direction: column; gap: 10px; align-items: flex-start; }
  .sw { display: flex; flex-wrap: wrap; gap: 3px; }
  .sw span { width: 26px; height: 26px; border-radius: 4px; border: 1px solid var(--muted); }
</style>
