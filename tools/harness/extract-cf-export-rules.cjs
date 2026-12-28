// Rules of cf/cfe dump records (rulesOf of v8conv, MIT) -> crates/onec-convert/data/cf-export-rules.json.gz.
// Run: node tools/harness/extract-cf-export-rules.cjs <v8conv/web> <out.json.gz>
// Only the rules that differ from the raw ones are kept (R.kinds[fmt][kind][sig] or the nearest signature).
// The table in data/ was made from the v8conv sources of 08.12.2026 (web/v8-cf-export.js, sha256 a1b4a984e85678a7...): 464 rules.
// v8conv 1.0.7 stores its rules in another way and gives 13 425 of them, so do not replace the table without tests.
const path = require('path'), zlib = require('zlib'), fs = require('fs'), vm = require('vm');
const web = path.resolve(process.argv[2]);
globalThis.window = globalThis;
const file = path.join(web, 'v8-cf-export.js');
const src = fs.readFileSync(file, 'utf8').replace("if (typeof module === 'object' && module && module.exports) module.exports = api;", 'api._.rulesOf = rulesOf; api._.rules = rules;\n$&');
const m = { exports: {} };
vm.runInThisContext('(function (module, exports, require, __dirname) {' + src + '\n})', { filename: file })(m, m.exports, (p) => require(p.startsWith('.') ? path.join(web, p) : p), web);
const { rulesOf, rules } = m.exports._;
const R = rules().kinds;
const fn = src.slice(src.indexOf('function rulesOf('), src.indexOf('function languageRules('));
const lit = new Set();
for (const x of fn.matchAll(/'([^']+)'/g)) if (/^\d+\/\d+(>\d+\/\d+)*$/.test(x[1])) lit.add(x[1]);
const CP = '9cd510cd-abfc-11d4-9434-004095e12fc7';
for (const x of fn.matchAll(/CONFIG_PROPS \+ '([^']+)'/g)) lit.add(CP + x[1]);
['46/53>0/2', '47/53>0/2', '27/41', '28/41', '3/5>10/2>2/3', '6/4>10/2>2/3', '16/18>0/2', '18/19>0/2',
 '0/2>1/3>7/12', '0/2>1/3>8/12', '0/2>0/4>1/3>7/12', '0/2>0/4>1/3>8/12',
 CP + '/2>1/26>50/44>0/2', CP + '/2>1/27>64/57>0/2', CP + '/2>1/27>67/60>0/2'].forEach((s) => lit.add(s));
const kinds = new Set([...Object.keys(R['83'] || {}), ...Object.keys(R['85'] || {})]);
function raw(fmt, kind, sig) {
  const k = (R[fmt] || {})[kind];
  if (!k) return null;
  if (k[sig]) return k[sig];
  let best = null, bs = -1;
  for (const s of Object.keys(k)) {
    const a = s.split('>'), b = sig.split('>');
    if (a.length !== b.length) continue;
    let sc = 0;
    for (let i = 0; i < a.length; i++) if (a[i].split('/')[1] === b[i].split('/')[1]) sc++;
    if (sc > bs) { bs = sc; best = s; }
  }
  return best ? k[best] : null;
}
const vals = [], idx = new Map(), table = {};
let n = 0;
for (const kind of kinds) {
  const sigs = new Set(lit);
  for (const f of ['83', '85']) for (const s of Object.keys((R[f] || {})[kind] || {})) {
    sigs.add(s);
    if (/14\/6$/.test(s)) sigs.add(s.replace(/14\/6$/, '15/7'));
  }
  for (const profile of ['83', '85', '854']) {
    const fmt = profile === '854' ? '85' : profile;
    for (const sig of sigs) for (const own of [true, false]) {
      n++;
      const got = rulesOf(fmt, kind, sig, own, profile);
      const j = JSON.stringify(got === undefined ? null : got);
      if (j === JSON.stringify(raw(fmt, kind, sig))) continue;
      if (!idx.has(j)) { idx.set(j, vals.length); vals.push(JSON.parse(j)); }
      table[profile + '|' + kind + '|' + sig + '|' + (own ? 1 : 0)] = idx.get(j);
    }
  }
}
fs.writeFileSync(process.argv[3], zlib.gzipSync(JSON.stringify({ table, vals }), { level: 9 }));
console.log(n, 'calls,', Object.keys(table).length, 'overrides,', vals.length, 'distinct');
