//! Книги, в которых сохраненным значениям нельзя верить.

mod common;

use std::fs;

use common::Kit;
use serde_json::{Value, json};

/// Так формулы пишет openpyxl: результата в ячейке нет.
const UNCOUNTED: &str = "<row r=\"1\"><c r=\"A1\"><v>2</v></c><c r=\"B1\"><v>3</v></c>\
    <c r=\"C1\"><f>A1*B1</f></c></row>";

fn book(kit: &Kit, name: &str, rows: &str, tail: &str) -> String {
    let path = kit.path(&format!("in/{name}"));
    fs::write(&path, ro_fixtures::raw_workbook(rows, tail)).unwrap();
    path
}

fn cell(kit: &Kit, path: &str, at: &str) -> (Value, Vec<String>) {
    let answer = kit.run("read", json!({"path": path, "at": at})).unwrap();
    (answer["items"][0].clone(), warnings(&answer))
}

fn warnings(answer: &Value) -> Vec<String> {
    let list = answer["warnings"].as_array().into_iter().flatten();
    list.map(|own| own.as_str().unwrap().to_owned()).collect()
}

#[test]
fn formulas_without_saved_values_reach_every_answer() {
    let kit = Kit::new("uncounted");
    let path = book(&kit, "no-cache.xlsx", UNCOUNTED, "");
    let before = fs::read(&path).unwrap();
    let (item, doubts) = cell(&kit, &path, "Data!C1");
    assert_eq!(item["value"], json!(6.0));
    assert_eq!(item["calculation_state"], "current");
    assert_eq!(item["value_source"], "computed");
    assert!(doubts.is_empty(), "{doubts:?}");
    let output = kit.path("out/table.csv");
    let done = kit.run("export", json!({"path": path, "output": output}));
    done.unwrap();
    let text = fs::read_to_string(&output).unwrap();
    assert!(text.contains("2;3;6"), "{text}");
    let output = kit.path("out/table.pdf");
    kit.run("export", json!({"path": path, "output": output}))
        .unwrap();
    let page = kit.run("read", json!({"path": output})).unwrap();
    let items = page["items"].as_array().unwrap();
    assert!(items.iter().any(|item| item["text"] == "6"), "{page}");
    let picture = kit.run("snapshot", json!({"path": path})).unwrap();
    assert!(picture.get("warnings").is_none());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn manual_books_say_that_values_are_missing() {
    let kit = Kit::new("manual");
    let path = book(
        &kit,
        "manual.xlsx",
        UNCOUNTED,
        "<calcPr calcMode=\"manual\"/>",
    );
    let (item, doubts) = cell(&kit, &path, "Data!C1");
    assert_eq!(item["value"], Value::Null);
    assert_eq!(item["calculation_state"], "stale");
    assert_eq!(doubts.len(), 1);
    assert!(doubts[0].contains("Data!C1"), "{doubts:?}");
    for (tool, file) in [("export", "a.csv"), ("export", "a.pdf"), ("snapshot", "")] {
        let mut request = json!({"path": path});
        if tool == "export" {
            request["output"] = json!(kit.path(&format!("out/{file}")));
        }
        let doubts = warnings(&kit.run(tool, request).unwrap());
        let is_named = doubts.iter().any(|own| own.contains("Data!C1"));
        assert!(is_named, "{tool} {file}: {doubts:?}");
    }
}

#[test]
fn unknown_functions_are_named_when_there_is_no_saved_value() {
    let kit = Kit::new("unknown");
    let rows = "<row r=\"1\"><c r=\"A1\"><f>MYBANK.RATE(1)</f></c></row>";
    let path = book(&kit, "unknown.xlsx", rows, "");
    let (item, doubts) = cell(&kit, &path, "Data!A1");
    assert_eq!(item["calculation_state"], "unsupported");
    assert!(
        doubts[0].contains("сохраненного значения в файле нет"),
        "{doubts:?}"
    );
}

#[test]
fn cycles_are_warned_about_and_survive_reopening() {
    let kit = Kit::new("cycles");
    let path = book(&kit, "plain.xlsx", UNCOUNTED, "");
    let known = kit.run("inspect", json!({"path": path})).unwrap();
    let output = kit.path("out/cycle.xlsx");
    let edits = json!([{"op": "set_cells", "at": "Data!A1", "values": [["=B1+1", "=A1+1"]]}]);
    let request = json!({"path": path, "revision": known["revision"], "edits": edits,
        "output": output, "key": "cycle"});
    let named = |answer: &Value| {
        let list = warnings(answer);
        let found = list.iter().find(|own| own.contains("циклические ссылки"));
        let found = found.unwrap_or_else(|| panic!("{list:?}"));
        assert!(
            found.contains("Data!A1") && found.contains("Data!B1"),
            "{found}"
        );
    };
    named(&kit.run("preview", request.clone()).unwrap());
    named(&kit.run("apply", request.clone()).unwrap());
    // Повтор с тем же ключом тоже предупреждает.
    named(&kit.run("apply", request).unwrap());
    let (item, doubts) = cell(&kit, &output, "Data!A1");
    assert_eq!(item["calculation_state"], "circular");
    assert_eq!(doubts.len(), 1);
    named(&kit.run("verify", json!({"path": output})).unwrap());
}

#[test]
fn allowed_iterations_are_not_an_error() {
    let kit = Kit::new("iterations");
    let rows = "<row r=\"1\"><c r=\"A1\"><f>A1/2+1</f><v>2</v></c></row>";
    let path = book(&kit, "iterate.xlsx", rows, "<calcPr iterate=\"1\"/>");
    let (item, doubts) = cell(&kit, &path, "Data!A1");
    assert_eq!(item["calculation_state"], "current");
    assert!(doubts.is_empty(), "{doubts:?}");
    let path = book(&kit, "strict.xlsx", rows, "");
    let (item, _) = cell(&kit, &path, "Data!A1");
    assert_eq!(item["calculation_state"], "circular");
    assert_eq!(item["value"], json!(2.0));
}
