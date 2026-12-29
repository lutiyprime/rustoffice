//! Предупреждения о формулах, записанных не на том языке.

use ro_calc::syntax::misread_number;
use ro_i18n::{Language, tr};
use serde_json::Value;

use crate::Edit;

/// Больше похожих предупреждений ничего не добавят.
const MAX: usize = 5;

/// Английские функции с десятичной запятой в русской записи.
pub fn misread_formulas(edits: &[Edit], formulas: Language, language: Language) -> Vec<String> {
    let mut output = Vec::new();
    for edit in edits {
        let value = serde_json::to_value(edit).unwrap_or_default();
        visit(&value, &mut |text| {
            let Some(found) = misread_number(text, formulas) else {
                return;
            };
            let (function, number) = (found.function, found.number);
            let warning = tr!(
                language,
                "{text}: функция {function} получила одно число {number}. В русской записи аргументы разделяет точка с запятой, для английской укажите formula_language en",
                "{text}: the function {function} got a single number {number}. Russian notation separates arguments with a semicolon, for English notation set formula_language to en"
            );
            if output.len() < MAX && !output.contains(&warning) {
                output.push(warning);
            }
        });
    }
    output
}

fn visit(value: &Value, action: &mut impl FnMut(&str)) {
    match value {
        Value::String(text) if text.starts_with('=') => action(text),
        Value::Array(items) => items.iter().for_each(|item| visit(item, action)),
        Value::Object(fields) => fields.values().for_each(|value| visit(value, action)),
        _ => {}
    }
}
