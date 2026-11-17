import { createRequire } from 'node:module';
import sharp from 'sharp';
const require = createRequire(import.meta.url);
const { chromium } = require('/home/mats/Projects/mentaribo/node_modules/playwright-core');
const [w,h,mob,tag]=[Number(process.argv[2]),Number(process.argv[3]),process.argv[4]==='1',process.argv[5]];
const ys=(process.argv[6]??'0,0.3,0.6,0.9,1.2,1.5,1.8,2.1,2.4,2.8').split(',').map(Number);
const b = await chromium.launch({ executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium-1243/chrome-linux64/chrome` });
const page = await b.newPage({ viewport:{width:w,height:h}, hasTouch:mob, isMobile:mob });
await page.goto('http://127.0.0.1:8080/',{waitUntil:'networkidle'});
const frames=[];
for (const f of ys) { await page.evaluate((v)=>scrollTo(0,v), f*h); await page.waitForTimeout(700); frames.push(await page.screenshot()); }
const cols=Math.min(5,frames.length), fw=Math.round(w/(mob?2.4:3.2)), fh=Math.round(h/(mob?2.4:3.2));
const rows=Math.ceil(frames.length/cols);
const tiles=await Promise.all(frames.map(f=>sharp(f).resize(fw,fh).toBuffer()));
await sharp({create:{width:fw*cols,height:fh*rows,channels:3,background:'#888'}}).composite(tiles.map((t,i)=>({input:t,left:(i%cols)*fw,top:Math.floor(i/cols)*fh}))).png().toFile(`/tmp/claude-1000/ink/${tag}.png`);
await b.close();
