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

#[test]
fn capabilities_describe_only_the_wanted_operations() {
    let kit = Kit::new("ops");
    let ask = |request: Value| kit.run("capabilities", request);
    let short = ask(json!({"kind": "sheets", "ops": ["set_cells", "sort"]})).unwrap();
    let whole = ask(json!({"kind": "sheets"})).unwrap();
    let found = short["formats"][0]["operations"].as_array().unwrap();
    let known = whole["formats"][0]["operations"].as_array().unwrap();
    assert_eq!(found.len(), 2);
    assert!(known.len() > 50);
    for own in found {
        assert!(own["schema"].is_object() && own["example"].is_object());
        assert!(known.contains(own));
    }
    let length = short.to_string().chars().count();
    assert!(length < 10_000, "{length}");
    let fails = [
        (json!({"kind": "sheets", "ops": ["set_cell"]}), "set_cell"),
        (json!({"kind": "writer", "ops": ["set_cells"]}), "set_cells"),
        (json!({"ops": ["set_cells"]}), "kind"),
        (json!({"kind": "sheets", "ops": []}), "ops"),
    ];
    for (request, part) in fails {
        let failure = ask(request).unwrap_err();
        assert_eq!(failure.code, ErrorCode::InvalidRequest);
        for language in Language::ALL {
            assert!(failure.localize(language).contains(part));
        }
    }
}

#[test]
fn every_occurrence_is_replaced_in_one_operation() {
    let kit = Kit::new("all");
    let make = |kind: &str, file: &str, edits: Value| {
        let output = kit.path(&format!("out/{file}"));
        let request = json!({"new": kind, "edits": edits, "output": output});
        kit.run("apply", request).unwrap();
        let known = kit.run("inspect", json!({"path": output})).unwrap();
        (output, known["revision"].clone())
    };
    let text = "aa b aa\nпусто\nb aa";
    let insert = |at: &str| json!([{"op": "insert_after", "at": at, "text": text}]);
    let files = [
        make("writer", "a.docx", insert("p1")),
        make("markdown", "a.md", insert("1")),
        make(
            "slides",
            "a.pptx",
            json!([{"op": "set_text", "at": "#1/title", "text": text}]),
        ),
    ];
    for (index, (path, revision)) in files.iter().enumerate() {
        let request = |edit: Value| json!({"path": path, "revision": revision, "edits": [edit]});
        // Новый текст содержит искомый: повторно он не просматривается.
        let edit = json!({"op": "replace_text", "find": "aa", "with": "aaa", "all": true});
        let mut wanted = request(edit);
        let extension = path.rsplit('.').next().unwrap();
        wanted["output"] = json!(kit.path(&format!("out/done.{extension}")));
        let done = kit.run("apply", wanted).unwrap();
        assert_eq!(done["replaced"], 3, "{done}");
        let changes = done["changes"].as_array().unwrap();
        let counts = changes
            .iter()
            .map(|change| change["count"].as_u64().unwrap());
        assert_eq!(counts.sum::<u64>(), 3);
        let after = kit.run("read", json!({"path": done["path"]})).unwrap();
        let items = after["items"].as_array().unwrap().iter();
        let texts: Vec<_> = items.filter_map(|item| item["text"].as_str()).collect();
        let whole = texts.join("\n");
        assert!(
            whole.contains("aaa b aaa\nпусто\nb aaa"),
            "{index}: {whole}"
        );
        let both = json!({"op": "replace_text", "find": "aa", "with": "c", "all": true,
            "occurrence": 1});
        let failure = kit.run("preview", request(both)).unwrap_err();
        assert_eq!(failure.code, ErrorCode::InvalidRequest);
        let absent = json!({"op": "replace_text", "find": "zz", "with": "c", "all": true});
        let failure = kit.run("preview", request(absent)).unwrap_err();
        assert_eq!(failure.code, ErrorCode::NotFound);
        let single = json!({"op": "replace_text", "find": "aa", "with": "c", "occurrence": 2});
        let done = kit.run("preview", request(single)).unwrap();
        assert!(done.get("replaced").is_none() && done["changes"][0].get("count").is_none());
    }
    // С адресом меняется только названная строка.
    let (path, revision) = &files[1];
    let read = kit.run("read", json!({"path": path})).unwrap();
    let items = read["items"].as_array().unwrap().iter();
    let mut lines = items.filter(|item| item["text"] == "aa b aa");
    let at = lines.next().unwrap()["at"].clone();
    let edit = json!({"op": "replace_text", "at": at, "find": "aa", "with": "c", "all": true});
    let request = json!({"path": path, "revision": revision, "edits": [edit]});
    let done = kit.run("preview", request).unwrap();
    assert_eq!(done["replaced"], 2);
    assert_eq!(done["changes"][0]["after"], "c b c");
}

