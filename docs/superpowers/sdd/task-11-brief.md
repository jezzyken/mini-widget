### Task 11: The duration formatter

**Files:**
- Create: `src/format.ts`
- Create: `src/format.test.ts`

**Interfaces:**
- Consumes: nothing.
- Produces: `export function formatDuration(ms: number): string` in `src/format.ts`.

- [ ] **Step 1: Write the failing test**

`src/format.test.ts`, using `node:test` and `node:assert/strict`:

```ts
import { test } from 'node:test'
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
```

- [ ] **Step 2: Run the test to verify it fails**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
node --test src/format.test.ts
```

Expected: FAIL — `Cannot find module './format.ts'`.

- [ ] **Step 3: Implement `format.ts`**

```ts
const CAP_MS = 7 * 24 * 60 * 60 * 1000

export function formatDuration(ms: number): string {
  const clamped = Math.min(Math.max(ms, 0), CAP_MS)
  const totalMinutes = Math.floor(clamped / 60000)
  const days = Math.floor(totalMinutes / 1440)
  const hours = Math.floor((totalMinutes - days * 1440) / 60)
  if (days > 0) return `${days}d ${hours}h`
  return `${hours}h ${totalMinutes % 60}m`
}
```

- [ ] **Step 4: Run the test to verify it passes**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
node --test src/format.test.ts
```

Expected: PASS, 5 tests.

- [ ] **Step 5: Commit**

```bash
git add src/format.ts src/format.test.ts
git commit -m "feat: add duration formatter with unit tests"
```

---

