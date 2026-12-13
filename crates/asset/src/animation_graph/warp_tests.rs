use super::AnimationGraph;

fn problems(json: serde_json::Value) -> Vec<String> {
    let g: AnimationGraph = serde_json::from_value(json).unwrap();
    match g.validate() {
        Ok(()) => Vec::new(),
        Err(super::GraphError::Invalid(p)) => p,
        Err(e) => panic!("{e}"),
    }
}

fn graph(node_warps: serde_json::Value, montage_warps: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "nodes": [{ "name": "Lunge", "clip": "Lunge", "warps": node_warps }],
        "entry": "Lunge",
        "montages": [{ "name": "Jab", "clip": "JabRight", "warps": montage_warps }]
    })
}

#[test]
fn windows_on_a_montage_and_a_clip_node_parse_and_save() {
    let w = serde_json::json!([{ "name": "Strike", "start": 0.1, "end": 0.32 }]);
    let json = graph(w.clone(), w);
    assert_eq!(problems(json.clone()), Vec::<String>::new());
    let g: AnimationGraph = serde_json::from_value(json).unwrap();
    assert_eq!(g.montage("Jab").unwrap().warps[0].end, 0.32);
    assert_eq!(g.base.node("Lunge").unwrap().warps[0].name, "Strike");
    let saved = serde_json::to_string(&g).unwrap();
    assert_eq!(saved.matches("\"warps\"").count(), 2, "{saved}");
}

#[test]
fn a_graph_without_windows_saves_without_the_field() {
    let g: AnimationGraph =
        serde_json::from_value(graph(serde_json::json!([]), serde_json::json!([]))).unwrap();
    assert!(!serde_json::to_string(&g).unwrap().contains("warps"));
}

#[test]
fn a_bad_window_is_named_by_its_path() {
    let bad = serde_json::json!([
        { "name": "Strike", "start": 0.3, "end": 0.1 },
        { "name": "Strike", "start": 0.1, "end": 0.1 },
        { "name": "", "start": -1.0, "end": 0.2 }
    ]);
    let found = problems(graph(serde_json::json!([]), bad.clone()));
    assert_eq!(
        found,
        [
            "montages[0].warps[0]: end before start",
            "montages[0].warps[1].name: duplicate window 'Strike'; a clip warps to one target once",
            "montages[0].warps[1]: end equals start, an empty window",
            "montages[0].warps[2].name: empty",
            "montages[0].warps[2]: a negative or non-finite start or end",
        ]
    );
    let on_node = problems(graph(bad, serde_json::json!([])));
    assert!(
        on_node.contains(&"node 'Lunge'.warps[0]: end before start".to_string()),
        "{on_node:?}"
    );
}

#[test]
fn a_blend_tree_node_takes_no_windows() {
    let json = serde_json::json!({
        "parameters": { "speed": { "Float": 0.0 } },
        "nodes": [{ "name": "Move", "blend_tree": { "Simple1D": { "parameter": "speed",
            "children": [{ "clip": "Walk", "threshold": 0.0 }] } },
            "warps": [{ "name": "Strike", "start": 0.1, "end": 0.3 }] }],
        "entry": "Move"
    });
    let found = problems(json);
    assert!(
        found
            .iter()
            .any(|p| p.contains("blend tree with warp windows")),
        "{found:?}"
    );
}