#[test]
fn thousands_of_replacements_are_counted_and_fast() {
    let kit = Kit::new("many");
    let path = kit.path("in/many.md");
    std::fs::write(&path, "раз, раз\r\n".repeat(20_000)).unwrap();
    let known = kit.run("inspect", json!({"path": path})).unwrap();
    let edit = json!({"op": "replace_text", "find": "раз", "with": "два", "all": true});
    let output = kit.path("out/many.md");
    let start = std::time::Instant::now();
    let request = json!({"path": path, "revision": known["revision"], "edits": [edit],
        "output": output});
    let done = kit.run("apply", request).unwrap();
    assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
    assert_eq!(done["replaced"], 40_000);
    assert_eq!(done["changes_truncated"], true);
    let text = std::fs::read_to_string(&output).unwrap();
    assert_eq!(text, "два, два\r\n".repeat(20_000));
}

/// Адреса из описания: слова с цифрой вне пояснений в скобках.
fn examples(text: &str) -> Vec<String> {
    let (_, text) = text.split_once(": ").unwrap_or(("", text));
    let words = text.split([' ', ',', '(', ')']);
    let words = words.map(|word| word.trim_end_matches('.'));
    let is_example = |word: &&str| word.chars().any(|sign| sign.is_ascii_digit());
    words.filter(is_example).map(str::to_owned).collect()
}

/// По одному документу каждого вида, в котором есть все, что названо в примерах.
fn addressed(kit: &Kit) -> Vec<(&'static str, String)> {
    let make = |kind: &'static str, file: &str, edits: Value| {
        let output = kit.path(&format!("out/{file}"));
        let request = json!({"new": kind, "edits": edits, "output": output});
        kit.run("apply", request).unwrap();
        (kind, output)
    };
    let lines = |count: usize| vec!["текст"; count].join("\n");
    let sheets = Language::ALL.map(|language| {
        let name = language.pick("Лист", "Sheet");
        let edits = json!([
            {"op": "add_sheet", "name": name},
            {"op": "set_cells", "at": format!("{name}!A1"), "values": [[1, 2, 3]]},
        ]);
        make("sheets", &format!("{name}.xlsx"), edits)
    });
    let slide = json!({"op": "add_slide", "after": "#1", "title": "текст"});
    let figure = json!({"op": "add_shape", "at": "#1", "shape": "rect", "rect": [72, 400, 200, 60],
        "text": "текст"});
    let shape = json!({"op": "set_text", "at": "#1/title", "text": "текст"});
    let code = json!({"op": "set_macro", "module": "Module1", "code": "Sub Hello()\nEnd Sub"});
    let page = kit.path("out/pages.pdf");
    std::fs::write(&page, ro_fixtures::pdf_pages(3)).unwrap();
    let known = kit.run("inspect", json!({"path": page})).unwrap();
    let marked = kit.path("out/marked.pdf");
    let edits = json!([
        {"op": "add_text_layer", "page": 2, "rect": [10, 790, 100, 20],
            "words": [{"text": "слово", "rect": [12, 792, 40, 10], "confidence": 90, "line": 0}]},
        {"op": "annotate", "page": 1, "shape": "highlight", "rect": [72, 100, 200, 14], "text": "текст"},
    ]);
    let request = json!({"path": page, "revision": known["revision"], "edits": edits,
        "output": marked});
    kit.run("apply", request).unwrap();
    let text = format!("# раз\n\n## два\n\n- [ ] задача\n\n{}", lines(20));
    let latex = format!(
        "\\documentclass{{article}}\n\\begin{{document}}\n\\section{{a}}\n\\section{{b}}\n{}\n\\end{{document}}\n",
        lines(20)
    );
    std::fs::write(kit.folder.join("out/a.md"), text).unwrap();
    std::fs::write(kit.folder.join("out/a.tex"), latex).unwrap();
    let mut output = vec![
        make(
            "writer",
            "a.docx",
            json!([{"op": "insert_after", "at": "p1", "text": lines(12)}]),
        ),
        make("slides", "a.pptx", json!([slide, shape, figure])),
        make("sheets", "a.xlsm", json!([code])),
        ("markdown", kit.path("out/a.md")),
        ("latex", kit.path("out/a.tex")),
        ("pdf", marked),
    ];
    output.extend(sheets);
    output
}

