// check_tibetan.mjs HELPER [EVERY]: whether the browser finds the same Tibetan words as the app, and says them the same,
// in every EVERYth text. HELPER is the program that build.py makes.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';

const site = path.join(os.homedir(), 'Development/triveni-web');
const { phonetics, syllables, words } = await import(path.join(site, 'tibetan.js'));
const [helper, every = '20'] = process.argv.slice(2);
const read = file => JSON.parse(zlib.gunzipSync(fs.readFileSync(file)));
const all = read(path.join(os.homedir(), 'Development/triveni-words/t/words.gz'));
const common = new Set(all.words.split('\n')), names = new Set(all.names.split('\n'));
const has = (key, withNames) => common.has(key) || (withNames && names.has(key));
const lines = new Set();
let cells = 0, uneven = 0;
const pages = path.join(site, 'data/pages');
fs.readdirSync(pages).sort().forEach((text, i) => {
    if (i % every) return;
    for (const page of fs.readdirSync(path.join(pages, text))) for (const row of read(path.join(pages, text, page)).rows) for (const v of Object.values(row.v)) {
        if (!v.wylie) continue;
        cells++;
        if (syllables(v.text).length !== syllables(v.wylie).length) uneven++;
        lines.add(v.wylie.replace(/\n/g, '/'));
    }
});
const done = spawnSync(helper, ['tibetan'], { input: [...lines].join('\n') + '\n', maxBuffer: 2 ** 31, encoding: 'utf8' });
const right = done.stdout.split('\n');
let count = 0, wrong = 0;
[...lines].forEach((line, i) => {
    const text = syllables(line), should = JSON.parse(right[i]);
    if (text.length !== should.length && wrong++ < 5) return console.log('syllables', line, text.length, should.length);
    text.forEach((_, at) => {
        count++;
        const mine = JSON.stringify(words(has, text, at).map(m => [m.from, m.to, m.key, phonetics(has, text, m.from, m.to)]));
        if (mine !== JSON.stringify(should[at]) && wrong++ < 5) console.log(line, at, mine, JSON.stringify(should[at]));
    });
});
console.log(`${cells} cells, ${uneven} with other syllables in Wylie; ${count} syllables, ${wrong} wrong`);
process.exit(wrong || !count ? 1 : 0);
