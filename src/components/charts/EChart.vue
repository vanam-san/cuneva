<script setup lang="ts">
import type { EChartsOption } from 'echarts'
import { init } from 'echarts/core'
import { useEventListener } from '@vueuse/core'
import { computed, onBeforeUnmount, ref } from 'vue'
import VChart from 'vue-echarts'
import '@/lib/echarts'
import type { ChartTheme } from '@/composables/useChartTheme'
import { downloadDataUrl, downloadText } from '@/lib/export'

const props = withDefaults(
  defineProps<{
    option: EChartsOption
    theme: ChartTheme
    height?: string
    label: string
  }>(),
  { height: '360px' },
)

const chart = ref<InstanceType<typeof VChart>>()
const root = ref<HTMLElement>()

// ECharts closes its popup when the mouse leaves the chart. A finger never "leaves", so on a
// touch screen it stayed open: close it on a tap elsewhere, on scrolling, and after a while.
const POPUP_MS = 4000
let popupMayBeOpen = false
let popupTimer: ReturnType<typeof setTimeout> | undefined
let scrolling = false

function closePopup() {
  clearTimeout(popupTimer)
  if (!popupMayBeOpen) return
  popupMayBeOpen = false
  chart.value?.dispatchAction({ type: 'hideTip' })
  // The line or band that marks the point on the axis.
  chart.value?.dispatchAction({ type: 'updateAxisPointer', currTrigger: 'leave' })
}

function onPointer(e: PointerEvent) {
  if (e.type === 'pointerdown') scrolling = false
  opened(e.pointerType === 'touch')
}

function opened(touch: boolean) {
  popupMayBeOpen = true
  clearTimeout(popupTimer)
  if (touch) popupTimer = setTimeout(closePopup, POPUP_MS)
}

function onScroll() {
  scrolling = true
  closePopup()
}

// A swipe that starts on the chart scrolls the page, yet the chart still gets the finger's
// moves and opens its popup again: close it once more when the finger lifts.
function onTouchEnd() {
  if (scrolling) closePopup()
}

useEventListener(document, 'pointerdown', (e) => {
  if (!root.value?.contains(e.target as Node)) closePopup()
}, { capture: true, passive: true })
useEventListener(document, 'scroll', onScroll, { capture: true, passive: true })
onBeforeUnmount(() => clearTimeout(popupTimer))

/** Base styling from design tokens; the caller's option wins on conflicts. */
const merged = computed<EChartsOption>(() => {
  const t = props.theme
  const axisCommon = {
    axisLine: { lineStyle: { color: t.border } },
    axisTick: { lineStyle: { color: t.border } },
    axisLabel: { color: t.muted },
    splitLine: { lineStyle: { color: t.border, type: 'dashed' as const } },
    nameTextStyle: { color: t.muted },
  }
  const withAxis = (axis: unknown) =>
    Array.isArray(axis) ? axis.map((a) => ({ ...axisCommon, ...a })) : axis ? { ...axisCommon, ...(axis as object) } : undefined
  const o = props.option
  return {
    color: t.palette,
    backgroundColor: 'transparent',
    textStyle: { color: t.text, fontFamily: 'inherit' },
    animationDuration: document.documentElement.classList.contains('reduce-motion') ? 0 : 600,
    aria: { enabled: true, decal: { show: false } },
    ...o,
    tooltip: o.tooltip
      ? {
          backgroundColor: t.background,
          borderColor: t.border,
          textStyle: { color: t.text },
          confine: true,
          ...(o.tooltip as object),
        }
      : undefined,
    legend: o.legend ? { textStyle: { color: t.muted }, inactiveColor: t.border, ...(o.legend as object) } : undefined,
    xAxis: withAxis(o.xAxis) as EChartsOption['xAxis'],
    yAxis: withAxis(o.yAxis) as EChartsOption['yAxis'],
  }
})

function exportPng(filename: string) {
  const url = chart.value?.getDataURL({ type: 'png', pixelRatio: 2, backgroundColor: props.theme.background })
  if (url) void downloadDataUrl(`${filename}.png`, url)
}

/** Render the current option off-screen with the SVG renderer (server-side mode) and download it. */
function exportSvg(filename: string) {
  const el = chart.value?.$el as HTMLElement | undefined
  const width = el?.clientWidth || 800
  const height = el?.clientHeight || 400
  const svgChart = init(null, null, { renderer: 'svg', ssr: true, width, height })
  svgChart.setOption({ ...merged.value, animation: false, backgroundColor: props.theme.background })
  const svg = svgChart.renderToSVGString()
  svgChart.dispose()
  void downloadText(`${filename}.svg`, svg, 'image/svg+xml')
}

defineExpose({ exportPng, exportSvg })
</script>

<template>
  <div
    ref="root"
    role="img"
    :aria-label="label"
    class="isolate w-full"
    :style="{ height }"
    @pointerdown.passive="onPointer"
    @pointermove.passive="onPointer"
    @touchmove.passive="opened(true)"
    @touchend.passive="onTouchEnd"
    @touchcancel.passive="onTouchEnd"
  >
    <!-- `isolate` above: ECharts gives its popup a z-index of 9999999, which would cover the app's own bars and menus. -->
    <VChart ref="chart" :option="merged" autoresize :update-options="{ notMerge: true }" class="size-full" />
  </div>
</template>
