<script setup lang="ts">
import { nextTick, ref } from "vue";

// Tabs as in the ARIA pattern: arrow keys, Home and End move between them; every panel stays in the page (v-show), so search and links to it work.
// Panels are the slots tab0, tab1, ...; `small` is the lighter style used inside a panel.
const props = defineProps<{ labels: string[]; icons?: string[]; small?: boolean; start?: number }>();
const active = ref(props.start ?? 0);
const buttons = ref<HTMLButtonElement[]>([]);
const uid = Math.random().toString(36).slice(2, 8);

async function onKey(e: KeyboardEvent, i: number) {
  const n = props.labels.length;
  const next = e.key === "ArrowRight" ? i + 1 : e.key === "ArrowLeft" ? i - 1 : e.key === "Home" ? 0 : e.key === "End" ? n - 1 : null;
  if (next === null) return;
  e.preventDefault();
  active.value = (next + n) % n;
  await nextTick();
  buttons.value[active.value]?.focus();
}
</script>

<template>
  <div class="tabs" :class="{ small }">
    <div class="tablist" role="tablist">
      <button
        v-for="(l, i) in labels"
        :key="l"
        :ref="(el) => (buttons[i] = el as HTMLButtonElement)"
        :id="`t-${uid}-${i}`"
        role="tab"
        type="button"
        :aria-selected="active === i"
        :aria-controls="`p-${uid}-${i}`"
        :tabindex="active === i ? 0 : -1"
        :class="{ on: active === i }"
        @click="active = i"
        @keydown="onKey($event, i)"
      >
        <span v-if="icons?.[i]" class="ico" aria-hidden="true" v-html="icons[i]" />
        {{ l }}
      </button>
    </div>
    <div v-for="(l, i) in labels" v-show="active === i" :id="`p-${uid}-${i}`" :key="l" role="tabpanel" :aria-labelledby="`t-${uid}-${i}`" tabindex="0" class="panel">
      <slot :name="`tab${i}`" />
    </div>
  </div>
</template>

<style scoped>
.tablist {
  display: inline-flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 4px;
  margin-bottom: 20px;
  background: var(--vp-c-bg-soft);
  border: 1px solid var(--vp-c-divider);
  border-radius: 12px;
}
.small .tablist {
  margin-bottom: 14px;
  padding: 3px;
  border-radius: 10px;
}
button {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-height: 44px;
  padding: 0 16px;
  border: 0;
  border-radius: 9px;
  background: transparent;
  color: var(--vp-c-text-2);
  font: inherit;
  font-weight: 600;
  cursor: pointer;
  transition: background 0.15s, color 0.15s;
}
.small button {
  min-height: 36px;
  padding: 0 12px;
  font-size: 14px;
}
button:hover {
  color: var(--vp-c-text-1);
}
button.on {
  background: var(--vp-c-bg);
  color: var(--vp-c-text-1);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.25);
}
button:focus-visible,
.panel:focus-visible {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: 2px;
}
.ico {
  display: inline-flex;
  width: 20px;
  height: 20px;
  color: var(--vp-c-brand-3);
}
.ico :deep(svg) {
  width: 100%;
  height: 100%;
}
.panel {
  border-radius: 12px;
}
@media (max-width: 480px) {
  .tablist {
    display: flex;
    width: 100%;
  }
  button {
    flex: 1;
    justify-content: center;
    padding: 0 8px;
    white-space: nowrap;
  }
}
@media (prefers-reduced-motion: reduce) {
  button {
    transition: none;
  }
}
</style>
