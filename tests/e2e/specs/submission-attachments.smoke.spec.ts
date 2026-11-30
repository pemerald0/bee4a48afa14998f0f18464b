import { test, expect, type APIRequestContext, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { createHash, randomUUID } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors, allowHttpResponse } from '../fixtures/console-guard';

type Requests=Pick<APIRequestContext,'get'|'post'>;
// Chromium treats the loopback application as a secure context. Playwright's
// standalone HTTP client does not send Secure cookies over that same HTTP URL.
// Copy the actual HttpOnly session cookies only to the configured application
// origin; all authorization/session validation still runs in the real server.
function api(page:Page):Requests {
  const client=page.context().request;
  const origin=new URL(process.env.E2E_BASE_URL??'http://127.0.0.1:8080');
  const call=async(method:'get'|'post',url:string,options:any={})=>{
    const target=new URL(url,origin);
    const headers={...options.headers};
    if(target.origin===origin.origin&&origin.protocol==='http:'&&['127.0.0.1','localhost'].includes(origin.hostname)){
      headers.cookie=(await page.context().cookies()).filter(cookie=>
        cookie.domain===origin.hostname&&target.pathname.startsWith(cookie.path)
      ).map(cookie=>`${cookie.name}=${cookie.value}`).join('; ');
    }
    return client[method](url,{...options,headers,maxRedirects:0});
  };
  return {get:(url,options)=>call('get',url,options),post:(url,options)=>call('post',url,options)};
}
const root='/api/submissions/attachments';
const student='e2e-attachment-student@example.test';
async function login(request: Requests,email=student) {
  const response=await request.post('/api/auth/login',{data:{email,password:'e2e-password'}});
  expect(response.ok()).toBeTruthy();
  const {user}=await response.json();
  const identity=await request.post('/api/auth/whoami',{data:{}});
  expect(identity.ok()).toBeTruthy();
  expect((await identity.json()).id,`session must switch to ${email}`).toBe(user.id);
}
function pdf():Buffer {
  let text='%PDF-1.4\n';const offsets=[0];
  for(const [index,body] of ['<< /Type /Catalog /Pages 2 0 R >>','<< /Type /Pages /Kids [3 0 R] /Count 1 >>','<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>'].entries()) {
    offsets.push(Buffer.byteLength(text));text+=`${index+1} 0 obj\n${body}\nendobj\n`;
  }
  const xref=Buffer.byteLength(text);
  text+='xref\n0 4\n0000000000 65535 f \n';
  text+=offsets.slice(1).map(n=>`${String(n).padStart(10,'0')} 00000 n \n`).join('');
  text+=`trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(text);
}
const originals={
  pdf:{name:'homework.pdf',mimeType:'application/pdf',buffer:pdf()},
  png:{name:'handwritten.png',mimeType:'image/png',buffer:Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8//8/AwMDEwMDAwMDAwAkBgMB/DXemwAAAABJRU5ErkJggg==','base64')},
  jpg:{name:'photo.jpg',mimeType:'image/jpeg',buffer:Buffer.from('/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAACAAIDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD3+iiigD//2Q==','base64')},
};
const cases=[{id:1,locale:'en',files:[originals.pdf],text:''},{id:2,locale:'fa',files:[originals.png],text:''},{id:3,locale:'en',files:[originals.jpg],text:''},{id:4,locale:'fa',files:[originals.pdf,originals.png,originals.jpg],text:'Written answer with originals'}] as const;
function identity(project:string,caseId:number) {
  const suffix=`${project.includes('mobile')?2:1}${String(caseId).padStart(2,'0')}`;
  return {title:`E2E Attachment ${suffix}`,id:`f1600000-0000-0000-0000-${suffix.padStart(12,'0')}`};
}
async function list(request:Requests,assignment_id:string) {
  const result=await request.get(`${root}/list`,{params:{assignment_id}});expect(result.ok(),`${result.status()}: ${(await result.text()).slice(0,1000)}`).toBeTruthy();return result.json();
}
async function reserve(request:Requests,assignment_id:string,file=originals.pdf,request_id=randomUUID()) {
  return request.post(`${root}/reserve`,{data:{input:{assignment_id,request_id,filename:file.name,media_type:file.mimeType,byte_size:file.buffer.length,sha256:createHash('sha256').update(file.buffer).digest('hex')}}});
}

test.beforeEach(async({page})=>{await enforceOfflineAllowlist(page);watchConsole(page);});
test.afterEach(()=>{assertNoUnexpectedOrigins();assertNoConsoleErrors();});
for(const scenario of cases) {
  test(`private originals complete ${scenario.id} ${scenario.locale} @smoke @final @student @workflow-truth @accessibility`,async({page},info)=>{
    const identityForTest=identity(info.project.name,scenario.id);const fa=scenario.locale==='fa';
    await page.addInitScript(locale=>localStorage.setItem('edutalent_locale',locale),scenario.locale);
    await login(api(page));await page.goto('/dashboard/assignments');
    const card=page.getByText(identityForTest.title,{exact:true}).locator('xpath=ancestor::article[1]');
    await card.getByRole('button',{name:fa?'شروع تکلیف':'Start assignment',exact:true}).click();
    await page.getByRole('dialog').getByRole('button',{name:fa?'باز کردن ارسال من':'Open my submission',exact:true}).click();
    const dialog=page.getByRole('dialog');
    const text=dialog.getByLabel(fa?'ارسال من':'My submission',{exact:true});await expect(text).toBeEnabled();
    if(scenario.text)await text.fill(scenario.text);
    const picker=dialog.getByLabel(fa?'انتخاب فایل‌ها':'Choose files',{exact:true});
    await expect(picker).toBeEnabled();
    if(scenario.id===4) {
      await picker.setInputFiles({name:'empty.pdf',mimeType:'application/pdf',buffer:Buffer.alloc(0)});
      await expect(dialog.locator('#submission-files-error')).toBeVisible();
      await expect(dialog.getByTestId('submission-local-file')).toHaveCount(0);
      await picker.setInputFiles({name:'wrong.txt',mimeType:'text/plain',buffer:Buffer.from('not a supported file')});
      await expect(dialog.getByTestId('submission-local-file')).toHaveCount(0);
      await picker.setInputFiles({name:'oversized.pdf',mimeType:'application/pdf',buffer:Buffer.alloc(10*1024*1024+1)});
      await expect(dialog.getByTestId('submission-local-file')).toHaveCount(0);
    }
    const submit=dialog.getByRole('button',{name:fa?'ارسال تکلیف':'Send assignment',exact:true});
    const upload=dialog.getByRole('button',{name:fa?/^بارگذاری فایل‌های انتخاب‌شده \(\d+\)$/:/^Upload selected files \(\d+\)$/});
    if(scenario.id===4) {
      // The real repository rejects an unsupported filename extension even
      // when the browser reports a permitted MIME. The local row must remain removable.
      await picker.setInputFiles({...originals.jpg,name:'scan.jfif'});
      await page.route('**/api/submissions/attachments/reserve',async route=>{
        const rejected=await route.fetch();
        expect(rejected.ok()).toBeFalsy();
        expect(await rejected.text()).toContain('attachment_invalid');
        allowHttpResponse(`${root}/reserve`,rejected.status());
        await route.fulfill({response:rejected});
      });
      try {
        await upload.click();
        await expect(picker).toBeEnabled();
        const rejectedRow=dialog.getByTestId('submission-local-file');
        await expect(rejectedRow).toHaveCount(1);
        await expect(rejectedRow.getByText('بارگذاری تأیید نشد؛ دوباره تلاش کنید یا فایل را حذف کنید',{exact:true})).toBeVisible();
        await rejectedRow.getByRole('button',{name:'حذف فایل',exact:true}).click();
        await expect(rejectedRow).toHaveCount(0);
        await expect(picker).toBeEnabled();
        expect(await list(api(page),identityForTest.id)).toHaveLength(0);
      } finally { await page.unroute('**/api/submissions/attachments/reserve'); }
      // Invalid text is a definitive pre-commit rejection, not a lost response.
      const oversized='x'.repeat(100001);
      await text.fill(oversized);
      await page.route('**/api/submissions/finalize',async route=>{
        const rejected=await route.fetch();
        expect(rejected.ok()).toBeFalsy();
        expect(await rejected.text()).toContain('Invalid submission content');
        allowHttpResponse('/api/submissions/finalize',rejected.status());
        await route.fulfill({response:rejected});
      });
      try {
        await submit.click();
        await expect(dialog.getByRole('alert').filter({hasText:'پاسخ شما پذیرفته نشد'})).toBeVisible();
        await expect(text).toHaveValue(oversized);
        await expect(text).toBeEditable();
        await expect(picker).toBeEnabled();
        await expect(dialog.getByTestId('submission-receipt')).toHaveCount(0);
        await text.fill(scenario.text);
      } finally { await page.unroute('**/api/submissions/finalize'); }
    }
    await picker.setInputFiles([...scenario.files]);
    await expect(upload).toBeEnabled();
    await expect(upload).toHaveText(fa?`بارگذاری فایل‌های انتخاب‌شده (${scenario.files.length})`:`Upload selected files (${scenario.files.length})`);
    await expect(picker).toHaveClass(/sr-only/);
    await expect(dialog.getByText(fa?'انتخاب شده؛ هنوز بارگذاری نشده':'Selected — not uploaded',{exact:true})).toHaveCount(scenario.files.length);
    if(scenario.id===4) {
      // One upload fails before verification, a second commits but loses its
      // response, and the third succeeds. Other files must continue independently.
      allowHttpResponse(`${root}/upload`,503);
      let calls=0;
      let releaseUpload!:()=>void;
      let uploadReached!:()=>void;
      const heldUpload=new Promise<void>(resolve=>{releaseUpload=resolve;});
      const reachedUpload=new Promise<void>(resolve=>{uploadReached=resolve;});
      await page.route('**/api/submissions/attachments/upload?*',async route=>{
        calls++;
        if(calls===1) { uploadReached(); await heldUpload; await route.fulfill({status:503,body:'controlled failure'}); return; }
        if(calls===2) {
          const committed=await route.fetch();
          expect(committed.ok()).toBeTruthy();
          await route.fulfill({status:503,body:'controlled lost response'});
          return;
        }
        await route.continue();
      });
      try {
        await upload.click();
        try {
          await reachedUpload;
          await expect(dialog.getByTestId('submission-upload-progress')).toContainText('1 / 3');
          await expect(dialog.getByText('در حال بارگذاری و اعتبارسنجی…',{exact:true})).toBeVisible();
          await expect(submit).toBeDisabled();
          await expect(picker).toBeDisabled();
          await page.keyboard.press('Escape');
          await expect(dialog).toBeVisible();
        } finally { releaseUpload(); }
        await expect(picker).toBeEnabled();
        await expect(text).toHaveValue(scenario.text);
        await expect(submit).toBeDisabled();
        await expect(dialog.getByTestId('submission-local-file')).toHaveCount(1);
        await expect(dialog.getByText('بارگذاری تأیید نشد؛ دوباره تلاش کنید یا فایل را حذف کنید',{exact:true})).toBeVisible();
        await expect(dialog.getByTestId('submission-files-count')).toContainText('2');
        const before=await list(api(page),identityForTest.id);
        expect(before).toHaveLength(3);
        expect(before.filter((file:any)=>file.status==='ready')).toHaveLength(2);
      } finally {await page.unroute('**/api/submissions/attachments/upload?*');}
    }
    let releaseList!:()=>void;
    let listReached!:()=>void;
    const held=new Promise<void>(resolve=>{releaseList=resolve;});
    const reached=new Promise<void>(resolve=>{listReached=resolve;});
    await page.route('**/api/submissions/attachments/list*',async route=>{listReached();await held;await route.continue();});
    try {
      if(scenario.id===4) {
        await dialog.getByRole('button',{name:'تلاش دوباره این فایل',exact:true}).click();
      } else {
        await upload.click();
      }
      await reached;
      await expect(upload).toHaveCount(0);
      await expect(submit).toBeDisabled();
    } finally {releaseList();}
    await expect(picker).toBeEnabled();
    await page.unroute('**/api/submissions/attachments/list*');
    await expect.poll(async()=> (await list(api(page),identityForTest.id)).filter((f:any)=>f.status==='ready').length).toBe(scenario.files.length);
    await expect(upload).toHaveCount(0);
    const axe=await new AxeBuilder({page}).include('[role="dialog"]').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
    expect(axe.violations.filter(v=>v.impact==='serious'||v.impact==='critical')).toEqual([]);
    // Both locales expose the same file count and original bytes after finalize.
    let firstReceipt:any;
    if(scenario.id===4) {
      allowHttpResponse('/api/submissions/finalize',503);
      await page.route('**/api/submissions/finalize',async route=>{
        const accepted=await route.fetch();
        expect(accepted.ok()).toBeTruthy();
        firstReceipt=await accepted.json();
        await route.fulfill({status:503,body:'controlled lost finalize response'});
      });
      try {
        await submit.click();
        await expect(dialog.getByTestId('submission-receipt')).toHaveCount(0);
        await expect(dialog.getByRole('button',{name:'تلاش دوباره برای همان ارسال',exact:true})).toBeEnabled();
        await expect(text).toHaveValue(scenario.text);
        await expect(text).not.toBeEditable();
      } finally {await page.unroute('**/api/submissions/finalize');}
    }
    const finalResponse=page.waitForResponse(r=>r.url().includes('/api/submissions/finalize'));
    if(scenario.id===4) {
      await dialog.getByRole('button',{name:'تلاش دوباره برای همان ارسال',exact:true}).click();
    } else {
      await submit.click();
    }
    const accepted=await finalResponse;expect(accepted.ok()).toBeTruthy();
    const receipt=await accepted.json();
    if(scenario.id===4) expect(receipt).toEqual(firstReceipt);
    const visibleReceipt=dialog.getByTestId('submission-receipt');
    await expect(visibleReceipt).toBeVisible();
    await expect(visibleReceipt).toContainText(fa?'ارسال شد!':'Sent!');
    await expect(visibleReceipt.locator('#submission-receipt-heading')).toBeFocused();
    expect(receipt.accepted_file_count).toBe(scenario.files.length);
    await expect(visibleReceipt).toContainText(String(receipt.accepted_file_count));
    await visibleReceipt.getByRole('button',{name:fa?'بستن':'Close',exact:true}).click();
    await expect(dialog).toHaveCount(0);
    const files=await list(api(page),identityForTest.id);expect(files).toHaveLength(scenario.files.length);
    expect(files.every((f:any)=>f.status==='submitted')).toBeTruthy();
    for(const file of files) {
      const source=scenario.files.find(f=>f.name===file.filename)!;
      const downloaded=await api(page).get(`${root}/download`,{params:{id:file.id}});
      expect(downloaded.ok()).toBeTruthy();expect(downloaded.headers()['content-disposition']).toMatch(/^attachment;/);
      expect(downloaded.headers()['cache-control']).toContain('no-store');
      expect(await downloaded.body()).toEqual(source.buffer);
    }
    // Reconstruct the accepted receipt after a complete document reload.
    await page.reload();
    const reopenedCard=page.getByText(identityForTest.title,{exact:true}).locator('xpath=ancestor::article[1]');
    await expect(reopenedCard.getByTestId('assignment-milestones').locator('.et-assignment-milestone--complete')).toHaveCount(1);
    await reopenedCard.getByRole('button',{name:fa?'مشاهده کار ارسال‌شده':'View submitted work',exact:true}).click();
    const persisted=page.getByTestId('accepted-submission-receipt');
    await expect(persisted).toBeVisible();
    await expect(persisted).toContainText('1 / 1');
    await expect(persisted).toContainText(fa?`تعداد فایل‌های پذیرفته‌شده: ${files.length}`:`Accepted originals: ${files.length}`);
    await expect(persisted.getByRole('button',{name:fa?'دریافت اصل فایل':'Download original',exact:true})).toHaveCount(files.length);
    await expect(page.getByRole('dialog').getByRole('button',{name:fa?'ارسال دوباره':'Submit a new attempt',exact:true})).toHaveCount(0);
    await expect(persisted.locator('textarea')).toHaveCount(0);
    if(scenario.text) await expect(persisted).toContainText(scenario.text);
    const receiptDialog=page.getByRole('dialog');
    await info.attach(`accepted-receipt-${scenario.locale}-${info.project.name}`,{body:await receiptDialog.screenshot({animations:'disabled'}),contentType:'image/png'});
    // One file-only journey per language exercises the complete reflow matrix.
    if(scenario.id===1 || scenario.id===2) {
      const originalViewport=page.viewportSize();
      const originalDark=await page.evaluate(()=>document.documentElement.classList.contains('dark'));
      await page.emulateMedia({reducedMotion:'reduce'});
      try {
        for(const width of [320,375,430,1280]) {
          await page.setViewportSize({width,height:800});
          for(const dark of [false,true]) {
            await page.evaluate(value=>document.documentElement.classList.toggle('dark',value),dark);
            await expect.poll(()=>receiptDialog.getByTestId('assignment-milestones').evaluate(el=>{
              const style=getComputedStyle(el);
              return style.color;
            })).toBe(dark?'rgb(243, 245, 255)':'rgb(27, 32, 65)');
            await expect(receiptDialog.getByTestId('assignment-milestones').locator('[aria-current="step"]')).toBeVisible();
            expect(await receiptDialog.locator('.et-ui-dialog__body').evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBeTruthy();
            const downloadBox=await persisted.getByRole('button',{name:fa?'دریافت اصل فایل':'Download original',exact:true}).first().boundingBox();
            expect(downloadBox?.height??0).toBeGreaterThanOrEqual(44);
            const axe=await new AxeBuilder({page}).include('[role="dialog"]').withTags(['wcag2a','wcag2aa','wcag21aa','wcag22aa']).analyze();
            expect(axe.violations.filter(v=>v.impact==='serious'||v.impact==='critical')).toEqual([]);
            if(width===320||width===1280) await info.attach(`student-receipt-${scenario.locale}-${width}-${dark?'dark':'light'}`,{body:await receiptDialog.screenshot({animations:'disabled'}),contentType:'image/png'});
          }
        }
        await page.evaluate(()=>{document.documentElement.style.zoom='2';});
        expect(await receiptDialog.locator('.et-ui-dialog__body').evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBeTruthy();
        await expect(persisted.getByRole('button',{name:fa?'دریافت اصل فایل':'Download original',exact:true}).first()).toBeVisible();
      } finally {
        await page.evaluate(value=>{document.documentElement.style.zoom='';document.documentElement.classList.toggle('dark',value);},originalDark);
        if(originalViewport)await page.setViewportSize(originalViewport);
      }
    }
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await login(api(page),'e2e-attachment-teacher@example.test');
    const teacherFiles=await list(api(page),identityForTest.id);expect(teacherFiles).toHaveLength(files.length);
    expect((await api(page).get(`${root}/download`,{params:{id:files[0].id}})).ok()).toBeTruthy();
    await page.goto('/dashboard/submissions');
    // The original control is also rendered in the real Teacher grading dialog.
    const teacherCard=page.getByText(identityForTest.title,{exact:true}).locator('xpath=ancestor::div[contains(@class,"rounded-xl")][1]');
    await teacherCard.getByRole('button').last().click();
    await expect(page.getByRole('dialog').getByRole('button',{name:fa?'دریافت اصل فایل':'Download original',exact:true})).toHaveCount(files.length);
    const downloadEvent=page.waitForEvent('download');
    await page.getByRole('dialog').getByRole('button',{name:fa?'دریافت اصل فایل':'Download original',exact:true}).first().click();
    const download=await downloadEvent;const path=await download.path();expect(path).not.toBeNull();
    expect(createHash('sha256').update(await readFile(path!)).digest('hex')).toBe(files[0].sha256);
    for(const email of ['e2e-student-b@example.test','e2e-teacher-b@example.test','e2e-parent-a@example.test','e2e-manager-a@example.test','e2e-admin@example.test']) {
      await login(api(page),email);
      expect((await api(page).get(`${root}/download`,{params:{id:files[0].id}})).status()).toBe(403);
    }
  });
}

test('upload retries, limits and incomplete finalization stay truthful @smoke @final @student @workflow-truth',async({page,browser},info)=>{
  // Three accepted attempts, isolated actors, two bounded 20-second receipt
  // waits and a 25-second cleanup poll share this serial journey. Full browser
  // acceptance reached the final grade-policy assertions at 120s under load.
  // Bound only the aggregate journey at 180s; individual waits stay unchanged.
  test.setTimeout(180_000);
  await page.addInitScript(()=>localStorage.setItem('edutalent_locale','en'));
  await login(api(page));const request=api(page);const {id,title}=identity(info.project.name,90);
  const token=randomUUID();let result=await reserve(request,id,originals.pdf,token);expect(result.ok(),`${result.status()}: ${(await result.text()).slice(0,1000)}`).toBeTruthy();const attachment=await result.json();
  result=await reserve(request,id,originals.pdf,token);expect(result.ok(),`${result.status()}: ${(await result.text()).slice(0,1000)}`).toBeTruthy();expect((await result.json()).id).toBe(attachment.id);
  expect(await list(request,id)).toHaveLength(1);
  let finalized=await request.post('/api/submissions/finalize',{data:{assignment_id:id,content:'preserved answer',request_id:randomUUID(),expected_revision:null,attachment_ids:[attachment.id]}});
  expect(finalized.ok()).toBeFalsy();
  let saved=await request.post('/api/submissions/get_for_assignment',{data:{assignment_id:id}});expect(saved.ok()).toBeTruthy();expect(await saved.json()).toBeNull();
  try {
    expect((await request.post('http://127.0.0.1:9100/__e2e/storage-mode',{data:{mode:'unavailable'}})).ok()).toBeTruthy();
    const upload=await request.post(`${root}/upload?id=${attachment.id}`,{data:originals.pdf.buffer,headers:{'content-type':'application/pdf'}});expect(upload.status()).toBe(503);
    expect((await list(request,id))[0].status).toBe('pending');
  } finally {await request.post('http://127.0.0.1:9100/__e2e/storage-mode',{data:{mode:'ready'}});}
  for(let attempt=0;attempt<2;attempt++) expect((await request.post(`${root}/upload?id=${attachment.id}`,{data:originals.pdf.buffer,headers:{'content-type':'application/pdf'}})).ok()).toBeTruthy();
  expect(await list(request,id)).toHaveLength(1);
  const finalizeToken=randomUUID();const data={assignment_id:id,content:'preserved answer',request_id:finalizeToken,expected_revision:null,attachment_ids:[attachment.id]};
  finalized=await request.post('/api/submissions/finalize',{data});expect(finalized.ok()).toBeTruthy();const first=await finalized.json();
  finalized=await request.post('/api/submissions/finalize',{data});expect(finalized.ok()).toBeTruthy();expect(await finalized.json()).toEqual(first);
  expect((await request.post('/api/submissions/finalize',{data:{...data,content:'stale overwrite',request_id:randomUUID()}})).ok()).toBeFalsy();
  expect((await request.post(`${root}/remove`,{data:{attachment_id:attachment.id}})).ok()).toBeFalsy();
  // A default one-attempt assignment cannot reserve or finalize more work.
  expect((await reserve(request,id)).ok()).toBeFalsy();
  const eligibility=async()=>{
    const r=await request.post('/api/submissions/eligibility',{data:{assignment_id:id}});
    expect(r.ok()).toBeTruthy();return r.json();
  };
  expect(await eligibility()).toMatchObject({max_attempts:1,used_attempts:1,remaining_attempts:0,can_submit:false,reason:'attempt_limit_reached'});
  expect(first).toMatchObject({attempt_number:1,accepted_file_count:1});
  expect((await request.post('/api/submissions/submit',{data:{assignment_id:id,content:'legacy stale overwrite'}})).ok()).toBeFalsy();
  const parent=id.replace('f1600000','f0600000');
  await page.goto('/dashboard/assignments');
  const card=page.getByText(title,{exact:true}).locator('xpath=ancestor::article[1]');
  await card.getByRole('button',{name:'View submitted work',exact:true}).click();
  const acceptedWork=page.getByTestId('accepted-submission-receipt');
  const details=page.getByRole('dialog');
  await expect(acceptedWork).toContainText('preserved answer');
  await expect(acceptedWork).toContainText('1 / 1');
  await expect(details.getByRole('button',{name:'Submit a new attempt',exact:true})).toHaveCount(0);
  const teacherContext=await browser.newContext({baseURL:process.env.E2E_BASE_URL??'http://127.0.0.1:8080'});
  const otherStudentContext=await browser.newContext({baseURL:process.env.E2E_BASE_URL??'http://127.0.0.1:8080'});
  try {
    const teacherPage=await teacherContext.newPage();
    const teacherRequest=api(teacherPage);
    const teacherPolicy=(expected_version:number,max_attempts:number)=>teacherRequest.post('/api/assignments/update_submission_policy',{data:{assignment_id:parent,expected_version,max_attempts}});
    await login(teacherRequest,'e2e-teacher-b@example.test');
    expect((await teacherPolicy(1,3)).ok()).toBeFalsy();
    await login(teacherRequest,'e2e-attachment-teacher@example.test');
    const raised=await teacherPolicy(1,3);expect(raised.ok()).toBeTruthy();
    expect(await raised.json()).toMatchObject({max_attempts:3,version:2,usage:[{used_attempts:1,graded:false,students:1}]});
    const canonical=await teacherRequest.post('/api/assignments/get_by_id',{data:{assignment_id:parent}});
    expect(canonical.ok()).toBeTruthy();
    expect(await canonical.json()).toMatchObject({max_submission_attempts:3,submission_policy_version:2});
    expect((await teacherPolicy(1,2)).ok()).toBeFalsy();
    // The mounted receipt updates from canonical reads without a click or reload.
    await expect(acceptedWork).toContainText('1 / 3',{timeout:20_000});
    await expect(acceptedWork).toContainText('preserved answer');
    await expect(acceptedWork.getByRole('button',{name:'Download original',exact:true})).toHaveCount(1);
    await expect(details.getByRole('button',{name:'Submit a new attempt',exact:true})).toBeEnabled();
    await details.getByRole('button',{name:'Submit a new attempt',exact:true}).click();
    await expect(page.getByRole('dialog').locator('textarea')).toHaveValue('');
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await card.getByRole('button',{name:'View submitted work',exact:true}).click();
    await expect(acceptedWork).toContainText('preserved answer');
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    expect(await eligibility()).toMatchObject({max_attempts:3,used_attempts:1,remaining_attempts:2,can_submit:true,reason:'eligible'});
    expect((await request.post('/api/submissions/submit',{data:{assignment_id:id,content:'legacy bypass after policy raise'}})).ok()).toBeFalsy();
    const bad={...originals.png,name:'pretend.pdf',mimeType:'application/pdf'};result=await reserve(request,id,bad);expect(result.ok(),`${result.status()}: ${(await result.text()).slice(0,1000)}`).toBeTruthy();const badId=(await result.json()).id;
    expect((await request.post(`${root}/upload?id=${badId}`,{data:bad.buffer,headers:{'content-type':'application/pdf'}})).status()).toBe(415);
    expect((await request.post(`${root}/remove`,{data:{attachment_id:badId}})).ok()).toBeTruthy();
    expect((await reserve(request,id,{...originals.pdf,name:'work.svg',mimeType:'image/svg+xml'})).ok()).toBeFalsy();
    const oversized={input:{assignment_id:id,request_id:randomUUID(),filename:'large.pdf',media_type:'application/pdf',byte_size:10485761,sha256:'a'.repeat(64)}};
    expect((await request.post(`${root}/reserve`,{data:oversized})).ok()).toBeFalsy();
    // Total bytes and file count are reserved under the assignment row lock,
    // including incomplete uploads. Failed uploads cannot evade either bound.
    const reserved:string[]=[];
    for(let n=0;n<2;n++) {
      const r=await request.post(`${root}/reserve`,{data:{input:{...oversized.input,request_id:randomUUID(),filename:`large${n}.pdf`,byte_size:9*1024*1024}}});
      expect(r.ok()).toBeTruthy();reserved.push((await r.json()).id);
    }
    expect((await request.post(`${root}/reserve`,{data:{input:{...oversized.input,request_id:randomUUID(),byte_size:9*1024*1024}}})).ok()).toBeFalsy();
    for(const attachment_id of reserved)expect((await request.post(`${root}/remove`,{data:{attachment_id}})).ok()).toBeTruthy();
    for(let n=0;n<5;n++)expect((await reserve(request,id)).ok()).toBeTruthy();
    expect((await reserve(request,id)).ok()).toBeFalsy();
    const unsubmitted=(await list(request,id)).find((f:any)=>f.status==='pending');
    expect(unsubmitted).toBeTruthy();
    const otherStudentRequest=api(await otherStudentContext.newPage());
    await login(otherStudentRequest,'e2e-student-b@example.test');
    expect((await otherStudentRequest.post(`${root}/upload?id=${unsubmitted.id}`,{data:originals.pdf.buffer,headers:{'content-type':'application/pdf'}})).status()).toBe(403);
    expect((await otherStudentRequest.post(`${root}/remove`,{data:{attachment_id:unsubmitted.id}})).ok()).toBeFalsy();
    expect((await request.post(`${root}/upload?id=${unsubmitted.id}`,{data:originals.pdf.buffer,headers:{'content-type':'application/pdf'}})).ok()).toBeTruthy();
    const objectKeys=async()=> (await request.get('http://127.0.0.1:9100/__e2e/submission-objects')).json() as Promise<string[]>;
    expect((await objectKeys()).filter(k=>k.endsWith(`/${attachment.id}`))).toHaveLength(1);
    expect((await objectKeys()).filter(k=>k.endsWith(`/${unsubmitted.id}`))).toHaveLength(1);
    expect((await request.post(`${root}/remove`,{data:{attachment_id:unsubmitted.id}})).ok()).toBeTruthy();
    await expect.poll(async()=> (await objectKeys()).filter(k=>k.endsWith(`/${unsubmitted.id}`)).length,{timeout:25_000}).toBe(0);
    expect((await objectKeys()).filter(k=>k.endsWith(`/${attachment.id}`))).toHaveLength(1);
    // Remove only unfinished candidate files. Accepted originals remain available.
    for(const file of await list(request,id)){
      if(file.status!=='submitted')expect((await request.post(`${root}/remove`,{data:{attachment_id:file.id}})).ok()).toBeTruthy();
    }
    const secondData={...data,content:'second accepted answer',expected_revision:first.accepted_revision,request_id:randomUUID()};
    const second=await request.post('/api/submissions/finalize',{data:secondData});
    expect(second.ok()).toBeTruthy();const receipt2=await second.json();
    expect(receipt2).toMatchObject({attempt_number:2,accepted_file_count:1});
    expect(receipt2.accepted_revision).not.toBe(first.accepted_revision);
    expect(await eligibility()).toMatchObject({used_attempts:2,remaining_attempts:1,can_submit:true});
    // The same request replays even after a different attempt was accepted.
    const oldReplay=await request.post('/api/submissions/finalize',{data});
    expect(oldReplay.ok()).toBeTruthy();expect(await oldReplay.json()).toEqual(first);
    expect((await request.post('/api/submissions/finalize',{data:{...data,content:'changed replay'}})).ok()).toBeFalsy();
    expect((await teacherRequest.post('/api/teacher/submissions/grade',{data:{submission_id:first.id,expected_revision:first.accepted_revision,grade:90,feedback:null}})).ok()).toBeFalsy();
    // Keep the previous immutable receipt mounted while canonical HTTP calls send
    // a newer attempt without originals. Both the text and files must follow
    // the accepted revision, not the old attachment component's cached list.
    await card.getByRole('button',{name:'View submitted work',exact:true}).click();
    await expect(acceptedWork).toContainText('second accepted answer');
    await expect(acceptedWork).toContainText('2 / 3');
    await expect(acceptedWork.getByRole('button',{name:'Download original',exact:true})).toHaveCount(1);
    const thirdData={...secondData,content:'third accepted answer',expected_revision:receipt2.accepted_revision,request_id:randomUUID(),attachment_ids:[]};
    const competingData={...thirdData,content:'competing third answer',request_id:randomUUID()};
    const [third,competing]=await Promise.all([request.post('/api/submissions/finalize',{data:thirdData}),request.post('/api/submissions/finalize',{data:competingData})]);
    expect(Number(third.ok())+Number(competing.ok())).toBe(1);
    const winner=third.ok()?thirdData:competingData;
    const receipt3=await (third.ok()?third:competing).json();
    const retry=await request.post('/api/submissions/finalize',{data:winner});expect(retry.ok()).toBeTruthy();expect(await retry.json()).toEqual(receipt3);
    expect(receipt3).toMatchObject({attempt_number:3,accepted_file_count:0});
    await expect(acceptedWork).toContainText(winner.content,{timeout:20_000});
    await expect(acceptedWork).toContainText('3 / 3');
    await expect(acceptedWork.getByRole('button',{name:'Download original',exact:true})).toHaveCount(0);
    await page.keyboard.press('Escape');
    await expect(details).toHaveCount(0);
    expect(await eligibility()).toMatchObject({used_attempts:3,remaining_attempts:0,can_submit:false});
    expect((await request.post('/api/submissions/finalize',{data:{...thirdData,request_id:randomUUID(),expected_revision:receipt3.accepted_revision}})).ok()).toBeFalsy();
    expect((await list(request,id))).toHaveLength(0);
    expect(await (await request.get(`${root}/download`,{params:{id:attachment.id}})).body()).toEqual(originals.pdf.buffer);
    const lowered=await teacherPolicy(2,1);expect(lowered.ok()).toBeTruthy();
    expect(await eligibility()).toMatchObject({max_attempts:1,used_attempts:3,remaining_attempts:0,can_submit:false});
    saved=await request.post('/api/submissions/get_for_assignment',{data:{assignment_id:id}});
    expect(saved.ok()).toBeTruthy();expect(await saved.json()).toMatchObject({content:winner.content,attempt_number:3,accepted_file_count:0});
    const official=await teacherRequest.post('/api/teacher/submissions/grade',{data:{submission_id:receipt3.id,expected_revision:receipt3.accepted_revision,grade:90,feedback:'Reviewed latest attempt'}});
    expect(official.ok()).toBeTruthy();
    expect((await teacherPolicy(3,4)).ok()).toBeTruthy();
    expect(await eligibility()).toMatchObject({max_attempts:4,used_attempts:3,remaining_attempts:1,can_submit:false,graded:true,reason:'graded'});
    expect((await reserve(request,id)).ok()).toBeFalsy();
    expect((await request.post('/api/submissions/finalize',{data:{...winner,request_id:randomUUID(),expected_revision:receipt3.accepted_revision}})).ok()).toBeFalsy();
  } finally {
    await otherStudentContext.close();
    await teacherContext.close();
  }
});

test('simultaneous finalize, grade and policy reduction serialize accepted work @smoke @final @student @teacher @workflow-truth',async({page,browser},info)=>{
  const {id}=identity(info.project.name,91);
  const parent=id.replace('f1600000','f0600000');
  const learner=api(page);
  await login(learner);
  // Independent authenticated contexts; grade and policy are concurrent HTTP
  // requests, not a shared transaction or a simulated repository call.
  const teacherContext=await browser.newContext({baseURL:process.env.E2E_BASE_URL??'http://127.0.0.1:8080'});
  try {
    const teacher=api(await teacherContext.newPage());
    await login(teacher,'e2e-attachment-teacher@example.test');
    const firstData={assignment_id:id,content:'First accepted answer',request_id:randomUUID(),expected_revision:null,attachment_ids:[]};
    const first=await learner.post('/api/submissions/finalize',{data:firstData});
    expect(first.ok(),await first.text()).toBeTruthy();
    const receipt=await first.json();
    expect(receipt).toMatchObject({attempt_number:1,accepted_file_count:0});
    const nextData={...firstData,content:'Second accepted answer',request_id:randomUUID(),expected_revision:receipt.accepted_revision};
    const grade=(revision:string)=>teacher.post('/api/teacher/submissions/grade',{data:{submission_id:receipt.id,expected_revision:revision,grade:90,feedback:'Reviewed exact revision'}});
    const [next,oldGrade,policy]=await Promise.all([
      learner.post('/api/submissions/finalize',{data:nextData}),
      grade(receipt.accepted_revision),
      teacher.post('/api/assignments/update_submission_policy',{data:{assignment_id:parent,expected_version:1,max_attempts:1}})
    ]);
    expect(policy.ok(),await policy.text()).toBeTruthy();
    expect(await policy.json()).toMatchObject({max_attempts:1,version:2});
    // No serial history can accept both a new revision and a grade of the
    // previous revision. In particular, an internal failure is not a valid
    // denial and cannot be used to make the test pass.
    expect(Number(next.ok())+Number(oldGrade.ok())).toBe(1);
    let latest=receipt;
    let expectedContent=firstData.content;
    if(next.ok()){
      latest=await next.json();
      expect(latest).toMatchObject({attempt_number:2,accepted_file_count:0});
      expect(latest.accepted_revision).not.toBe(receipt.accepted_revision);
      expect(await oldGrade.text()).toMatch(/grading\.stale_submission/);
      expectedContent=nextData.content;
      const currentGrade=await grade(latest.accepted_revision);
      expect(currentGrade.ok(),await currentGrade.text()).toBeTruthy();
    }else{
      expect(await next.text()).toMatch(/submission_attempt_limit|already been graded/);
    }
    const read=await learner.post('/api/submissions/get_for_assignment',{data:{assignment_id:id}});
    expect(read.ok()).toBeTruthy();
    expect(await read.json()).toMatchObject({revision:latest.accepted_revision,content:expectedContent,attempt_number:latest.attempt_number,grade:'90/100',feedback:'Reviewed exact revision'});
    const eligible=await learner.post('/api/submissions/eligibility',{data:{assignment_id:id}});
    expect(eligible.ok()).toBeTruthy();
    expect(await eligible.json()).toMatchObject({max_attempts:1,used_attempts:latest.attempt_number,remaining_attempts:0,can_submit:false,graded:true,reason:'graded',accepted_revision:latest.accepted_revision,policy_version:2});
    const replay=await learner.post('/api/submissions/finalize',{data:firstData});
    expect(replay.ok()).toBeTruthy();
    expect(await replay.json()).toEqual(receipt);
    expect((await reserve(learner,id)).ok()).toBeFalsy();
  }finally{
    await teacherContext.close();
  }
});
