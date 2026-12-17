import { test, expect } from '@playwright/test'
import { readFileSync } from 'node:fs'

const template = readFileSync(new URL('../../scripts/validation/report.html', import.meta.url), 'utf8')
const registry = { version: 'test', states: 2, items: 1, recipes: 1, smelting: 0 }
const cases = {
  mob: {}, circuit: {}, item: { 8: { name: 'Tile' } },
  state: {
    0: { name: 'TileNorth', material: 8, hardness: 2, light: 4 },
    1: { name: 'TileSouth', material: 8, hardness: 1, light: 3 },
  },
}
const simulation = { cases, checks: [], registry, commit: 'abc123', modified: false }
const reference = { date: '2026-01-01', index_commit: 'abc123', pages: {} }
const checks = [
  ['0', 'hardness', 2, 1, 'different', 'Page property'],
  ['0', 'light', 4, 4, 'match', 'Page property'],
  ['0', 'light', 4, 2, 'different', 'Reviewed section'],
  ['1', 'light', 3, 4, 'different', 'Page property'],
  ['1', 'hardness', 1, null, 'unknown', 'Page property'],
].map(([key, field, observed, expected, status, basis]) => ({
  group: 'state', case: key, field, observed, expected, status, basis,
}))

async function show(page, extra = {}) {
  const data = JSON.stringify({ ...simulation, ...extra }).replaceAll('<', '\\u003c')
  await page.setContent(template.replace('/*REPORT_DATA*/', () => data))
}

test('the offline report combines field, source and status on a single measurement', async ({ page }) => {
  const requests = []
  page.on('request', request => requests.push(request.url()))
  await page.setViewportSize({ width: 375, height: 812 })
  await show(page, { reference, checks })
  await page.getByRole('button', { name: /Different/ }).click()
  await expect(page.locator('#selection')).toHaveText('2 cases · 3 checks in this selection')
  await page.getByLabel('Compared field').selectOption('light')
  await page.getByLabel('Reference source').selectOption('Page property')
  await expect(page.locator('#selection')).toHaveText('1 case · 1 check in this selection')
  await expect(page.locator('summary')).toContainText('Tile South')
  await page.locator('summary').click()
  await expect(page.locator('.check')).toHaveCount(1)
  await expect(page.locator('.check')).toContainText('Observed 3 · Expected 4')
  await page.getByLabel('Reference source').selectOption('Reviewed section')
  await expect(page.locator('summary')).toContainText('Tile North')
  await page.getByRole('button', { name: /Simulation only/ }).click()
  await expect(page.getByLabel('Compared field')).toHaveValue('')
  await expect(page.getByLabel('Reference source')).toHaveValue('')
  await expect(page.locator('summary .group')).toHaveText('item')
  await page.getByRole('button', { name: 'Reset filters' }).click()
  await expect(page.locator('summary')).toHaveCount(3)
  await expect(page.locator('#selection')).toBeHidden()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375)
  expect(requests).toEqual([])
})

test('simulation-only observations can be found by field without a local graph', async ({ page }) => {
  await show(page)
  await expect(page.getByLabel('Compared field')).toBeHidden()
  await expect(page.locator('#totals button')).toHaveCount(1)
  await page.getByLabel('Search cases').fill('light south')
  await expect(page.locator('summary')).toContainText('Tile South')
  await page.locator('summary').click()
  await expect(page.locator('.detail')).toContainText('No external comparison')
})

test('an incomplete report shows the failed probe and removes the scoring controls', async ({ page }) => {
  await show(page, { failure: { stage: 'Simulation', message: 'Run failed', probes: ['validation::tile'] } })
  await expect(page.getByRole('heading', { name: 'Incomplete run' })).toBeVisible()
  await expect(page.locator('pre')).toHaveText('validation::tile')
  await expect(page.locator('main')).toContainText('Saved 3 observations')
  await expect(page.locator('#totals')).toHaveCount(0)
})

test('a case link finds its exact page and opens only that measurement', async ({ page }) => {
  const stroke = Object.fromEntries(Array.from({ length: 36 }, (_, n) => ['[0, 1, 0]/' + n, { n }]))
  await show(page, { cases: { ...cases, stroke } })
  await page.getByLabel('Search cases').fill('south')
  const link = '#group=stroke&case=%5B0%2C+1%2C+0%5D%2F32'
  await page.evaluate(hash => { location.hash = hash }, link)
  await expect(page.getByLabel('Case group')).toHaveValue('stroke')
  await expect(page.locator('#range')).toHaveText('31–36 of 36 cases')
  await expect(page.locator('details[open] pre')).toContainText('"n": 32')
  await expect(page.getByRole('link', { name: 'Link to this case' })).toHaveAttribute('href', link)
  await expect(page.locator('details[open] summary')).toBeFocused()
  await page.evaluate(() => { location.hash = '#group=stroke&case=missing' })
  await expect(page.locator('#selection')).toContainText('no such case')
  await expect(page.locator('details[open]')).toHaveCount(0)
  await page.getByRole('button', { name: 'Reset filters' }).click()
  await expect(page.locator('#selection')).toBeHidden()
})
