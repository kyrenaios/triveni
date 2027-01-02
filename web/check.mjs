// check.mjs PART PARTS: whether the browser writes every row in Devanagari as the app does.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';

const site = path.join(os.homedir(), 'Development/triveni-web');
const { written } = await import(path.join(site, 'sanskrit.js'));
const [part, parts] = process.argv.slice(2).map(Number);
const pages = path.join(site, 'data/pages'), right = path.join(os.homedir(), '.cache/triveni-web/devanagari');
const read = file => JSON.parse(zlib.gunzipSync(fs.readFileSync(file)));
let rows = 0, wrong = 0;
fs.readdirSync(right).sort().forEach((text, i) => {
    if (i % parts !== part) return;
    for (const page of fs.readdirSync(path.join(right, text))) {
        const should = read(path.join(right, text, page));
        read(path.join(pages, text, page)).rows.forEach((row, at) => {
            rows++;
            if (written(row.sa) !== should[at] && wrong++ < 5) console.log(text, page, row.n, written(row.sa), should[at]);
        });
    }
});
console.log(`${rows} rows, ${wrong} wrong`);
process.exit(wrong ? 1 : 0);
