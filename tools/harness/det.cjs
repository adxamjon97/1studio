// Repeatable run of v8conv, to compare it with edtconv (EDTCONV_TEST_IDS=1): a counter in place of random UUIDs, a fixed time.
// Run: node -r ./tools/harness/det.cjs <v8conv program> <arguments>
let n = 0;
const id = () => '00000000-0000-4000-8000-' + (++n).toString(16).padStart(12, '0');
const c = require('crypto');
c.randomUUID = id;
if (globalThis.crypto) try { globalThis.crypto.randomUUID = id; } catch (e) { Object.defineProperty(globalThis, 'crypto', { value: { ...globalThis.crypto, randomUUID: id } }); }
const FIXED = Date.UTC(2026, 0, 1, 0, 0, 0);
const RD = Date;
class D extends RD { constructor(...a) { if (a.length) super(...a); else super(FIXED); } static now() { return FIXED; } }
globalThis.Date = D;
let seed = 1;
Math.random = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
