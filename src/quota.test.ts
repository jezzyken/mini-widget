// @ts-expect-error -- `node:test` has no type declarations: @types/node is not installed
import { test } from 'node:test'
// @ts-expect-error -- `node:assert/strict` has no type declarations: @types/node is not installed
import assert from 'node:assert/strict'
import { barClass, effectivePercent, type RowView } from './quota.ts'

/** A row with the given percentage and exhausted state. */
function row(remaining_percent: number, exhausted = false): RowView {
  return {
    label: '5-hour',
    remaining_percent,
    exhausted,
    resets_in_ms: 1000,
    over: false,
  }
}

test('a row that is not exhausted shows its own percentage', () => {
  assert.equal(effectivePercent(row(95)), 95)
})
test('an exhausted row is drawn as zero', () => {
  assert.equal(effectivePercent(row(95, true)), 0)
})
test('a full row shows a hundred', () => {
  assert.equal(effectivePercent(row(100)), 100)
})
test('the bar is green from fifty percent', () => {
  assert.equal(barClass(50), 'green')
  assert.equal(barClass(100), 'green')
})
test('the bar is amber from twenty percent', () => {
  assert.equal(barClass(49), 'amber')
  assert.equal(barClass(20), 'amber')
})
test('the bar is red below twenty percent', () => {
  assert.equal(barClass(19), 'red')
  assert.equal(barClass(0), 'red')
})
