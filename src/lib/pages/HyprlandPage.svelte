<script lang="ts">
  import { asCmdError, backend } from '../backend';
  import SourceLink from '../components/SourceLink.svelte';

  const FILES = [
    { name: 'input', label: '入力 (input.lua)' },
    { name: 'looknfeel', label: '見た目 (looknfeel.lua)' },
    { name: 'bindings', label: 'キーバインド (bindings.lua)' },
    { name: 'monitors', label: 'モニター (monitors.lua)' },
    { name: 'autostart', label: '自動起動 (autostart.lua)' }
  ];
  let name = $state('input');
  let text = $state('');
  let error = $state('');

  $effect(() => {
    const n = name;
    error = '';
    backend.hyprFileRead(n).then((t) => (text = t)).catch((e) => { text = ''; error = asCmdError(e).message; });
  });

  const lines = $derived(text.split('\n'));
  const active = $derived(lines.filter((l) => l.trim() && !l.trim().startsWith('--')).length);
</script>

<h1>入力・見た目（Hyprland）</h1>
<p class="muted">これらは手で書く Lua ファイルなので、本アプリでは編集せず内容の表示だけを行います。変更はエディタで行ってください（保存すると Hyprland が自動で読み直します）。</p>

<div class="card tools">
  <label>ファイル
    <select bind:value={name}>{#each FILES as f}<option value={f.name}>{f.label}</option>{/each}</select>
  </label>
  <SourceLink source={`hypr:${name}`} label="エディタで開く" />
  <span class="muted">有効な行: {active}</span>
</div>

{#if error}<p role="alert" style="color: var(--red)">{error}</p>{/if}
{#if text}
  <pre class="code" aria-label={`${name}.lua の内容`}>{#each lines as l}<span class:comment={l.trim().startsWith('--')}>{l}
</span>{/each}</pre>
{:else if !error}
  <p class="muted">このファイルはまだありません。</p>
{/if}

<style>
  .tools { display: flex; gap: 16px; align-items: center; flex-wrap: wrap; }
  .code { background: var(--bg-dark); padding: 12px; border-radius: 6px; overflow: auto; font-size: 12px; line-height: 1.5; }
  .comment { color: var(--text-muted); }
</style>
