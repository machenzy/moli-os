//! A person adds one of the house's own cards to the Accueil, or removes a
//! card from it (#343): `home.json` › `home`, the Accueil's list, rewritten
//! in place. Only that list changes: the rest of the file, written by hand,
//! keeps its order, its spacing and its words. A person only, journaled.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use moli_core::{Origin, Value};
use moli_runtime::Hub;
use serde_json::{Value as Json_, json};

use crate::caller::Caller;
use crate::home_layout::HOME_CARDS;
use crate::rest::HomeFile;

/// One change of `home.json` at a time.
static WRITING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// `POST /api/home/cards/{name}`: the card goes on the Accueil (at the end
/// of the list). Without a list, the house's own cards are already there.
pub(crate) async fn add(
    State(hub): State<Hub>,
    caller: Caller,
    Extension(HomeFile(path)): Extension<HomeFile>,
    Path(name): Path<String>,
) -> Response {
    change(&hub, &caller, path.as_deref(), Edit::Add(&name)).await
}

/// `DELETE /api/home/cards/{name}`: the card leaves the Accueil (it stays
/// in `cards`). Without a list yet, one is written: the Accueil as it was,
/// without this card.
pub(crate) async fn remove(
    State(hub): State<Hub>,
    caller: Caller,
    Extension(HomeFile(path)): Extension<HomeFile>,
    Path(name): Path<String>,
) -> Response {
    change(&hub, &caller, path.as_deref(), Edit::Remove(&name)).await
}

/// The body of `PUT /api/home/cards`.
#[derive(serde::Deserialize)]
pub(crate) struct Order {
    home: Vec<String>,
}

/// `PUT /api/home/cards`: the Accueil's whole list, in its order (the
/// editor of the Accueil: a card moved, hidden or shown again, for every
/// screen of the house). Unknown names refuse the whole list.
pub(crate) async fn put(
    State(hub): State<Hub>,
    caller: Caller,
    Extension(HomeFile(path)): Extension<HomeFile>,
    axum::Json(body): axum::Json<Order>,
) -> Response {
    change(&hub, &caller, path.as_deref(), Edit::All(&body.home)).await
}

/// What a person changes in the list.
enum Edit<'a> {
    Add(&'a str),
    Remove(&'a str),
    All(&'a [String]),
}

async fn change(
    hub: &Hub,
    caller: &Caller,
    path: Option<&std::path::Path>,
    edit: Edit<'_>,
) -> Response {
    let Some(path) = path else {
        return refused(StatusCode::CONFLICT, "serveur.accueil.sans_fichier");
    };
    let _writing = WRITING.lock().await;
    let text = match tokio::fs::read_to_string(path).await {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "{}\n".to_owned(),
        Err(_) => {
            return refused(
                StatusCode::INTERNAL_SERVER_ERROR,
                "serveur.accueil.illisible",
            );
        }
    };
    let Ok(Json_::Object(layout)) = serde_json::from_str::<Json_>(&text) else {
        return refused(StatusCode::CONFLICT, "serveur.accueil.illisible");
    };
    let ids: Vec<&str> = layout
        .get("cards")
        .and_then(Json_::as_array)
        .map(|cards| cards.iter().filter_map(|c| c.get("id")?.as_str()).collect())
        .unwrap_or_default();
    let known = |n: &str| {
        HOME_CARDS.contains(&n)
            || n.strip_prefix("custom:")
                .is_some_and(|id| ids.contains(&id))
    };
    let names: Vec<&str> = match &edit {
        Edit::Add(n) | Edit::Remove(n) => vec![*n],
        Edit::All(list) => list.iter().map(String::as_str).collect(),
    };
    if !names.iter().all(|n| known(n)) {
        return refused(
            StatusCode::UNPROCESSABLE_ENTITY,
            "serveur.accueil.carte_inconnue",
        );
    }
    let listed: Option<Vec<String>> = layout.get("home").and_then(Json_::as_array).map(|list| {
        let mut seen = Vec::new();
        for n in list.iter().filter_map(Json_::as_str) {
            if known(n) && !seen.iter().any(|s: &String| s == n) {
                seen.push(n.to_owned());
            }
        }
        seen
    });
    let before = listed.clone();
    let after = edited(listed, edit, &ids);
    if after == before {
        return Json(json!({ "home": after })).into_response();
    }
    let Some(list) = &after else {
        return Json(json!({ "home": after })).into_response();
    };
    let Some(written) = with_home(&text, list) else {
        return refused(StatusCode::CONFLICT, "serveur.accueil.illisible");
    };
    if write(path, &written).await.is_err() {
        return refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            "serveur.accueil.non_ecrit",
        );
    }
    let words = |list: &Option<Vec<String>>| {
        list.as_ref()
            .map_or_else(|| "—".to_owned(), |l| l.join(", "))
    };
    hub.record_setting(
        Origin::Ui,
        Some(caller.describe()),
        "home.home",
        Some(Value::Text(words(&before).into())),
        Value::Text(words(&after).into()),
    );
    Json(json!({ "home": after })).into_response()
}

/// The Accueil's list after a person's change (`None`: still no list).
fn edited(listed: Option<Vec<String>>, edit: Edit<'_>, ids: &[&str]) -> Option<Vec<String>> {
    match (listed, edit) {
        (_, Edit::All(list)) => {
            let mut seen: Vec<String> = Vec::new();
            for n in list {
                if !seen.contains(n) {
                    seen.push(n.clone());
                }
            }
            Some(seen)
        }
        // No list: the house's own cards are on the Accueil already, and so
        // is every other card that has something to show.
        (None, Edit::Add(_)) => None,
        (None, Edit::Remove(name)) => Some(
            ids.iter()
                .map(|id| format!("custom:{id}"))
                .chain(HOME_CARDS.iter().map(|n| (*n).to_owned()))
                .filter(|n| n != name)
                .collect(),
        ),
        (Some(mut list), Edit::Add(name)) => {
            if !list.iter().any(|n| n == name) {
                list.push(name.to_owned());
            }
            Some(list)
        }
        (Some(list), Edit::Remove(name)) => Some(list.into_iter().filter(|n| n != name).collect()),
    }
}

fn refused(status: StatusCode, key: &str) -> Response {
    (status, Json(json!({ "error": moli_i18n::tr(key) }))).into_response()
}

/// A temporary file next to `home.json`, then renamed.
async fn write(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    tokio::fs::write(&tmp, text).await?;
    tokio::fs::rename(&tmp, path).await
}

/// `text` (a JSON object) with its top-level `home` set to `list`: the value
/// replaced where it stands, or the key added after the last member.
/// Everything else is left as it was written. `None` if `text` is not a
/// JSON object.
fn with_home(text: &str, list: &[String]) -> Option<String> {
    let value = serde_json::to_string(list).ok()?;
    let b = text.as_bytes();
    let mut i = skip_ws(b, 0);
    if b.get(i) != Some(&b'{') {
        return None;
    }
    i += 1;
    let mut last_end = None;
    let close = loop {
        i = skip_ws(b, i);
        match b.get(i)? {
            b'}' => break i,
            b',' => {
                i += 1;
                continue;
            }
            b'"' => {}
            _ => return None,
        }
        let key_end = string_end(b, i)?;
        let key = &text[i + 1..key_end];
        i = skip_ws(b, key_end + 1);
        if b.get(i) != Some(&b':') {
            return None;
        }
        let start = skip_ws(b, i + 1);
        let end = value_end(b, start)?;
        if key == "home" {
            return Some(format!("{}{value}{}", &text[..start], &text[end..]));
        }
        last_end = Some(end);
        i = end;
    };
    Some(match last_end {
        Some(end) => format!("{},\n  \"home\": {value}{}", &text[..end], &text[end..]),
        None => format!("{{\n  \"home\": {value}\n{}", &text[close..]),
    })
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while b.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1;
    }
    i
}

