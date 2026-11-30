use crate::i18n::use_locale;
use api::server_functions::submission_attachment_functions::*;
use dioxus::prelude::*;
use uuid::Uuid;

#[derive(Clone, PartialEq)]
struct LocalFile {
    request_id: Uuid,
    filename: String,
    media_type: String,
    bytes: Vec<u8>,
    reserved_id: Option<Uuid>,
    reservation_uncertain: bool,
}

#[cfg(target_arch = "wasm32")]
impl LocalFile {
    fn intent(&self, assignment_id: Uuid) -> AttachmentIntent {
        use sha2::{Digest, Sha256};
        AttachmentIntent {
            assignment_id,
            request_id: self.request_id,
            filename: self.filename.clone(),
            media_type: self.media_type.clone(),
            byte_size: self.bytes.len() as i64,
            sha256: format!("{:x}", Sha256::digest(&self.bytes)),
        }
    }
}

#[component]
pub fn SubmissionFiles(
    assignment_id: Uuid,
    #[props(default = false)] editable: bool,
    attachments: Signal<Vec<SubmissionAttachment>>,
    busy: Signal<bool>,
    loaded: Signal<bool>,
    unuploaded: Signal<bool>,
) -> Element {
    let locale = use_locale();
    let mut pending = use_signal(Vec::<LocalFile>::new);
    let mut reused_originals = use_signal(Vec::<Uuid>::new);
    let mut error = use_signal(|| false);
    let mut active_upload = use_signal(|| None::<(Uuid, bool)>);
    let mut batch_position = use_signal(|| None::<(usize, usize)>);
    let mut failed_uploads = use_signal(Vec::<Uuid>::new);
    let mut epoch = use_signal(|| 0_u64);
    let mut current = use_resource(move || {
        let _ = epoch();
        async move { list_submission_attachments(assignment_id).await }
    });
    use_effect(move || match current.read().as_ref() {
        Some(Ok(files)) => {
            // A response can be lost after verification. Only the canonical
            // attachment ID and Ready state can settle a local upload.
            let verified: Vec<_> = pending
                .peek()
                .iter()
                .filter(|local| {
                    files.iter().any(|remote| {
                        local.reserved_id == Some(remote.id)
                            && remote.status == AttachmentStatus::Ready
                    })
                })
                .map(|local| local.request_id)
                .collect();
            if !verified.is_empty() {
                pending.with_mut(|items| items.retain(|item| !verified.contains(&item.request_id)));
                failed_uploads.with_mut(|ids| ids.retain(|id| !verified.contains(id)));
                if failed_uploads.peek().is_empty() {
                    error.set(false);
                }
            }
            // Accepted originals are read-only and never silently carried into a new draft.
            attachments.set(
                files
                    .iter()
                    .filter(|file| {
                        if editable {
                            file.status != AttachmentStatus::Submitted
                                || reused_originals().contains(&file.id)
                        } else {
                            file.status == AttachmentStatus::Submitted
                        }
                    })
                    .cloned()
                    .collect(),
            );
            loaded.set(true);
        }
        Some(Err(_)) => {
            loaded.set(false);
            error.set(true);
        }
        None => {}
    });
    use_effect(move || {
        unuploaded.set(
            !pending().is_empty()
                || attachments()
                    .iter()
                    .any(|file| file.status == AttachmentStatus::Pending),
        );
    });
    let upload = Callback::new(move |requested: Option<Uuid>| {
        if busy() || !loaded() || pending().is_empty() {
            return;
        }
        let selected: Vec<_> = pending()
            .into_iter()
            .filter(|file| match requested {
                Some(id) => id == file.request_id,
                None => !failed_uploads().contains(&file.request_id),
            })
            .collect();
        if selected.is_empty() {
            return;
        }
        busy.set(true);
        error.set(false);
        spawn(async move {
            #[cfg(target_arch = "wasm32")]
            {
                let total = selected.len();
                for (index, file) in selected.into_iter().enumerate() {
                    batch_position.set(Some((index + 1, total)));
                    let intent = file.intent(assignment_id);
                    active_upload.set(Some((file.request_id, false)));
                    let request_id = file.request_id;
                    let reserved = match reserve_submission_attachment(intent).await {
                        Ok(value) => value,
                        Err(failure) => {
                            // A known metadata/limit rejection did not create a new
                            // reservation. Preserve any earlier uncertainty, however.
                            let raw = failure.to_string();
                            if !raw.contains("attachment_invalid")
                                && !raw.contains("attachment_limit")
                            {
                                pending.with_mut(|files| {
                                    if let Some(item) =
                                        files.iter_mut().find(|item| item.request_id == request_id)
                                    {
                                        item.reservation_uncertain = true;
                                    }
                                });
                            }
                            error.set(true);
                            failed_uploads.with_mut(|ids| {
                                if !ids.contains(&file.request_id) {
                                    ids.push(file.request_id);
                                }
                            });
                            continue;
                        }
                    };
                    pending.with_mut(|files| {
                        if let Some(item) =
                            files.iter_mut().find(|item| item.request_id == request_id)
                        {
                            item.reserved_id = Some(reserved.id);
                        }
                    });
                    active_upload.set(Some((file.request_id, true)));
                    let result = gloo_net::http::Request::post(&format!(
                        "/api/submissions/attachments/upload?id={}",
                        reserved.id
                    ))
                    .header("Content-Type", &file.media_type)
                    .body(file.bytes);
                    let success = reserved.status == AttachmentStatus::Ready
                        || match result {
                            Ok(request) => request.send().await.is_ok_and(|r| r.ok()),
                            Err(_) => false,
                        };
                    if !success {
                        error.set(true);
                        failed_uploads.with_mut(|ids| {
                            if !ids.contains(&file.request_id) {
                                ids.push(file.request_id);
                            }
                        });
                        continue;
                    }
                    failed_uploads.with_mut(|ids| ids.retain(|id| *id != file.request_id));
                    pending.with_mut(|files| files.retain(|p| p.request_id != file.request_id));
                }
                // Refresh even after failure: a lost response may have committed
                // the intent or verified bytes. The same token remains retryable.
                active_upload.set(None);
                batch_position.set(None);
                loaded.set(false);
                epoch.set(epoch() + 1);
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = selected;
            busy.set(false);
        });
    });
    rsx! {
        section { class:"space-y-3", "aria-label":locale.t("submission.files.title"),
            h3 { class:"font-semibold", "{locale.t(\"submission.files.title\")}" }
            if error() {
                p { id:"submission-files-error",role:"alert",class:"text-sm text-red-800 dark:text-red-200", "{locale.t(\"submission.files.error\")}" }
            }
            if !loaded() {
                p {role:"status", "{locale.t(\"submission.files.refreshing\")}"}
                button { class:"et-ui-button et-ui-button--md et-ui-button--secondary", disabled:busy(), onclick:move |_|{error.set(false);current.restart();}, "{locale.t(\"common.refresh\")}" }
            }
            if editable {
                if let Some(Ok(remote)) = current.read().as_ref() {
                    if remote.iter().any(|f| f.status == AttachmentStatus::Submitted) {
                        fieldset { class:"space-y-2 rounded-lg border border-gray-200 p-3 dark:border-gray-700", disabled:busy() || !loaded(),
                            legend { class:"font-medium", "{locale.t(\"submission.files.reuse_title\")}" }
                            p { class:"text-sm text-gray-600 dark:text-gray-300", "{locale.t(\"submission.files.reuse_help\")}" }
                            for file in remote.iter().filter(|f| f.status == AttachmentStatus::Submitted).cloned() {
                                div { key:"{file.id}",class:"flex flex-wrap items-center gap-2",
                                    label { class:"flex min-h-[44px] min-w-0 items-center gap-2",
                                        input {
                                            r#type:"checkbox",
                                            checked:reused_originals().contains(&file.id),
                                            onchange:move |_|{
                                                if busy() || !loaded() {return;}
                                                let id=file.id;
                                                if reused_originals().contains(&id) {
                                                    reused_originals.with_mut(|ids|ids.retain(|value|*value!=id));
                                                } else {
                                                    let remote=attachments();
                                                    let local=pending();
                                                    let distinct_local=local.iter().filter(|p| !remote.iter().any(|f| p.reserved_id==Some(f.id)));
                                                    let count=remote.len()+distinct_local.clone().count()+1;
                                                    let bytes=remote.iter().map(|f|f.byte_size).sum::<i64>()+distinct_local.map(|p|p.bytes.len() as i64).sum::<i64>()+file.byte_size;
                                                    if count>MAX_SUBMISSION_FILES || bytes>MAX_SUBMISSION_FILE_BYTES as i64 {
                                                        error.set(true);return;
                                                    }
                                                    reused_originals.with_mut(|ids|ids.push(id));
                                                }
                                            }
                                        }
                                        span { class:"min-w-0 break-all", "{file.filename}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for file in attachments().into_iter().filter(|f| (!editable || f.status!=AttachmentStatus::Submitted) && !pending().iter().any(|p| p.reserved_id==Some(f.id))) {
                div { key:"{file.id}",class:"flex flex-wrap items-center gap-3 rounded-lg border p-3",
                    bdi { class:"min-w-0 break-all", "{file.filename}" }
                    bdi { dir:"ltr", class:"text-sm", "{file.byte_size} B" }
                    span { class:"text-sm", {locale.t(match file.status {AttachmentStatus::Pending=>"submission.files.pending",AttachmentStatus::Ready=>"submission.files.ready",AttachmentStatus::Submitted=>"submission.files.submitted"})} }
                    if file.status!=AttachmentStatus::Pending {
                        DownloadOriginal { file:file.clone() }
                    }
                    if editable && file.status!=AttachmentStatus::Submitted {
                        if file.status == AttachmentStatus::Pending {
                            p { class:"text-sm", "{locale.t(\"submission.files.incomplete_saved\")}" }
                        }
                        button { class:"et-ui-button et-ui-button--lg et-ui-button--secondary",disabled:busy() || !loaded(),
                            onclick:move |_|{busy.set(true);spawn(async move{if remove_submission_attachment(file.id).await.is_err(){error.set(true);}loaded.set(false);epoch.set(epoch()+1);busy.set(false);});},
                            "{locale.t(\"submission.files.remove\")}"
                        }
                    }
                }
            }
            for file in pending() {
                div { key:"{file.request_id}","data-testid":"submission-local-file",class:"flex flex-wrap items-center gap-3 rounded-lg border p-3",
                    bdi {class:"min-w-0 break-all", "{file.filename}"}
                    bdi {dir:"ltr", class:"text-sm", "{file.bytes.len()} B"}
                    span {role:"status", class:"text-sm",
                        {locale.t(match active_upload() {
                            Some((id, true)) if id == file.request_id => "submission.files.transferring",
                            Some((id, false)) if id == file.request_id => "submission.files.checking",
                            _ if failed_uploads().contains(&file.request_id) => "submission.files.failed",
                            _ => "submission.files.selected",
                        })}
                    }
                    if failed_uploads().contains(&file.request_id) {
                        button {class:"et-ui-button et-ui-button--lg et-ui-button--secondary",disabled:busy() || !loaded(),
                            onclick:move |_| upload.call(Some(file.request_id)),
                            "{locale.t(\"submission.files.retry_one\")}"
                        }
                    }
                    button {class:"et-ui-button et-ui-button--lg et-ui-button--secondary",disabled:busy() || !loaded(),
                        onclick:move |_|{
                            let file=file.clone();let uncertain=file.reservation_uncertain;busy.set(true);
                            spawn(async move{
                                // If the reservation response was lost, resolve the original
                                // idempotent intent before removing it. Never guess by filename.
                                let id = match file.reserved_id {
                                    Some(id) => Ok(Some(id)),
                                    None if uncertain => {
                                        #[cfg(target_arch="wasm32")]
                                        { match reserve_submission_attachment(file.intent(assignment_id)).await {
                                            Ok(value) => Ok(Some(value.id)),
                                            // Metadata rejection occurs before reservation;
                                            // limit rejection follows the existing-token lookup.
                                            Err(failure) if failure.to_string().contains("attachment_invalid") || failure.to_string().contains("attachment_limit") => Ok(None),
                                            Err(_) => Err(()),
                                        } }
                                        #[cfg(not(target_arch="wasm32"))]
                                        { Err(()) }
                                    }
                                    None => Ok(None),
                                };
                                let removed=match id{Ok(Some(id))=>remove_submission_attachment(id).await.is_ok(),Ok(None)=>true,Err(())=>false};
                                if removed{pending.with_mut(|files|files.retain(|p|p.request_id!=file.request_id));failed_uploads.with_mut(|ids|ids.retain(|id|*id!=file.request_id));loaded.set(false);epoch.set(epoch()+1);}else{error.set(true);}
                                busy.set(false);
                            });
                        },
                        "{locale.t(\"submission.files.remove\")}"
                    }
                }
            }
            if editable {
                p { id:"submission-files-help",class:"text-sm text-gray-700 dark:text-gray-300", "{locale.t(\"submission.files.limits\")}" }
                div { class:"rounded-xl border border-dashed border-gray-300 p-3 dark:border-gray-600",
                input { id:"submission-files-picker",class:"peer sr-only",r#type:"file",multiple:true,accept:"application/pdf,image/jpeg,image/png,.pdf,.jpg,.jpeg,.png",disabled:busy() || !loaded(),
                    "aria-describedby": if error() { "submission-files-help submission-files-error" } else { "submission-files-help" },
                    onchange:move |_|{
                        #[cfg(target_arch="wasm32")]
                        {
                            use wasm_bindgen::JsCast;
                            let input=web_sys::window().and_then(|w|w.document()).and_then(|d|d.get_element_by_id("submission-files-picker")).and_then(|e|e.dyn_into::<web_sys::HtmlInputElement>().ok());
                            if let Some(input)=input {
                                let files:Vec<_>=input.files().map(|files|(0..files.length()).filter_map(|i|files.get(i)).collect()).unwrap_or_default();
                                if files.is_empty() { return; }
                                let remote:Vec<_>=attachments().into_iter().filter(|f| !pending().iter().any(|p| p.reserved_id==Some(f.id))).collect();
                                let bytes=files.iter().map(|f|f.size()).sum::<f64>()+pending().iter().map(|f|f.bytes.len() as f64).sum::<f64>()+remote.iter().map(|f|f.byte_size as f64).sum::<f64>();
                                if files.len()+pending().len()+remote.len()>MAX_SUBMISSION_FILES || bytes>MAX_SUBMISSION_FILE_BYTES as f64 || files.iter().any(|f|f.size()<=0.0 || f.size()>MAX_ATTACHMENT_BYTES as f64 || !matches!(f.type_().as_str(), "application/pdf" | "image/jpeg" | "image/png")) {error.set(true);input.set_value("");return;}
                                busy.set(true);error.set(false);
                                spawn(async move{
                                    for file in files {
                                        match wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
                                            Ok(buffer)=>pending.with_mut(|files|files.push(LocalFile{request_id:Uuid::new_v4(),filename:file.name(),media_type:file.type_(),bytes:js_sys::Uint8Array::new(&buffer).to_vec(),reserved_id:None,reservation_uncertain:false})),
                                            Err(_)=>{error.set(true);break;},
                                        }
                                    }
                                    input.set_value("");busy.set(false);
                                });
                            }
                        }
                    }
                }
                label { r#for:"submission-files-picker",class:"et-ui-button et-ui-button--lg et-ui-button--secondary min-h-[44px] cursor-pointer peer-focus-visible:outline peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-disabled:cursor-not-allowed peer-disabled:opacity-50", "{locale.t(\"submission.files.choose\")}" }
                }
                if loaded() {
                    p {role:"status",class:"text-sm","data-testid":"submission-files-count",
                        "{locale.t(\"submission.files.verified_count\")}: {attachments().iter().filter(|file| file.status != AttachmentStatus::Pending).count()}"
                    }
                }
                if pending().iter().any(|file| !failed_uploads().contains(&file.request_id)) {
                    button {class:"et-ui-button et-ui-button--lg et-ui-button--secondary",disabled:busy() || !loaded(),onclick:move |_| upload.call(None),
                        "{locale.t(\"submission.files.upload_selected\")} ({pending().iter().filter(|file| !failed_uploads().contains(&file.request_id)).count()})"
                    }
                }
                if !pending().is_empty() {
                    p {role:"status", "{locale.t(\"submission.files.upload_before_submit\")}"}
                }
            }
            if busy() {
                p {role:"status","aria-live":"polite","data-testid":"submission-upload-progress",
                    if let Some((position, total)) = batch_position() {
                        "{locale.t(\"submission.files.processing_file\")}: {position} / {total}"
                    } else {
                        "{locale.t(\"submission.files.working\")}"
                    }
                }
            }
        }
    }
}

#[component]
pub fn SubmittedOriginals(assignment_id: Uuid) -> Element {
    let files = use_signal(Vec::new);
    let busy = use_signal(|| false);
    let loaded = use_signal(|| false);
    let unuploaded = use_signal(|| false);
    rsx! { SubmissionFiles { assignment_id, attachments:files,busy,loaded,unuploaded } }
}

#[component]
fn DownloadOriginal(file: SubmissionAttachment) -> Element {
    let locale = use_locale();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| false);
    rsx! {
        button {class:"et-ui-button et-ui-button--md et-ui-button--secondary",disabled:busy(),
            onclick:move |_|{
                let file=file.clone();busy.set(true);error.set(false);
                spawn(async move{
                    #[cfg(target_arch="wasm32")]
                    if download(&file).await.is_err(){error.set(true);}
                    busy.set(false);
                });
            },
            "{locale.t(\"submission.files.download\")}"
        }
        if error(){span{role:"alert",class:"text-sm text-red-800 dark:text-red-200","{locale.t(\"submission.files.download_error\")}"}}
    }
}

#[cfg(target_arch = "wasm32")]
async fn download(file: &SubmissionAttachment) -> Result<(), ()> {
    use wasm_bindgen::JsCast;
    let response = gloo_net::http::Request::get(&format!(
        "/api/submissions/attachments/download?id={}",
        file.id
    ))
    .send()
    .await
    .map_err(|_| ())?;
    if !response.ok() {
        return Err(());
    }
    let data = response.binary().await.map_err(|_| ())?;
    let array = js_sys::Uint8Array::from(data.as_slice());
    let sequence = js_sys::Array::new();
    sequence.push(&array);
    let blob = web_sys::Blob::new_with_u8_array_sequence(&sequence).map_err(|_| ())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| ())?;
    let result = (|| {
        let document = web_sys::window().and_then(|w| w.document()).ok_or(())?;
        let link = document.create_element("a").map_err(|_| ())?;
        link.set_attribute("href", &url).map_err(|_| ())?;
        link.set_attribute("download", &file.filename)
            .map_err(|_| ())?;
        link.dyn_into::<web_sys::HtmlElement>()
            .map_err(|_| ())?
            .click();
        Ok(())
    })();
    gloo_timers::future::TimeoutFuture::new(1000).await;
    web_sys::Url::revoke_object_url(&url).map_err(|_| ())?;
    result
}
