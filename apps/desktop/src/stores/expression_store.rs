use gpui::App;
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_protocol::Expression;

use crate::stores::query_client;

pub enum ExpressionLookup {
    Found(Expression),
    Pending,
    Missing,
}

fn expression_key(expression_id: &str) -> QueryKey {
    QueryKey::new(["expression", expression_id])
}

pub fn peek(expression_id: &str, cx: &App) -> Option<Expression> {
    query_client::data::<Expression>(&expression_key(expression_id), cx).cloned()
}

pub fn lookup(expression_id: &str, rest: &RestClient, cx: &mut App) -> ExpressionLookup {
    let key = expression_key(expression_id);
    let rest = rest.clone();
    let request_id = expression_id.to_owned();
    query_client::ensure(
        &key,
        QueryOptions::once(),
        move || {
            let rest = rest.clone();
            let request_id = request_id.clone();
            async move { rest.expression(&request_id).await }
        },
        cx,
    );
    if let Some(expression) = query_client::data::<Expression>(&key, cx) {
        return ExpressionLookup::Found(expression.clone());
    }
    if query_client::state(&key, cx).is_error() {
        ExpressionLookup::Missing
    } else {
        ExpressionLookup::Pending
    }
}
