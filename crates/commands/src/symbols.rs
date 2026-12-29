//! Символы, которые документ не хранит. Редактор молча отбросил бы их, а агент
//! считал бы текст записанным.

use ro_i18n::tr;
use serde_json::Value;

use crate::{CommandError, Edit, ErrorCode};

/// Отклоняет правки с управляющими символами. Перевод строки и табуляция
/// разрешены. В поле `find` можно искать что угодно: так такой символ удаляют.
pub fn check_symbols(edits: &[Edit]) -> Result<(), CommandError> {
    for (index, edit) in edits.iter().enumerate() {
        let value = serde_json::to_value(edit).unwrap_or_default();
        if let Some((field, symbol)) = find(&value, "") {
            let code = format!("U+{:04X}", u32::from(symbol));
            let error = CommandError::with(ErrorCode::InvalidRequest, |language| {
                tr!(
                    language,
                    "в поле {field} недопустимый символ {code}, уберите его",
                    "the field {field} has a character that is not allowed: {code}, remove it"
                )
            });
            return Err(error.in_edit(index));
        }
    }
    Ok(())
}

fn find(value: &Value, field: &str) -> Option<(String, char)> {
    match value {
        Value::String(text) => {
            let symbol = text.chars().find(|symbol| is_forbidden(*symbol))?;
            Some((field.to_owned(), symbol))
        }
        Value::Array(items) => items.iter().find_map(|item| find(item, field)),
        Value::Object(fields) => {
            let mut fields = fields.iter().filter(|(name, _)| *name != "find");
            fields.find_map(|(name, value)| find(value, name))
        }
        _ => None,
    }
}

/// Последние два знака не допускает XML, в котором хранятся файлы Office.
fn is_forbidden(symbol: char) -> bool {
    let is_usual = matches!(symbol, '\n' | '\r' | '\t');
    (symbol.is_control() && !is_usual) || matches!(symbol, '\u{fffe}' | '\u{ffff}')
}

#[cfg(test)]
mod tests {
    use ro_i18n::{Language, Localize};
    use serde_json::json;

    use super::*;

    fn check(edits: Value) -> Result<(), CommandError> {
        check_symbols(&serde_json::from_value::<Vec<Edit>>(edits).unwrap())
    }

    #[test]
    fn forbidden_symbols_are_named_with_their_field_and_edit() {
        let usual = json!({"op": "set_text", "at": "p1", "text": "a\tb\nc\r\n"});
        assert!(check(json!([usual])).is_ok());
        let search = json!({"op": "replace_text", "find": "\u{7}", "with": ""});
        assert!(check(json!([search])).is_ok());
        let cases = [
            (
                json!({"op": "set_text", "at": "p1", "text": "a\u{7}b"}),
                "U+0007",
                "text",
            ),
            (
                json!({"op": "set_cells", "at": "A1", "values": [["a", "b\u{0}"]]}),
                "U+0000",
                "values",
            ),
            (
                json!({"op": "replace_text", "find": "a", "with": "\u{85}"}),
                "U+0085",
                "with",
            ),
            (
                json!({"op": "set_text", "at": "p1", "text": "\u{ffff}"}),
                "U+FFFF",
                "text",
            ),
        ];
        for (edit, code, field) in cases {
            let error = check(json!([usual, edit])).unwrap_err();
            assert_eq!(
                (error.code, error.edit),
                (ErrorCode::InvalidRequest, Some(1))
            );
            for language in Language::ALL {
                let text = error.localize(language);
                assert!(text.contains(code) && text.contains(field), "{text}");
            }
        }
    }
}
