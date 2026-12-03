// @ts-expect-error -- `node:test` has no type declarations: @types/node is not installed
import { test } from 'node:test'
// @ts-expect-error -- `node:assert/strict` has no type declarations: @types/node is not installed
import assert from 'node:assert/strict'
import { watchRow, type AlarmView, type WatchState, type WatchView } from './watch-row.ts'

/** A watch view in the given state. */
function view(state: WatchState, title: string | null = null): WatchView {
  return { state, short_id: 'e7bf25f2', title, turns: 0 }
}

/** A ringing alarm. */
function alarm(turns = 1): AlarmView {
  return { turns, title: 'Fix the build', excerpt: 'it compiles now' }
}

test('nothing watched offers the input and the two buttons', () => {
  const row = watchRow(view('not_watched'), null, null)

  assert.equal(row.label, null)
  assert.equal(row.session, null)
  assert.equal(row.input, true)
  assert.deepEqual(row.buttons, ['watch', 'latest'])
  assert.equal(row.alarming, false)
})

test('a watched session names itself and offers the stop button', () => {
  const row = watchRow(view('watching', 'Fix the build'), null, null)

  assert.equal(row.label, 'e7bf25f2 · listening')
  assert.equal(row.session, 'Fix the build')
  assert.equal(row.input, false)
  assert.deepEqual(row.buttons, ['unwatch'])
})

test('a watched session without a title shows no session line', () => {
  const row = watchRow(view('watching'), null, null)

  assert.equal(row.label, 'e7bf25f2 · listening')
  assert.equal(row.session, null)
})

test('an ended session offers to watch again', () => {
  const row = watchRow(view('ended'), null, null)

  assert.equal(row.label, 'session ended')
  assert.equal(row.input, true)
  assert.deepEqual(row.buttons, ['watch_again'])
})

test('a session that was not found offers to watch another one', () => {
  const row = watchRow(view('not_found'), null, null)

  assert.equal(row.label, 'session not found')
  assert.equal(row.input, true)
  assert.deepEqual(row.buttons, ['watch', 'latest'])
})

test('the alarm wins over every watch state', () => {
  const states: WatchState[] = ['not_watched', 'watching', 'ended', 'not_found']

  for (const state of states) {
    const row = watchRow(view(state, 'Fix the build'), alarm(3), null)

    assert.equal(row.alarming, true)
    assert.equal(row.label, '🔔 ALARM — 3 turns finished')
    assert.equal(row.session, 'Fix the build')
    assert.deepEqual(row.buttons, ['stop_alarm'])
  }
})

test('the alarm names the session when it has no title', () => {
  const row = watchRow(view('watching'), { ...alarm(), title: null }, null)

  assert.equal(row.session, 'e7bf25f2')
})

test('the safety net looks like the real alarm', () => {
  const row = watchRow(view('alarm'), null, null)

  assert.equal(row.alarming, true)
  assert.equal(row.label, '🔔 ALARM — 0 turns finished')
  assert.equal(row.session, 'e7bf25f2')
  assert.deepEqual(row.buttons, ['stop_alarm'])
})

test('an error is shown next to the watch state', () => {
  const row = watchRow(view('watching'), null, 'session not found')

  assert.equal(row.error, 'session not found')
  assert.equal(row.label, 'e7bf25f2 · listening')
})

test('an error does not hide a ringing alarm', () => {
  const row = watchRow(view('watching'), alarm(), 'session not found')

  assert.equal(row.alarming, true)
  assert.equal(row.error, 'session not found')
})
