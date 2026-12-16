use gpui::App;
use mutualzz_client::RestClient;
use mutualzz_client::expressions::TopExpressions;
use mutualzz_client::query::{QueryKey, QueryOptions};

use crate::stores::query_client;

fn top_expressions_key(space_id: &str) -> QueryKey {
    QueryKey::new(["top-expressions", space_id])
}

pub fn ensure_top_expressions(rest: &RestClient, space_id: &str, cx: &mut App) {
    let rest = rest.clone();
    let space_id = space_id.to_owned();
    query_client::ensure(
        &top_expressions_key(&space_id),
        QueryOptions::default(),
        move || {
            let rest = rest.clone();
            let space_id = space_id.clone();
            async move { rest.top_expressions(&space_id).await }
        },
        cx,
    );
}

pub fn top_expressions<'app>(space_id: &str, cx: &'app App) -> Option<&'app TopExpressions> {
    query_client::data::<TopExpressions>(&top_expressions_key(space_id), cx)
}