#[test]
fn every_address_example_works() {
    let kit = Kit::new("examples");
    let files = addressed(&kit);
    let reads = |kind: Option<&str>, at: &str| {
        let files = files
            .iter()
            .filter(|(own, _)| kind.is_none_or(|kind| kind == *own));
        let mut results = files.map(|(_, path)| kit.run("read", json!({"path": path, "at": at})));
        results.any(|result| {
            result.is_ok_and(|answer| !answer["items"].as_array().unwrap().is_empty())
        })
    };
    for language in ["ru", "en"] {
        let request = json!({"schemas": ["read"], "language": language});
        let answer = kit.run("capabilities", request).unwrap();
        let about = &answer["schemas"]["read"]["request"]["properties"]["at"]["description"];
        let known = examples(about.as_str().unwrap());
        assert_eq!(known.len(), 7, "{known:?}");
        for at in known {
            assert!(reads(None, &at), "{language}: {at}");
        }
        for format in answer["formats"].as_array().unwrap() {
            let kind = format["kind"].as_str().unwrap();
            let known = examples(format["address"].as_str().unwrap());
            assert!(!known.is_empty(), "{kind}");
            for at in known {
                assert!(reads(Some(kind), &at), "{language} {kind}: {at}");
            }
        }
    }
}

#[test]
fn inherited_spacing_is_not_repeated_for_every_paragraph() {
    let kit = Kit::new("spacing");
    let path = source(&kit, "docx");
    let plain = kit.run("read", json!({"path": path})).unwrap();
    assert!(!plain.to_string().contains("_mode"), "{plain}");
    let edits = json!([
        {"op": "format", "at": "p1", "layout": "before", "layout_value": "auto"},
        {"op": "format", "at": "p1", "layout": "after", "layout_value": "6"},
    ]);
    let request = change(&kit, "docx", "out/spacing.docx", edits);
    let done = kit.run("apply", request).unwrap();
    let after = kit.run("read", json!({"path": done["path"]})).unwrap();
    let first = &after["items"][0];
    assert_eq!(first["before_mode"], "auto");
    assert_eq!(first["after"], json!(6.0));
    assert!(first.get("after_mode").is_none() && first.get("before").is_none());
}

#[test]
fn a_kind_can_be_named_by_its_extension() {
    let kit = Kit::new("kinds");
    let ask = |kind: &str| kit.run("capabilities", json!({"kind": kind}));
    for (name, kind) in [
        ("docx", "writer"),
        ("xlsx", "sheets"),
        ("pptx", "slides"),
        ("md", "markdown"),
        ("pdf", "pdf"),
    ] {
        assert_eq!(ask(name).unwrap(), ask(kind).unwrap(), "{name}");
    }
    let failure = ask("odt").unwrap_err();
    assert_eq!(failure.code, ErrorCode::InvalidRequest);
    assert!(
        failure
            .localize(Language::English)
            .contains("writer (docx)")
    );
}

