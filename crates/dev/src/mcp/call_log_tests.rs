use std::path::Path;

use super::*;
use crate::frame_log::segments::numbered_as;
use crate::mcp::{progress::Captured, serve};
use crate::session::Session;

fn lines(dir: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    for (_, path) in numbered_as(dir, "mcp") {
        let text = std::fs::read_to_string(path).unwrap();
        out.extend(
            text.lines()
                .map(|l| serde_json::from_str(l).expect("a whole line")),
        );
    }
    out
}

fn call(id: u32, name: &str, arguments: Value) -> String {
    let params = json!({ "name": name, "arguments": arguments });
    format!(
        "{}\n",
        json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params })
    )
}

#[test]
fn three_calls_leave_three_records() {
    let dir = rusty_test_support::temp::dir();
    let session = Session::new("").expect("session boots in edit mode");
    let input = call(1, "eval", json!({ "line": "1 + 1" }))
        + &call(2, "eval", json!({ "line": "nope %%%" }))
        + &call(3, "eval", json!({}))
        + "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"ping\"}\n";
    let calls = CallLog::with(SPEC, "headless", Some(dir.clone()));
    serve(&session, input.as_bytes(), Captured::default(), &calls).unwrap();

    let found = lines(&dir);
    assert_eq!(found.len(), 3, "a ping is not a tool call: {found:?}");
    let [ok, engine, protocol] = &found[..] else {
        unreachable!()
    };
    assert_eq!(
        (ok["ok"].clone(), ok["tool"].clone()),
        (json!(true), json!("eval"))
    );
    assert_eq!(ok["params"], json!({ "line": "1 + 1" }));
    assert_eq!(
        (ok["result"].clone(), ok["result_bytes"].clone()),
        (json!("2"), json!(1))
    );
    assert_eq!(engine["ok"], json!(false));
    assert!(!engine["error"].as_str().unwrap().is_empty());
    assert_eq!(protocol["ok"], json!(false));
    assert!(protocol["error"].as_str().unwrap().contains("`line`"));
    assert!(protocol.get("result").is_none());
    for record in &found {
        assert!(record["t"].as_u64().unwrap() > 0);
        assert!(record["ms"].as_f64().unwrap() >= 0.0);
        assert_eq!(record["mode"], "headless");
        assert_eq!(record["session"], found[0]["session"]);
    }
}

#[test]
fn a_long_result_keeps_its_first_4_kib_and_its_size() {
    let long = "é".repeat(3000);
    let result = json!({ "content": [{ "type": "text", "text": long }], "isError": false });
    let record = record("headless", 1, 0.5, &json!({ "name": "eval" }), &Ok(result));
    let kept = record["result"].as_str().unwrap();
    assert!(kept.len() <= 4096 && kept.chars().all(|c| c == 'é'));
    assert!(kept.len() >= 4094);
    assert_eq!(record["result_bytes"], json!(6000));
}

#[test]
fn an_image_is_named_never_inlined() {
    let data = "A".repeat(10_000);
    let result = json!({ "content": [{ "type": "image", "data": data, "mimeType": "image/png" }] });
    let record = record("attach", 1, 0.0, &json!({ "name": "shot" }), &Ok(result));
    assert_eq!(record["result"], "[image, 10000 bytes]");
}

#[test]
fn the_files_rotate_at_the_cap_and_keep_three() {
    let dir = rusty_test_support::temp::dir();
    let spec = Spec {
        per_file: 600,
        ..SPEC
    };
    let calls = CallLog::with(spec, "headless", Some(dir.clone()));
    let session = Session::new("").expect("session boots in edit mode");
    let input: String = (0..30)
        .map(|i| call(i, "eval", json!({ "line": format!("{i}") })))
        .collect();
    serve(&session, input.as_bytes(), Captured::default(), &calls).unwrap();
    assert_eq!(numbered_as(&dir, "mcp").len(), 3);
    let found = lines(&dir);
    assert_eq!(found.last().unwrap()["params"]["line"], "29");
    assert!(found.len() < 30, "the oldest records went with their files");
}