/// The index of the closing quote of the string opening at `start`.
fn string_end(b: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    loop {
        match b.get(i)? {
            b'\\' => i += 2,
            b'"' => return Some(i),
            _ => i += 1,
        }
    }
}

/// Where the JSON value starting at `start` ends (exclusive).
fn value_end(b: &[u8], start: usize) -> Option<usize> {
    match b.get(start)? {
        b'"' => Some(string_end(b, start)? + 1),
        b'{' | b'[' => {
            let mut depth = 0usize;
            let mut i = start;
            loop {
                match b.get(i)? {
                    b'"' => i = string_end(b, i)?,
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i + 1);
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
        }
        _ => {
            let mut i = start;
            while b
                .get(i)
                .is_some_and(|c| !matches!(c, b',' | b'}' | b']') && !c.is_ascii_whitespace())
            {
                i += 1;
            }
            Some(i)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::with_home;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    fn home_of(text: &str) -> serde_json::Value {
        serde_json::from_str::<serde_json::Value>(text).unwrap()["home"].clone()
    }

    #[test]
    fn only_the_list_changes_in_the_file() {
        let text = "{\n  \"favorites\": { \"switches\": [\"a\", \"b\"] },\n  \"home\": [\"energy\",\n     \"lights\"],\n  \"cards\": [{ \"id\": \"x\", \"title\": \"\\\"home\\\": []\" }]\n}\n";
        let out = with_home(text, &list(&["energy", "custom:x"])).unwrap();
        assert_eq!(
            out,
            "{\n  \"favorites\": { \"switches\": [\"a\", \"b\"] },\n  \"home\": [\"energy\",\"custom:x\"],\n  \"cards\": [{ \"id\": \"x\", \"title\": \"\\\"home\\\": []\" }]\n}\n"
        );
    }

    #[test]
    fn a_list_is_added_at_the_end_when_there_is_none() {
        let text = "{\n  \"rooms\": [{ \"name\": \"Salon\" }],\n  \"outdoor\": \"z2m:x\"\n}\n";
        let out = with_home(text, &list(&["climate"])).unwrap();
        assert_eq!(
            out,
            "{\n  \"rooms\": [{ \"name\": \"Salon\" }],\n  \"outdoor\": \"z2m:x\",\n  \"home\": [\"climate\"]\n}\n"
        );
        let nested = "{ \"a\": { \"home\": [\"x\"] }, \"b\": 1 }";
        assert_eq!(
            home_of(&with_home(nested, &list(&["y"])).unwrap()),
            serde_json::json!(["y"])
        );
        assert_eq!(
            home_of(&with_home("{}", &list(&["energy"])).unwrap()),
            serde_json::json!(["energy"])
        );
        assert!(with_home("[1, 2]", &list(&["energy"])).is_none());
    }
}