#[test]
fn empty_office_files_are_unreadable_and_empty_text_is_not() {
    let kit = Kit::new("empty");
    let inspect = |name: &str| {
        let path = kit.path(&format!("in/{name}"));
        std::fs::write(&path, b"").unwrap();
        kit.run("inspect", json!({"path": path}))
    };
    for extension in [
        "docx", "DOCX", "docm", "xlsx", "xltx", "pptx", "ppsx", "pdf", "doc", "xls", "ppt", "odt",
        "ods", "odp", "rtf", "xlsb",
    ] {
        let failure = inspect(&format!("empty.{extension}")).unwrap_err();
        assert_eq!(failure.code, ErrorCode::Unreadable, "{extension}");
        assert!(failure.localize(Language::Russian).contains("пуст"));
    }
    for extension in ["md", "txt", "rs", "tex"] {
        assert!(
            inspect(&format!("empty.{extension}")).is_ok(),
            "{extension}"
        );
    }
}

#[test]
fn formulas_have_their_own_language() {
    let kit = Kit::new("formulas");
    let preview = |formula: &str, languages: Value| {
        let edits = json!([{"op": "set_cells", "at": "E1", "values": [[formula]]}]);
        let mut request = change(&kit, "xlsx", "out/formulas.xlsx", edits);
        for (name, value) in languages.as_object().unwrap() {
            request[name] = value.clone();
        }
        kit.run("preview", request)
    };
    let after = |answer: &Value| answer["changes"][0]["after"].as_str().unwrap().to_owned();
    let is_warned = |answer: &Value| {
        let list = answer["warnings"].as_array().unwrap().iter();
        let mut texts = list.map(|own| own.as_str().unwrap());
        texts.any(|text| text.contains("formula_language"))
    };
    // По умолчанию формула читается на языке ответа, но запятая уже не молчит.
    let own = preview("=SUM(1,2)", json!({"language": "ru"})).unwrap();
    assert!(after(&own).ends_with("1,2") && is_warned(&own), "{own}");
    let english = json!({"language": "ru", "formula_language": "en"});
    let done = preview("=SUM(1,2)", english.clone()).unwrap();
    assert!(after(&done).ends_with("→ 3") && !is_warned(&done), "{done}");
    let russian = json!({"language": "en", "formula_language": "ru"});
    let done = preview("=СУММ(1,5;2)", russian).unwrap();
    assert!(after(&done).ends_with("3.5") && !is_warned(&done), "{done}");
    let usual = preview("=СУММ(1,2)", json!({"language": "ru"})).unwrap();
    assert!(!is_warned(&usual), "{usual}");
    // Ошибка разбора называет нужный разделитель.
    let failure = preview("=СУММ(A1,B1)", json!({"language": "ru"})).unwrap_err();
    assert!(
        failure
            .localize(Language::Russian)
            .contains("точка с запятой")
    );
    let failure = preview("=SUM(A1;B1)", english).unwrap_err();
    assert!(
        failure
            .localize(Language::Russian)
            .contains("ожидалась запятая")
    );
    let failure = preview("=1", json!({"formula_language": "de"})).unwrap_err();
    assert_eq!(failure.code, ErrorCode::InvalidRequest);
}

#[test]
fn rules_and_names_use_the_formula_language_too() {
    let kit = Kit::new("rules");
    let edits = json!([
        {"op": "set_name", "name": "Total", "formula": "=SUM(1,2)"},
        {"op": "set_cells", "at": "E1", "values": [["=Total*2"]]},
        {"op": "conditional_format", "at": "A1:B1", "when": "formula",
            "value": "=OR(A1=1,A1=2)", "fill": "#FFC7CE"},
        {"op": "set_validation", "at": "A1", "allow": "formula", "value": "=AND(A1>0,A1<9)"},
    ]);
    let mut request = change(&kit, "xlsx", "out/rules.xlsx", edits);
    request["formula_language"] = json!("en");
    let output = request["output"].clone();
    let batch = json!({"formula_language": "en", "items": [{
        "id": "a", "path": request["path"], "revision": request["revision"],
        "edits": request["edits"], "output": kit.path("out/batch.xlsx")}]});
    kit.run("apply", request).unwrap();
    let done = kit.run("batch", batch).unwrap();
    assert_eq!(done["items"][0]["status"], "done", "{done}");
    for path in [output, json!(kit.path("out/batch.xlsx"))] {
        let read = kit.run("read", json!({"path": path, "at": "E1"})).unwrap();
        assert_eq!(read["items"][0]["value"], json!(6.0));
    }
}
