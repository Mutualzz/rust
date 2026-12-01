use gpui::{App, Context, Task};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_i18n::t;
use mutualzz_protocol::Opcode;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::components::toast;
use crate::stores::{gateway_requests, query_client};

const QUEUE_COUNTS_KEY: &str = "staff-queue-counts";

pub fn request_staff<Response: DeserializeOwned + 'static>(
    opcode: Opcode,
    fields: Value,
    error_key: &'static str,
    cx: &mut App,
) -> Task<Result<Response, String>> {
    let request = gateway_requests::request(opcode, fields, cx);
    cx.spawn(async move |_cx| {
        let ack = request.await.map_err(|message| {
            if message.is_empty() {
                t(error_key)
            } else {
                message
            }
        })?;
        serde_json::from_value(ack).map_err(|_error| t(error_key))
    })
}

pub fn spawn_staff_gateway<Owner, Response, Finish>(
    opcode: Opcode,
    fields: Value,
    error_key: &'static str,
    finish: Finish,
    cx: &mut Context<Owner>,
) where
    Owner: 'static,
    Response: DeserializeOwned + 'static,
    Finish: FnOnce(&mut Owner, Result<Response, String>, &mut Context<Owner>) + 'static,
{
    let request = request_staff::<Response>(opcode, fields, error_key, cx);
    cx.spawn(async move |owner, cx| {
        let result = request.await;
        let _ = owner.update(cx, |owner, cx| {
            finish(owner, result, cx);
            cx.notify();
        });
    })
    .detach();
}

pub fn ensure_staff_query<Response, Data>(
    key: &QueryKey,
    opcode: Opcode,
    fields: Value,
    error_key: &'static str,
    complete: fn(Response) -> Data,
    cx: &mut App,
) where
    Response: DeserializeOwned + 'static,
    Data: Send + Sync + 'static,
{
    query_client::ensure_task(
        key,
        QueryOptions::default(),
        move |cx| {
            let request = request_staff::<Response>(opcode, fields.clone(), error_key, cx);
            cx.spawn(async move |_cx| request.await.map(complete).map_err(anyhow::Error::msg))
        },
        cx,
    );
}

pub fn load_staff_page<Owner, Page>(
    key: QueryKey,
    opcode: Opcode,
    fields: Value,
    error_key: &'static str,
    finish: fn(&mut Owner),
    cx: &mut Context<Owner>,
) where
    Owner: 'static,
    Page: Clone + DeserializeOwned + Send + Sync + 'static,
{
    spawn_staff_gateway::<Owner, Page, _>(
        opcode,
        fields,
        error_key,
        move |owner, result, cx| {
            finish(owner);
            match result {
                Ok(page) => {
                    query_client::update_data::<Vec<Page>>(&key, |pages| pages.push(page), cx)
                }
                Err(message) => toast::show_error(message, cx),
            }
        },
        cx,
    );
}

pub fn staff_before_fields(mut fields: Value, before: Option<&str>) -> Value {
    if let (Some(before), Some(object)) = (before, fields.as_object_mut()) {
        object.insert("before".to_owned(), before.into());
    }
    fields
}

pub fn queue_counts_key() -> QueryKey {
    QueryKey::new([QUEUE_COUNTS_KEY.to_owned()])
}

pub fn invalidate_queue_counts(cx: &mut App) {
    query_client::invalidate(&[QUEUE_COUNTS_KEY], cx);
}
