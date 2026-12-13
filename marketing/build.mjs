import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fa, en } from './src/copy.mjs';

const root = dirname(fileURLToPath(import.meta.url));
const out = join(root, 'dist');
const production = process.argv.includes('--production');
const escape = value => String(value).replace(/[&<>"']/g, char =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'})[char]);
function httpsOrigin(value, name) {
  if (!value) {
    if (production) throw Error(name + ' is required for a production build.');
    return null;
  }
  const url = new URL(value);
  if (url.protocol !== 'https:' || url.username || url.password ||
      url.pathname !== '/' || url.search || url.hash || url.port ||
      !url.hostname.includes('.') || /(?:^|\.)(?:example|invalid|test|localhost)$/.test(url.hostname)) {
    throw Error(name + ' must be a public-format HTTPS origin with no path or port.');
  }
  return url.origin;
}
const marketing = httpsOrigin(process.env.EDUTALENT_MARKETING_ORIGIN, 'EDUTALENT_MARKETING_ORIGIN');
const app = httpsOrigin(process.env.EDUTALENT_APP_ORIGIN, 'EDUTALENT_APP_ORIGIN');
if (marketing && app && new URL(app).hostname !== 'app.' + new URL(marketing).hostname) {
  throw Error('The app origin must be app.<marketing domain>, separate from the marketing site.');
}
if (marketing && /^(?:app|www)\./.test(new URL(marketing).hostname)) {
  throw Error('Use the marketing root domain, not an app or www subdomain.');
}
let contact = null;
if (process.env.EDUTALENT_SCHOOL_URL) {
  const url = new URL(process.env.EDUTALENT_SCHOOL_URL);
  if (url.protocol !== 'https:' || url.username || url.password) throw Error('The school contact URL must use HTTPS.');
  contact = url.href;
}
const template = await readFile(join(root, 'src/index.template.html'), 'utf8');
for (const locale of [fa, en]) {
  const lang = locale.lang;
  const format = new Intl.NumberFormat(lang === 'fa' ? 'fa-IR' : 'en', { minimumIntegerDigits:2 });
  const steps = locale.tiles.map(([,label],i) =>
    '<li><button type="button" class="step-control" data-step aria-controls="panel-' + i +
    '" aria-pressed="false"><span aria-hidden="true">' + format.format(i+1) +
    '</span><span>' + escape(label) + '</span></button></li>').join('');
  const panels = locale.tiles.map(([role,,heading,body,card,message,badge],i) =>
    '<article class="panel" tabindex="-1" data-panel id="panel-' + i + '">' +
    '<div><p class="step-role">' + escape(role) + '</p><h3>' + escape(heading) + '</h3><p>' + escape(body) +
    '</p></div><div class="demo-card demo-card--' + i + '"><strong>' + escape(card) + '</strong><p>' +
    escape(message) + '</p><span class="chip">' + escape(badge) + '</span></div></article>').join('');
  const faq = locale.faqItems.map(([question, answer]) => '<details><summary>' +
    escape(question) + '</summary><p>' + escape(answer) + '</p></details>').join('');
  const canonical = marketing ? marketing + (lang === 'fa' ? '/' : '/en/') : null;
  const shared = [
    '<meta property="og:type" content="website">',
    '<meta property="og:title" content="' + escape(locale.title) + '">',
    '<meta property="og:description" content="' + escape(locale.description) + '">',
    '<meta property="og:locale" content="' + (lang === 'fa' ? 'fa_IR' : 'en_US') + '">'
  ].join('\n');
  const seo = canonical
    ? (production ? '' : '<meta name="robots" content="noindex">\n') +
        '<link rel="canonical" href="' + canonical + '">\n<meta property="og:url" content="' + canonical + '">\n' + shared
    : '<meta name="robots" content="noindex">\n' + shared;
  const tokens = Object.fromEntries(Object.entries(locale).filter(([,v])=>typeof v==='string').map(([k,v])=>[k,escape(v)]));
  Object.assign(tokens, {steps, panels, faq, seo,
    home: locale.base + (production ? '' : 'index.html'),
    alternate: locale.alternate + (production ? '' : 'index.html'),
    appLink: app ? '<a class="sign-in" href="' + app + '/">' + escape(locale.signIn) + '</a>' : '',
    contactLink: contact ? '<a class="btn secondary" href="' + escape(contact) + '">' + escape(locale.contact) + '</a>' : ''
  });
  const html = template.replace(/\{\{(\w+)\}\}/g, (_, key) => {
    if (!(key in tokens)) throw Error('Missing template key: ' + key);
    return tokens[key];
  });
  const path = lang === 'fa' ? join(out, 'index.html') : join(out, 'en', 'index.html');
  if (relative(out, resolve(path)).startsWith('..')) throw Error('Invalid build output.');
  await mkdir(dirname(path), {recursive:true});
  await writeFile(path,html);
}
const assets = join(out,'assets');
const fonts = join(assets,'fonts');
await mkdir(fonts,{recursive:true});
for (const file of ['styles.css','demo.js']) await copyFile(join(root,'src',file),join(assets,file));
for (const file of ['Vazirmatn-400.ttf','Vazirmatn-700.ttf']) await copyFile(join(root,'../packages/web/assets/fonts',file),join(fonts,file));
await copyFile(join(root,'OFL-Vazirmatn.txt'), join(fonts,'OFL-Vazirmatn.txt'));
console.log('Built Persian and English EduTalent marketing site in marketing/dist.');
