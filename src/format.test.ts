// @ts-expect-error -- `node:test` has no type declarations: @types/node is not installed
import { test } from 'node:test'
// @ts-expect-error -- `node:assert/strict` has no type declarations: @types/node is not installed
import assert from 'node:assert/strict'
import { formatDuration } from './format.ts'

test('formats hours and minutes', () => {
  assert.equal(formatDuration(13807397), '3h 50m')
})
test('formats days and hours', () => {
  assert.equal(formatDuration(563450922), '6d 12h')
})
test('formats zero', () => {
  assert.equal(formatDuration(0), '0h 0m')
})
test('clamps negatives to zero', () => {
  assert.equal(formatDuration(-1), '0h 0m')
})
test('clamps beyond seven days', () => {
  assert.equal(formatDuration(8 * 24 * 60 * 60 * 1000), '7d 0h')
})
test('formats exactly one day', () => {
  assert.equal(formatDuration(1440 * 60 * 1000), '1d 0h')
})
test('formats one minute below a day', () => {
  assert.equal(formatDuration(1440 * 60 * 1000 - 60 * 1000), '23h 59m')
})
test('formats exactly seven days', () => {
  assert.equal(formatDuration(7 * 24 * 60 * 60 * 1000), '7d 0h')
})
test('formats one minute below the cap', () => {
  assert.equal(formatDuration(7 * 24 * 60 * 60 * 1000 - 60 * 1000), '6d 23h')
})
