//! Поля запросов, которые помогают агенту не ошибиться.

mod common;

use common::Kit;
use ro_commands::ErrorCode;
use ro_i18n::{Language, Localize};
use serde_json::{Value, json};

/// Исходник комплекта с этим расширением.
fn source(kit: &Kit, extension: &str) -> String {
    let files = std::fs::read_dir(kit.folder.join("in")).unwrap().flatten();
    let mut paths = files.map(|file| file.path());
    let path = paths.find(|path| path.extension().is_some_and(|own| own == extension));
    path.unwrap().to_string_lossy().into_owned()
}

fn change(kit: &Kit, extension: &str, output: &str, edits: Value) -> Value {
    let path = source(kit, extension);
    let known = kit.run("inspect", json!({"path": path})).unwrap();
    json!({"path": path, "revision": known["revision"], "edits": edits,
        "output": kit.path(output), "key": output})
}

#[test]
fn control_characters_are_refused_instead_of_lost() {
    let kit = Kit::new("symbols");
    let cases = [
        (
            "docx",
            json!({"op": "set_text", "at": "p1", "text": "a\u{7}b"}),
        ),
        (
            "md",
            json!({"op": "set_text", "at": "1", "text": "a\u{7}b"}),
        ),
        (
            "pptx",
            json!({"op": "set_text", "at": "#1/title", "text": "a\u{7}b"}),
        ),
        (
            "xlsx",
            json!({"op": "set_cells", "at": "A1", "values": [["a\u{7}b"]]}),
        ),
    ];
    for (index, (file, edit)) in cases.into_iter().enumerate() {
        let output = format!("out/{index}");
        for tool in ["preview", "apply"] {
            let request = change(&kit, file, &output, json!([edit]));
            let failure = kit.run(tool, request).unwrap_err();
            assert_eq!(failure.code, ErrorCode::InvalidRequest, "{file}");
            assert_eq!(failure.edit, Some(0));
            assert!(failure.localize(Language::Russian).contains("U+0007"));
        }
        assert!(!kit.folder.join(&output).exists());
    }
    let edits = json!([{"op": "set_text", "at": "p1", "text": "слева\tсправа"}]);
    let request = change(&kit, "docx", "out/tab.docx", edits);
    let done = kit.run("apply", request).unwrap();
    assert_eq!(done["changes"][0]["after"], "слева\tсправа");
}
