import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFile, mkdir } from 'node:fs/promises';
import { resolve, extname, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { chromium } from '../../tests/e2e/node_modules/playwright/index.mjs';

const root = resolve('marketing/dist');
const server = createServer(async (req,res) => {
  try {
    let path = new URL(req.url,'http://127.0.0.1').pathname;
    if(path.endsWith('/')) path += 'index.html';
    const file = resolve(root,'.' + path);
    if (!file.startsWith(root + sep)) return res.writeHead(404).end();
    const mime = {'.html':'text/html; charset=utf-8','.css':'text/css','.js':'text/javascript','.ttf':'font/ttf'}[extname(file)];
    const body = await readFile(file);
    res.writeHead(200,{'Content-Type':mime || 'application/octet-stream'}).end(body);
  } catch { res.writeHead(404).end(); }
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const origin = 'http://127.0.0.1:' + server.address().port;
const browser = await chromium.launch({headless:true});
try {
  for (const [lang,pathname,dir] of [['fa','/','rtl'],['en','/en/','ltr']]) {
    for (const [width,height] of [[320,740],[390,844],[1440,1000]]) {
      const context = await browser.newContext({viewport:{width,height},reducedMotion:'reduce'});
      const page = await context.newPage();
      const errors = [];
      const unexpected = [];
      page.on('pageerror', e => errors.push(String(e)));
      page.on('request', r => { if (!r.url().startsWith(origin + '/')) unexpected.push(r.url()); });
      page.on('response', r => { if(r.status() >= 400) errors.push(r.url() + ':' + r.status()); });
      await page.goto(origin+pathname,{waitUntil:'networkidle'});
      await page.evaluate(()=>document.fonts.ready);
      assert.equal(await page.locator('html').getAttribute('dir'),dir);
      assert.equal(await page.locator('html').getAttribute('lang'),lang);
      assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
      if(lang==='fa') assert.ok(await page.evaluate(()=>document.fonts.check('16px Vazirmatn')));
      const steps = page.locator('[data-step]');
      await page.keyboard.press('Tab');
      assert.equal(await page.evaluate(()=>document.activeElement.className),'skip');
      await page.locator('.primary').first().click();
      assert.equal(new URL(page.url()).hash,'#demo');
      await steps.last().focus();
      await page.keyboard.press('Enter');
      assert.equal(await steps.last().getAttribute('aria-pressed'),'true');
      assert.equal(await page.locator('[data-panel]:visible').count(),1);
      assert.equal(await page.locator('[data-status]').textContent(),await page.locator('#panel-3 h3').textContent());
      await page.locator('[data-preview-step="1"]').click();
      assert.equal(new URL(page.url()).hash,'#panel-1');
      assert.equal(await steps.nth(1).getAttribute('aria-pressed'),'true');
      await page.reload();
      assert.equal(await steps.nth(1).getAttribute('aria-pressed'),'true');
      await page.locator('.faq summary').first().click();
      assert.ok(await page.locator('.faq details').first().getAttribute('open') !== null);
      const play=page.locator('[data-play]');
      await play.click();
      assert.equal(await steps.first().getAttribute('aria-pressed'),'true');
      await play.click();
      assert.equal(await play.textContent(),await play.getAttribute('data-text-start'));
      assert.equal(await page.locator('.panel.active').evaluate(el=>getComputedStyle(el).animationName),'none');
      await page.locator('.lang').click();
      assert.equal(await page.locator('html').getAttribute('lang'),lang==='fa'?'en':'fa');
      assert.deepEqual(errors,[]);
      assert.deepEqual(unexpected,[]);
      if(process.env.MARKETING_SCREENSHOTS && lang==='fa' && width!==320){
        await mkdir(process.env.MARKETING_SCREENSHOTS,{recursive:true});
        await page.goto(origin + '/');
        await page.evaluate(()=>document.fonts.ready);
        await page.screenshot({path:process.env.MARKETING_SCREENSHOTS+'/edutalent-fa-'+width+'.png',fullPage:true});
      }
      await context.close();
      console.log(lang,width,'passed');
    }
  }
  const offline = await browser.newContext({javaScriptEnabled:false});
  const noJs = await offline.newPage();
  await noJs.goto(origin+'/en/');
  assert.equal(await noJs.locator('[data-panel]:visible').count(),4);
  assert.equal(await noJs.locator('[data-step]:visible').count(),0);
  await offline.close();
  const moving = await browser.newContext({reducedMotion:'no-preference', viewport:{width:1280,height:800}});
  const animated = await moving.newPage();
  await animated.clock.install();
  await animated.goto(origin+'/');
  await animated.locator('[data-play]').click();
  await animated.clock.runFor(4500);
  assert.equal(await animated.locator('[data-step]').nth(1).getAttribute('aria-pressed'),'true');
  await animated.locator('[data-play]').click();
  await animated.clock.runFor(5000);
  assert.equal(await animated.locator('[data-step]').nth(1).getAttribute('aria-pressed'),'true');
  const filePage = await browser.newPage();
  await filePage.goto(pathToFileURL(resolve(root,'index.html')).href);
  await filePage.locator('.lang').click();
  assert.equal(await filePage.locator('html').getAttribute('lang'),'en');
  await filePage.locator('.lang').click();
  assert.equal(await filePage.locator('html').getAttribute('lang'),'fa');
  assert.equal(await filePage.locator('[data-panel]:visible').count(),1);
  console.log('No-script, timed play/pause and extracted-file navigation passed');
} finally { await browser.close(); await new Promise(r=>server.close(r)); }
