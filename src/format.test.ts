// @ts-ignore -- node built-in types are not installed in this project
import { test } from 'node:test'
// @ts-ignore -- node built-in types are not installed in this project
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
