<script lang="ts">
  import App from './App.svelte';
  import { i18n } from './lib/i18n.svelte';
</script>

<!-- Remount on a language change so every page rebuilds its labels. -->
{#key i18n.lang}
  <App />
{/key}
