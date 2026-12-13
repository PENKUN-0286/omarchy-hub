<script lang="ts">
  import { t } from '../i18n.svelte';
  import { tick } from 'svelte';
  import { asCmdError, backend, type CmdError, type PluginInfo, type ShellState, type WidgetObj } from '../backend';
  import ChangePanel from '../components/ChangePanel.svelte';
  import { addWidget, cloneLayout, moveWidget, parseOptionValue, removeWidget, replaceWidget, sameLayout, stepWidget, type Layout, type Slot } from '../layout';

  const SECTION_LABEL: Record<string, string> = {
    left: t('左'), centerBegin: t('中央（前）'), center: t('中央'), centerEnd: t('中央（後）'), right: t('右'), tray: t('トレイ')
  };
  const BACKGROUND_LABEL: Record<string, string> = { none: t('なし（透明）'), opaque: t('不透明'), glassy: t('ガラス') };

  type Chip = { uid: number; w: WidgetObj };
  let nextUid = 1;
  const chipOf = (w: WidgetObj): Chip => ({ uid: nextUid++, w });

  let shell = $state<ShellState | null>(null);
  let plugins = $state<PluginInfo[]>([]);
  let position = $state('top');
  let background = $state('none');
  let order = $state<string[]>([]);
  let original = $state<Layout<WidgetObj>>({});
  let layout = $state<Layout<Chip>>({});
  let dragging = $state<Slot | null>(null);
  let overSection = $state<string | null>(null);
  let announce = $state('');
  let addId = $state('');
  let addSection = $state('right');
  let selected = $state<number | null>(null);
  let newKey = $state('');
  let newValue = $state('');
  let message = $state('');
  let error = $state<CmdError | null>(null);
  let busy = $state(false);

  async function load() {
    shell = await backend.shellGet();
    position = shell.barPosition;
    background = shell.barBackground;
    order = shell.barLayout.map((s) => s.name);
    const fresh = $state.snapshot(shell.barLayout) as { name: string; widgets: WidgetObj[] }[];
    original = Object.fromEntries(fresh.map((s) => [s.name, s.widgets.map((w) => structuredClone(w))]));
    layout = Object.fromEntries(fresh.map((s) => [s.name, s.widgets.map((w) => chipOf(structuredClone(w)))]));
    selected = null;
    plugins = await backend.pluginsList().catch(() => []);
  }
  $effect(() => { load(); });

  const nameOf = (id: string) => plugins.find((p) => p.id === id)?.name ?? id;
  const plain = (l: Layout<Chip>): Layout<WidgetObj> => Object.fromEntries(Object.entries(l).map(([k, v]) => [k, v.map((c) => $state.snapshot(c.w) as WidgetObj)]));
  const used = $derived(new Set(Object.values(layout).flat().map((c) => c.w.id)));
  const available = $derived(plugins.filter((p) => p.kinds.includes('bar-widget') && !used.has(p.id)));
  const bars = $derived(plugins.filter((p) => p.kinds.includes('bar')));
  const dirty = $derived(!sameLayout(plain(layout), original));
  const edits = $derived({ barPosition: position, ...(dirty ? { barWidgets: plain(layout) } : {}) });
  const selectedSlot = $derived.by(() => {
    if (selected === null) return null;
    for (const [section, list] of Object.entries(layout)) {
      const index = list.findIndex((c) => c.uid === selected);
      if (index >= 0) return { section, index, chip: list[index] };
    }
    return null;
  });

  function say(msg: string) { announce = msg; }
  async function focusChip(slot: Slot) {
    await tick();
    document.querySelector<HTMLElement>(`[data-section="${slot.section}"][data-index="${slot.index}"]`)?.focus();
  }

  // --- drag and drop (mouse) ---
  function dropIndex(e: DragEvent, container: HTMLElement): number {
    const chips = [...container.querySelectorAll<HTMLElement>('[data-index]')];
    for (const c of chips) {
      const r = c.getBoundingClientRect();
      if (e.clientY < r.bottom && e.clientX < r.left + r.width / 2) return Number(c.dataset.index);
    }
    return chips.length;
  }
  function onDragStart(e: DragEvent, section: string, index: number) {
    dragging = { section, index };
    e.dataTransfer?.setData('text/plain', layout[section][index].w.id);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
  }
  function onDragOver(e: DragEvent, section: string) {
    if (!dragging) return;
    e.preventDefault();
    overSection = section;
  }
  function onDrop(e: DragEvent, section: string) {
    if (!dragging) return;
    e.preventDefault();
    const to = { section, index: dropIndex(e, e.currentTarget as HTMLElement) };
    const id = layout[dragging.section][dragging.index].w.id;
    layout = moveWidget(layout, dragging, to);
    say(t('{name} を {section} に移動しました', { name: nameOf(id), section: SECTION_LABEL[section] ?? section }));
    dragging = null; overSection = null;
  }
  function onDragEnd() { dragging = null; overSection = null; }

  // --- keyboard ---
  async function onKey(e: KeyboardEvent, section: string, index: number) {
    const at = { section, index };
    if (e.key === 'Enter' && !e.altKey) {
      e.preventDefault();
      selected = layout[section][index].uid;
      say(t('{name} の設定を開きました', { name: nameOf(layout[section][index].w.id) }));
      return;
    }
    if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      say(t('{name} を削除しました', { name: nameOf(layout[section][index].w.id) }));
      layout = removeWidget(layout, at);
      await focusChip({ section, index: Math.max(0, Math.min(index, layout[section].length - 1)) });
      return;
    }
    if (!e.altKey) return;
    const dir = ({ ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' } as const)[e.key as 'ArrowLeft'];
    if (!dir) return;
    e.preventDefault();
    const step = stepWidget(layout, order, at, dir);
    if (!step) return;
    layout = step.layout;
    say(t('{name} を {section} の {n} 番目に移動しました', { name: nameOf(layout[step.to.section][step.to.index].w.id), section: SECTION_LABEL[step.to.section] ?? step.to.section, n: step.to.index + 1 }));
    await focusChip(step.to);
  }

  function add() {
    if (!addId) return;
    layout = addWidget(layout, addSection, chipOf({ id: addId }));
    say(t('{name} を追加しました', { name: nameOf(addId) }));
    addId = '';
  }
  function remove(section: string, index: number) {
    say(t('{name} を削除しました', { name: nameOf(layout[section][index].w.id) }));
    layout = removeWidget(layout, { section, index });
  }

  // --- per-widget options ---
  function setOption(key: string, value: unknown) {
    const s = selectedSlot; if (!s) return;
    layout = replaceWidget(layout, s, { uid: s.chip.uid, w: { ...s.chip.w, [key]: value } });
  }
  function deleteOption(key: string) {
    const s = selectedSlot; if (!s) return;
    const { [key]: _gone, ...rest } = s.chip.w;
    layout = replaceWidget(layout, s, { uid: s.chip.uid, w: rest as WidgetObj });
  }
  function addOption() {
    const k = newKey.trim();
    if (!k || k === 'id') return;
    setOption(k, parseOptionValue(newValue));
    newKey = ''; newValue = '';
  }
  const optionKeys = (w: WidgetObj) => Object.keys(w).filter((k) => k !== 'id');

  // --- actions that go through the Omarchy CLI (applied at once, saved to history) ---
  async function cli(fn: () => Promise<unknown>, okMessage: string) {
    busy = true; error = null; message = '';
    try { await fn(); message = okMessage; await load(); }
    catch (e) { error = asCmdError(e); if (error.code === 'drift') error = { ...error, message: t('設定ファイルが本アプリの外で編集されています。いったん読み込み直してください（ページを開き直す）。') }; }
    finally { busy = false; }
  }
  const applyBackground = () => cli(() => backend.barSetBackground(background), t('バーの背景を {name} にしました', { name: BACKGROUND_LABEL[background] ?? background }));
  const useBar = (id: string) => cli(() => backend.barUse(id), t('{name} をバーにしました', { name: nameOf(id) }));
  const openSource = () => backend.sourceOpen('shell').then(() => { message = t('設定ファイルをエディタで開きました'); }).catch((e) => { error = asCmdError(e); });
</script>

<h1>{t('メニューバー')}</h1>
<p class="muted">{t('ウィジェットはドラッグして並べ替えできます。キーボードでは項目にフォーカスして Alt+矢印（左右＝並び替え、上下＝別の領域へ）、Enter で設定、Delete で削除します。')}</p>

{#if shell}
  {#if shell.customized}<p class="muted">{t('このファイルはカスタマイズ済みです。Omarchy の更新で追加された新しい既定値は自動では反映されません。')}</p>{/if}
  {#if message}<p role="status" style="color: var(--green)">{message}</p>{/if}
  {#if error}<p role="alert" style="color: var(--red)">{error.message}</p>{/if}

  <div class="card row">
    <label>{t('位置')}
      <select bind:value={position}>
        {#each ['top', 'bottom', 'left', 'right'] as p}<option value={p}>{p}</option>{/each}
      </select>
    </label>
    <label>{t('背景')}
      <select bind:value={background} disabled={busy}>
        {#each ['none', 'opaque', 'glassy'] as b}<option value={b}>{BACKGROUND_LABEL[b]}</option>{/each}
      </select>
    </label>
    <button onclick={applyBackground} disabled={busy || background === shell.barBackground}>{t('背景を適用')}</button>
    <span class="muted">{t('背景はすぐ反映されます（ぼかしの設定も同時に更新）')}</span>
    <button onclick={openSource}>{t('設定ファイルを開く')}</button>
  </div>

  {#if bars.length > 1}
    <div class="card">
      <h2>{t('バーの種類（同時に使えるのは1つ）')}</h2>
      <div role="radiogroup" aria-label={t('バーの種類')} class="row">
        {#each bars as b (b.id)}
          <label class="bar-choice">
            <input type="radio" name="bar-plugin" checked={shell.barPlugin === b.id} disabled={busy || !b.enabled}
              onchange={() => useBar(b.id)} />
            {b.name} <span class="muted">{b.id}</span>{#if !b.enabled}<span class="muted">{t('（無効）')}</span>{/if}
          </label>
        {/each}
      </div>
    </div>
  {:else if bars.length === 1}
    <p class="muted">{t('バー')}: {bars[0].name} {t('（他にバーのプラグインはありません）')}</p>
  {/if}

  <div class="sections">
    {#each order as section (section)}
      <section class="card" aria-label={SECTION_LABEL[section] ?? section}>
        <h2>{SECTION_LABEL[section] ?? section}</h2>
        <div
          class="lane"
          class:over={overSection === section}
          role="group"
          ondragover={(e) => onDragOver(e, section)}
          ondragleave={() => (overSection = null)}
          ondrop={(e) => onDrop(e, section)}
        >
          {#each layout[section] ?? [] as chip, i (chip.uid)}
            <div
              class="chip"
              class:dragging={dragging?.section === section && dragging.index === i}
              class:selected={selected === chip.uid}
              role="button"
              aria-roledescription={t('並べ替え可能なウィジェット')}
              tabindex="0"
              draggable="true"
              data-section={section}
              data-index={i}
              title={chip.w.id}
              ondragstart={(e) => onDragStart(e, section, i)}
              ondragend={onDragEnd}
              onclick={() => (selected = chip.uid)}
              onkeydown={(e) => onKey(e, section, i)}
            >
              <span>{nameOf(chip.w.id)}</span>
              {#if optionKeys(chip.w).length}<span class="muted dot" title={t('設定あり')}>●</span>{/if}
              <button class="x" tabindex="-1" aria-label={t('{name} を削除', { name: nameOf(chip.w.id) })} onclick={(e) => { e.stopPropagation(); remove(section, i); }}>×</button>
            </div>
          {:else}
            <span class="muted empty">{t('ここにドロップ')}</span>
          {/each}
        </div>
      </section>
    {/each}
  </div>

  {#if selectedSlot}
    {@const w = selectedSlot.chip.w}
    <div class="card" aria-label={t('ウィジェットの設定')}>
      <h2>{t('{name} の設定', { name: nameOf(w.id) })} <span class="muted">{w.id}</span></h2>
      {#each optionKeys(w) as key (key)}
        <div class="opt">
          <label for={`opt-${key}`}>{key}</label>
          {#if typeof w[key] === 'boolean'}
            <input id={`opt-${key}`} type="checkbox" checked={w[key] as boolean} onchange={(e) => setOption(key, (e.currentTarget as HTMLInputElement).checked)} />
          {:else if typeof w[key] === 'number'}
            <input id={`opt-${key}`} type="number" value={w[key] as number} oninput={(e) => { const n = (e.currentTarget as HTMLInputElement).valueAsNumber; if (!Number.isNaN(n)) setOption(key, n); }} />
          {:else if typeof w[key] === 'string'}
            <input id={`opt-${key}`} value={w[key] as string} oninput={(e) => setOption(key, (e.currentTarget as HTMLInputElement).value)} />
          {:else}
            <code id={`opt-${key}`} class="muted">{JSON.stringify(w[key])}</code>
            <span class="muted">{t('（入れ子の値は表示のみ。設定ファイルで編集してください）')}</span>
          {/if}
          <button onclick={() => deleteOption(key)} aria-label={t('{name} を削除', { name: key })}>{t('削除')}</button>
        </div>
      {:else}
        <p class="muted">{t('このウィジェットに個別の設定はありません。')}</p>
      {/each}
      <div class="opt">
        <input bind:value={newKey} placeholder={t('キー（例: format）')} aria-label={t('追加するキー')} />
        <input bind:value={newValue} placeholder={t('値（true / false / 数値 / 文字列）')} aria-label={t('追加する値')} />
        <button onclick={addOption} disabled={!newKey.trim() || newKey.trim() === 'id'}>{t('設定を追加')}</button>
      </div>
      <button onclick={() => (selected = null)}>{t('閉じる')}</button>
    </div>
  {/if}

  <div class="card">
    <label>{t('ウィジェットを追加')}
      <select bind:value={addId}>
        <option value="">{t('選択…')}</option>
        {#each available as p}<option value={p.id}>{p.name}{p.enabled ? '' : t('（無効）')}</option>{/each}
      </select>
    </label>
    <label>{t('領域')}
      <select bind:value={addSection}>
        {#each order as s}<option value={s}>{SECTION_LABEL[s] ?? s}</option>{/each}
      </select>
    </label>
    <button onclick={add} disabled={!addId}>{t('追加')}</button>
  </div>

  <div class="sr-only" role="status" aria-live="polite">{announce}</div>
  <ChangePanel {edits} onapplied={load} />
{/if}

<style>
  .sections { display: grid; grid-template-columns: 1fr; gap: 0; }
  h2 { font-size: 12px; margin: 0 0 8px; color: var(--text-muted); font-weight: 600; }
  .card { margin: 8px 0; }
  .row { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  .bar-choice { display: inline-flex; gap: 6px; align-items: center; }
  .lane { display: flex; flex-wrap: wrap; gap: 6px; min-height: 36px; padding: 4px; border: 1px dashed var(--muted); border-radius: 8px; align-items: center; }
  .lane.over { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .chip { display: inline-flex; align-items: center; gap: 6px; padding: 4px 6px 4px 10px; background: var(--bg-dark); border: 1px solid var(--muted); border-radius: 6px; cursor: grab; user-select: none; }
  .chip.selected { border-color: var(--accent); }
  .chip.dragging { opacity: 0.4; }
  .chip .x { border: 0; padding: 0 6px; background: transparent; color: var(--text-muted); }
  .dot { font-size: 8px; }
  .empty { padding: 0 6px; }
  .opt { display: flex; gap: 8px; align-items: center; margin: 6px 0; flex-wrap: wrap; }
  .opt label { min-width: 110px; font-family: ui-monospace, monospace; font-size: 12px; }
  .opt input:not([type='checkbox']) { min-width: 160px; }
  .sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
  label { margin-right: 12px; }
</style>
