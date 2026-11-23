<script setup lang="ts">
import { ref } from "vue";
import copyIcon from "@phosphor-icons/core/assets/duotone/copy-duotone.svg?raw";
import checkIcon from "@phosphor-icons/core/assets/duotone/check-circle-duotone.svg?raw";

// the one-line install; the same command is on the Install page and in the README
const installCmd = "curl -fsSL https://raw.githubusercontent.com/cmdworks/tracewise/main/scripts/install.sh | sh";
const copied = ref(false);

async function copy() {
  try {
    await navigator.clipboard.writeText(installCmd);
    copied.value = true;
    setTimeout(() => (copied.value = false), 1800);
  } catch {
    // the command is on screen; copying is a convenience
  }
}
</script>

<template>
  <div class="install-line">
    <div class="cmd">
      <span class="p" aria-hidden="true">$</span>
      <code>{{ installCmd }}</code>
      <button type="button" class="copy" :aria-label="copied ? 'Copied' : 'Copy the install command'" @click="copy">
        <span aria-hidden="true" v-html="copied ? checkIcon : copyIcon" />
      </button>
      <span class="sr" role="status">{{ copied ? "Copied to the clipboard" : "" }}</span>
    </div>
    <p class="note"><slot>macOS, Apple silicon and Intel. No <code>sudo</code>. It asks how much to watch, then sets everything up.</slot></p>
  </div>
</template>

<style scoped>
.install-line {
  margin: 20px 0 0;
  max-width: 640px;
}
.cmd {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 6px 6px 14px;
  background: #14161b;
  border: 1px solid #2a2e38;
  border-radius: 12px;
}
.p {
  color: #e06324;
  user-select: none;
  font-family: var(--vp-font-family-mono);
}
.cmd code {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
  font-size: 12.5px;
  line-height: 1.5;
  background: none;
  color: #e6e8ee;
}
.copy {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  flex: none;
  border: 0;
  border-radius: 8px;
  background: transparent;
  cursor: pointer;
}
.copy:hover {
  background: #ffffff14;
}
.copy:focus-visible {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: 2px;
}
.copy span {
  display: inline-flex;
  width: 20px;
  height: 20px;
  color: #e06324;
}
.copy span :deep(svg) {
  width: 100%;
  height: 100%;
}
.note {
  margin: 8px 2px 0;
  font-size: 13px;
  color: var(--vp-c-text-3);
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
</style>
