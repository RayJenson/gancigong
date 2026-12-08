<script setup lang="ts">
defineProps<{
  mode: 'flip' | 'en2zh' | 'zh2en' | 'spell' | 'listen2zh'
}>()
</script>

<template>
  <svg v-if="mode === 'flip'" viewBox="0 0 180 130" fill="none" aria-hidden="true">
    <rect x="40" y="36" width="66" height="74" rx="11" fill="#fff" stroke="currentColor" stroke-width="2.4" opacity=".55" transform="rotate(-9 73 73)" />
    <g transform="rotate(7 100 70)">
      <rect x="66" y="28" width="76" height="84" rx="12" fill="#fff" stroke="currentColor" stroke-width="2.8" />
      <path d="M80 50h48M80 62h32" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" opacity=".5" />
      <text x="104" y="94" text-anchor="middle" fill="currentColor" font-family="'Segoe UI', sans-serif" font-size="24" font-weight="700">Aa</text>
    </g>
    <path d="M52 104c-9-7-11-20-3-29" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" opacity=".75" />
    <path d="M45 82l3-7 7 3" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" opacity=".75" />
    <path d="M146 26l2.3 5.4 5.4.7-3.9 3.7 1 5.4-4.8-2.6-4.8 2.6 1-5.4-3.9-3.7 5.4-.7z" fill="var(--card-accent)" opacity=".85" />
    <circle cx="34" cy="42" r="3" fill="var(--card-accent)" opacity=".5" />
    <circle cx="152" cy="104" r="2.6" fill="currentColor" opacity=".25" />
  </svg>

  <svg v-else-if="mode === 'en2zh'" viewBox="0 0 180 130" fill="none" aria-hidden="true">
    <rect x="28" y="38" width="86" height="60" rx="10" fill="#fff" stroke="currentColor" stroke-width="2.6" />
    <path d="M42 54h38M42 66h26" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" opacity=".5" />
    <rect x="44" y="76" width="46" height="15" rx="7.5" fill="currentColor" opacity=".12" />
    <text x="67" y="87" text-anchor="middle" fill="currentColor" font-family="'Microsoft YaHei UI', sans-serif" font-size="8.5" font-weight="600">正确释义</text>
    <circle cx="118" cy="72" r="23" fill="#fff" stroke="currentColor" stroke-width="3" />
    <circle cx="118" cy="72" r="16" fill="var(--card-soft)" />
    <path d="M118 60a12 12 0 0 1 10 6" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" opacity=".7" />
    <path d="M134 89l16 16" stroke="currentColor" stroke-width="7.5" stroke-linecap="round" />
    <path d="M150 30l2.3 5.4 5.4.7-3.9 3.7 1 5.4-4.8-2.6-4.8 2.6 1-5.4-3.9-3.7 5.4-.7z" fill="var(--card-accent)" opacity=".85" />
    <circle cx="160" cy="106" r="3" fill="var(--card-accent)" opacity=".45" />
    <circle cx="32" cy="112" r="2.4" fill="currentColor" opacity=".22" />
  </svg>

  <svg v-else-if="mode === 'zh2en'" viewBox="0 0 180 130" fill="none" aria-hidden="true">
    <g transform="rotate(-7 68 78)">
      <rect x="36" y="46" width="55" height="66" rx="10" fill="#fff" stroke="currentColor" stroke-width="2.6" />
      <text x="63.5" y="88" text-anchor="middle" fill="currentColor" font-family="'Microsoft YaHei UI', sans-serif" font-size="22" font-weight="700">中</text>
    </g>
    <g transform="rotate(8 118 62)">
      <rect x="94" y="28" width="55" height="66" rx="10" fill="#fff" stroke="currentColor" stroke-width="2.6" />
      <text x="121.5" y="68" text-anchor="middle" fill="currentColor" font-family="'Segoe UI', sans-serif" font-size="19" font-weight="700">En</text>
    </g>
    <path d="M60 112c20 9 42 9 62-2" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" opacity=".7" />
    <path d="M116 106l7 4-6 5" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" opacity=".7" />
    <path d="M120 32c-20-9-42-9-62 2" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" opacity=".7" />
    <path d="M64 38l-7-4 6-5" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" opacity=".7" />
    <path d="M160 26l2.2 5.2 5.2.6-3.7 3.6.9 5.2-4.6-2.5-4.6 2.5.9-5.2-3.7-3.6 5.2-.6z" fill="var(--card-accent)" opacity=".85" />
    <circle cx="26" cy="34" r="2.8" fill="var(--card-accent)" opacity=".45" />
  </svg>

  <svg v-else-if="mode === 'spell'" viewBox="0 0 180 130" fill="none" aria-hidden="true">
    <rect x="24" y="72" width="132" height="46" rx="11" fill="#fff" stroke="currentColor" stroke-width="2.6" />
    <g fill="currentColor" opacity=".16">
      <rect x="34" y="82" width="12" height="10" rx="3" />
      <rect x="50" y="82" width="12" height="10" rx="3" />
      <rect x="66" y="82" width="12" height="10" rx="3" />
      <rect x="82" y="82" width="12" height="10" rx="3" />
      <rect x="98" y="82" width="12" height="10" rx="3" />
      <rect x="114" y="82" width="12" height="10" rx="3" />
      <rect x="130" y="82" width="16" height="10" rx="3" />
      <rect x="42" y="98" width="72" height="10" rx="3" />
      <rect x="120" y="98" width="26" height="10" rx="3" />
    </g>
    <g transform="rotate(-8 52 44)">
      <rect x="38" y="30" width="28" height="28" rx="8" fill="#fff" stroke="currentColor" stroke-width="2.4" />
      <text x="52" y="50" text-anchor="middle" fill="currentColor" font-family="'Segoe UI', sans-serif" font-size="15" font-weight="700">A</text>
    </g>
    <g transform="rotate(6 90 34)">
      <rect x="76" y="20" width="28" height="28" rx="8" fill="#fff" stroke="currentColor" stroke-width="2.4" />
      <text x="90" y="40" text-anchor="middle" fill="currentColor" font-family="'Segoe UI', sans-serif" font-size="15" font-weight="700">b</text>
    </g>
    <g transform="rotate(-5 128 46)">
      <rect x="114" y="32" width="28" height="28" rx="8" fill="#fff" stroke="currentColor" stroke-width="2.4" />
      <text x="128" y="52" text-anchor="middle" fill="currentColor" font-family="'Segoe UI', sans-serif" font-size="15" font-weight="700">c</text>
    </g>
    <path d="M156 26l2.2 5.2 5.2.6-3.7 3.6.9 5.2-4.6-2.5-4.6 2.5.9-5.2-3.7-3.6 5.2-.6z" fill="var(--card-accent)" opacity=".85" />
    <circle cx="30" cy="30" r="2.8" fill="var(--card-accent)" opacity=".45" />
  </svg>

  <svg v-else viewBox="0 0 180 130" fill="none" aria-hidden="true">
    <path d="M42 80v-7a48 48 0 0 1 96 0v7" stroke="currentColor" stroke-width="3" stroke-linecap="round" />
    <rect x="32" y="72" width="22" height="34" rx="9" fill="#fff" stroke="currentColor" stroke-width="2.6" />
    <rect x="126" y="72" width="22" height="34" rx="9" fill="#fff" stroke="currentColor" stroke-width="2.6" />
    <rect x="38" y="78" width="10" height="22" rx="5" fill="var(--card-soft)" />
    <rect x="132" y="78" width="10" height="22" rx="5" fill="var(--card-soft)" />
    <path d="M152 64c6 8 6 20 0 28M159 57c10 13 10 31 0 44" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" opacity=".45" />
    <rect x="68" y="86" width="44" height="22" rx="11" fill="#fff" stroke="currentColor" stroke-width="2.4" />
    <text x="90" y="101" text-anchor="middle" fill="currentColor" font-family="'Microsoft YaHei UI', sans-serif" font-size="11" font-weight="600">中</text>
    <path d="M160 26l2.2 5.2 5.2.6-3.7 3.6.9 5.2-4.6-2.5-4.6 2.5.9-5.2-3.7-3.6 5.2-.6z" fill="var(--card-accent)" opacity=".85" />
    <circle cx="24" cy="40" r="2.8" fill="var(--card-accent)" opacity=".45" />
  </svg>
</template>

<style scoped>
svg {
  display: block;
  width: 100%;
  height: 100%;
  overflow: visible;
}
</style>
