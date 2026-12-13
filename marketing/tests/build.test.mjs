import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
const build = (extra = {}, flags = []) => execFileSync(process.execPath, ['marketing/build.mjs', ...flags], {env:{...process.env,EDUTALENT_MARKETING_ORIGIN:'',EDUTALENT_APP_ORIGIN:'',EDUTALENT_SCHOOL_URL:'',...extra},stdio:'pipe'});
test('standalone Persian and English, with discoverable sections and no guessed sign-in', () => {
  build();
  const fa = readFileSync('marketing/dist/index.html','utf8');
  const en = readFileSync('marketing/dist/en/index.html','utf8');
  assert.match(fa,/<html lang="fa" dir="rtl">/);
  assert.match(en,/<html lang="en" dir="ltr">/);
  for (const html of [fa,en]) {
    assert.match(html,/name="robots" content="noindex"/);
    assert.doesNotMatch(html,/class="sign-in"|\{\{\w+\}\}/);
    assert.equal((html.match(/data-panel id=/g) || []).length,4);
  }
  for (const file of ['OFL-Vazirmatn.txt','Vazirmatn-400.ttf','Vazirmatn-700.ttf']) {
    assert.ok(readFileSync('marketing/dist/assets/fonts/' + file).length > 500);
  }
});
test('production requires separate HTTPS hosts and uses only configured destinations', () => {
  const valid = {EDUTALENT_MARKETING_ORIGIN:'https://demo-example.ir',EDUTALENT_APP_ORIGIN:'https://app.demo-example.ir'};
  assert.throws(() => build({}, ['--production']));
  assert.throws(() => build({...valid,EDUTALENT_APP_ORIGIN:valid.EDUTALENT_MARKETING_ORIGIN}, ['--production']));
  assert.throws(() => build({...valid,EDUTALENT_MARKETING_ORIGIN:'http://demo-example.ir'}, ['--production']));
  assert.throws(() => build({...valid,EDUTALENT_SCHOOL_URL:'javascript:alert(1)'}, ['--production']));
  build({...valid,EDUTALENT_SCHOOL_URL:'https://demo-example.ir/inquiry?source=home&mode=school'}, ['--production']);
  const en = readFileSync('marketing/dist/en/index.html','utf8');
  assert.match(en,/rel="canonical" href="https:\/\/demo-example\.ir\/en\//);
  assert.match(en,/class="sign-in" href="https:\/\/app\.demo-example\.ir\/"/);
  assert.match(en,/inquiry\?source=home&amp;mode=school/);
  assert.doesNotMatch(en,/noindex/);
  build();
});
