import { onBeforeUnmount, watch, type Ref } from 'vue'

const CLASS = 'nv-pointer'
const EVERY_MS = 400

/**
 * Rings the first control on screen that matches one of `selectors`, in order. Controls come and go (a hex card
 * opens, a tab changes), so the ring is placed again a few times a second.
 */
export function usePointer(selectors: Ref<string[] | null>) {
  let ringed: Element | null = null
  const place = () => {
    const target = (selectors.value ?? [])
      .map(selector => [...document.querySelectorAll(selector)].find(el => el.getClientRects().length > 0))
      .find(Boolean) ?? null
    if (target === ringed) return
    ringed?.classList.remove(CLASS)
    target?.classList.add(CLASS)
    ringed = target
  }
  const timer = setInterval(place, EVERY_MS)
  watch(selectors, place)
  onBeforeUnmount(() => {
    clearInterval(timer)
    ringed?.classList.remove(CLASS)
  })
}
