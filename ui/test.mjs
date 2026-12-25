import { chromium } from 'playwright-core'
import { strict as assert } from 'node:assert'
import { readFile, mkdir } from 'node:fs/promises'

import { reviewSurface } from './src/surface.ts'
const surface = JSON.parse(
  await readFile(new URL('../examples/budget.a2ui.json', import.meta.url), 'utf8'),
)
assert.equal(reviewSurface(surface).choices.length, 3)
for (const mutate of [
  ([open]) => (open.createSurface.catalogId = 'https://example.invalid'),
  ([, patch]) => (patch.updateComponents.surfaceId = 'other'),
  ([, patch]) => (patch.updateComponents.components[2].action = 'spend'),
  ([, patch]) => (patch.updateComponents.components[1].text = { '@call': 'launch' }),
  ([, patch]) => (patch.updateComponents.components[0].children[1] = 'root'),
  ([, patch]) => (patch.updateComponents.components[3].component = 'Button'),
]) {
  const sample = structuredClone(surface)
  mutate(sample)
  assert.equal(reviewSurface(sample), undefined)
}
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || '/run/current-system/sw/bin/chromium',
  chromiumSandbox: true,
})
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 960 } })
  page.setDefaultTimeout(5500)
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('request', (req) => {
    if (/^https?:/.test(req.url())) errors.push(req.url())
  })
  await page.goto(new URL('./dist/Formation.html', import.meta.url).href)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const click = async (name) => button(name).first().click()
  const screenshot = async (name) => {
    if (!process.env.PREVIEWS) return
    await mkdir(process.env.PREVIEWS, { recursive: true })
    await page.evaluate(() => document.fonts.ready)
    await page.locator('.toast').waitFor({ state: 'hidden' })
    await page.mouse.move(0, 0)
    await page.waitForTimeout(180)
    await page.screenshot({ path: process.env.PREVIEWS + '/' + name + '.png' })
  }
  await page.locator('article').first().waitFor()
  assert.equal(await page.locator('article').count(), 2)
  await screenshot('compare')
  assert.equal(await page.getByLabel('Prompt').evaluate((e) => e === document.activeElement), true)
  await page.keyboard.press('Enter')
  await page.waitForFunction(() => document.querySelectorAll('.state.streaming').length === 2)
  await page.keyboard.press('Escape')
  await page.waitForFunction(() => document.querySelectorAll('.state.cancelled').length === 2)
  await click('Replay')
  await click('Stop')
  await page.locator('.state.complete').waitFor()
  assert.equal(await page.locator('.state.cancelled').count(), 1)
  await click('Retry')
  await page.waitForFunction(() => document.querySelectorAll('.state.complete').length === 2)
  await click('Use in decision')
  await click('Use in decision')
  const note = 'Use worktrees for edits and sandboxes for execution. Verify the combined patch.'
  await page.getByLabel('Conclusion').fill(note)
  await screenshot('decision')
  await click('Save decision')
  await page.locator('nav button').last().click()
  const downloaded = page.waitForEvent('download')
  await page.getByText('Export Markdown').click()
  assert.ok((await readFile(await (await downloaded).path(), 'utf8')).includes(note))
  await click('Close dialog')
  await click('Single')
  await click('Inspect context')
  await screenshot('single')
  await click('Remove app instructions')
  await page.getByLabel('workspace-policy.md').uncheck()
  await page.getByText('View request JSON').click()
  let packet = JSON.parse(await page.locator('pre').innerText())
  assert.equal(packet.sources.length, 1)
  assert.equal(packet.instruction, undefined)
  await click('Close inspector')
  await click('Claude Opus')
  await page.locator('dialog .option').filter({ hasText: 'Qwen' }).click()
  assert.ok((await page.locator('article .model').innerText()) === 'Qwen')
  await click('Apps')
  await page.locator('dialog .option').filter({ hasText: 'Risk assessment' }).click()
  await page.getByLabel('A charge is still pending after a restart').check()
  await screenshot('app')
  await click('Add tests to draft')
  const draft = await page.getByLabel('Conclusion').inputValue()
  assert.match(draft, /pending after a restart/)
  assert.doesNotMatch(draft, /maximum cost/)
  await click('Close inspector')
  await click('Formation')
  await screenshot('formation')
  await click('Decision')
  assert.equal(await page.getByLabel('Conclusion').inputValue(), draft)
  await click('Close inspector')
  await click('Replay')
  await click('Stop all')
  assert.equal(await page.locator('.step').count(), 3)
  await click('New thread')
  await page.getByLabel('Prompt').fill('A simulated request')
  await click('Run')
  await page.locator('.state.complete').waitFor()
  await click('Workspace isolation')
  await click('Compare')
  for (const [width, height] of [
    [1920, 1200],
    [1280, 800],
    [820, 680],
    [390, 844],
  ]) {
    await page.setViewportSize({ width, height })
    assert.ok(await page.locator('main').evaluate((e) => e.scrollWidth <= e.clientWidth))
    assert.ok(await page.locator('.scroll').evaluate((e) => e.scrollWidth <= e.clientWidth))
  }
  assert.deepEqual(errors, [])
  console.log('Offline walkthrough passed')
} finally {
  await browser.close()
}
