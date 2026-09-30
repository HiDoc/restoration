/**
 * @vitest-environment jsdom
 */
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick } from 'vue'
import CrossPanel from '@/components/simulation/CrossPanel.vue'

const plant = (id: string, phenologyStage = 'flowering') => ({ id, speciesId: 'primrose', age: 400, phenologyStage })
const radio = (name: string, value: string) => document.querySelector<HTMLInputElement>(`input[name="${name}"][value="${value}"]`)!
const pollinate = () => document.querySelector<HTMLButtonElement>('form button[type="submit"]')!

describe('CrossPanel', () => {
  it('drops a pick that stops flowering, and shows a refusal without closing', async () => {
    const wrapper = mount(CrossPanel, { props: { show: true, plants: [plant('a'), plant('b')], tags: {} }, attachTo: document.body })
    await nextTick()
    radio('mother', 'a').click()
    radio('father', 'b').click()
    await nextTick()
    expect(pollinate().disabled).toBe(false)

    // Time runs on: the chosen mother goes over to fruit.
    await wrapper.setProps({ plants: [plant('a', 'fruiting'), plant('b')] })
    expect(radio('mother', 'b')).toBeTruthy()
    expect(document.querySelector('input[name="mother"][value="a"]')).toBeNull()
    expect(pollinate().disabled).toBe(true)

    await wrapper.setProps({ error: 'Both plants must be in flower.' })
    expect(document.querySelector('[role="alert"]')?.textContent).toBe('Both plants must be in flower.')
    expect(wrapper.emitted('close')).toBeUndefined()
    wrapper.unmount()
  })
})
